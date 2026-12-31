//! A `.dxf` or `.svg` dropped on the window (#1863, #5148): the drawing is
//! placed as a profile on the active setup's stock through the Stock page's
//! own `ImportDxf` / `ImportSvg` path (the units prompt included), not
//! loaded like a model. With no stock the drop is refused by name and tells
//! the user to make a stock first; nothing changes in the document.
//!
//! Provenance: our own code over egui's public dropped-file fields and
//! this repo's #1862 and #1880 commands; no vendor material consulted.

use std::path::Path;

use camcraft_app::{setup, sketch};

use crate::state::{DxfSource, State};

/// Is this a 2D drawing (`.dxf` or `.svg`) by its extension (any case)?
pub(super) fn is_drawing(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dxf") || e.eq_ignore_ascii_case("svg"))
}

fn label(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Place the one dropped `.dxf` or `.svg`, or refuse it by name.
pub(super) fn take(state: &mut State, file: &std::sync::Arc<dyn egui::DroppedFile + Send + Sync>) {
    let path = file.path().to_path_buf();
    let name = label(&path);
    let kind = DxfSource::Path(path.clone()).kind();
    let active = setup::active(&state.world);
    if sketch::face_frame(&state.world, active.as_deref()).is_none() {
        let a = if kind == "SVG" { "an" } else { "a" };
        state.fail("Drop", "drop refused", format!(
            "{name} is {a} {kind} profile - make a stock first (the Stock row of the setup, in the Browser), then drop it to place it on the stock top"
        ));
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if path.is_file() {
            state.import_dxf(DxfSource::Path(path), None);
            return;
        }
        match file.bytes() {
            Ok(data) => state.import_dxf(DxfSource::Bytes { name, data: data.into() }, None),
            Err(why) => state.fail("Drop", "drop refused", format!("{name} is not a readable file ({why})")),
        }
    }
    #[cfg(target_arch = "wasm32")]
    state.fail("Drop", "drop refused", format!(
        "{name} - placing a dropped {kind} profile is not supported in the browser yet; use the Stock row of the setup (in the Browser) > Add DXF profile in the desktop app"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dxf_by_extension_in_any_case() {
        assert!(is_drawing(Path::new("a/plate.dxf")));
        assert!(is_drawing(Path::new("PLATE.DXF")));
        assert!(!is_drawing(Path::new("plate.stl")));
        assert!(!is_drawing(Path::new("dxf")));
    }

    #[test]
    fn svg_by_extension_in_any_case() {
        assert!(is_drawing(Path::new("a/plate.svg")));
        assert!(is_drawing(Path::new("PLATE.SvG")));
        assert!(!is_drawing(Path::new("plate.svgz")));
        assert!(!is_drawing(Path::new("svg")));
        assert_eq!(DxfSource::Path("a/PLATE.SVG".into()).kind(), "SVG");
        assert_eq!(DxfSource::Path("a/plate.dxf".into()).kind(), "DXF");
    }
}
