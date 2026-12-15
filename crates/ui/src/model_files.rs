//! The model files that Model > Import, a viewport drop and a file named on
//! the command line read (#1876): the formats this crate's importers read,
//! and on the desktop each native CAD format that the shared table of
//! `camcraft_app` (`import::native::QUALIFIED`, #1873/#1875) converts with
//! cadmpeg. The browser cannot run cadmpeg, so its list never takes one.
//! Provenance: our own table, specced from issues #1450, #1456 and #1876;
//! no HSMWorks material.

use camcraft_app::geometry::import::native;

/// The desktop's own formats, lower case. A Solidcraft `.sc`/`.solidcraft`
/// imports its cached final body.
const DESKTOP: &[&str] = &["stl", "obj", "step", "stp", "sc", "solidcraft"];

/// The browser's formats, lower case: the browser build does not read a
/// Solidcraft design, and it cannot convert a native CAD file.
const BROWSER: &[&str] = &["stl", "obj", "step", "stp"];

/// The model extensions of a build: the browser's list as it is, or the
/// desktop's list followed by the `qualified` native formats.
#[must_use]
pub(crate) fn extensions_for(browser: bool, qualified: &[&'static str]) -> Vec<&'static str> {
    if browser {
        return BROWSER.to_vec();
    }
    let mut all = DESKTOP.to_vec();
    all.extend(qualified.iter().filter(|q| !DESKTOP.contains(q)));
    all
}

/// The model extensions of this build, lower case.
#[must_use]
pub(crate) fn extensions() -> Vec<&'static str> {
    extensions_for(cfg!(target_arch = "wasm32"), native::QUALIFIED)
}

/// Whether `ext` (lower case) names a model file of this build.
#[must_use]
pub(crate) fn accepts(ext: &str) -> bool {
    extensions().contains(&ext)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_dialog::FileDialog;

    #[test]
    fn the_browser_list_stays_todays_and_the_desktop_list_takes_qualified_formats() {
        let browser = extensions_for(true, &["sldprt"]);
        assert_eq!(browser, ["stl", "obj", "step", "stp"]);
        let dialog = FileDialog::new().add_filter("Mesh", &browser);
        assert_eq!(crate::file_pick::accept_attr(&dialog), ".stl,.obj,.step,.stp");
        assert_eq!(extensions_for(false, &[]), ["stl", "obj", "step", "stp", "sc", "solidcraft"]);
        assert_eq!(extensions_for(false, &["sldprt"]), ["stl", "obj", "step", "stp", "sc", "solidcraft", "sldprt"]);
        assert!(accepts("stl") && !accepts("sldprt") && !accepts("txt"), "no format is qualified before #1875");
    }
}
