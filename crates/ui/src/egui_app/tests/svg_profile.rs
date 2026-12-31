//! #5148: an SVG drawing is placed on the stock of a setup from the UI -
//! a viewport drop and the Stock page's import path dispatch a `.svg` to
//! `ImportSvg` as one undoable command, with the same no-stock refusal as
//! a `.dxf`. A unitless SVG opens the Millimeters/Inches prompt with its
//! extents and is never placed at a guessed size; Cancel places nothing.
//! Structural (AccessKit labels, world state, status line); no pixels.
//! Provenance: our own tests over our own shell and the #1880 command.
//!
//! Gate map (#5148): covers ui::state (state_sketch), ui::egui_app
//! (dxf_drop, file_drop, dxf_units_dialog).

use std::path::PathBuf;
use std::sync::Arc;

use super::dxf_profile::{drop_file, place, stock_only};
use super::*;
use camcraft_app::sketch;

use crate::state::DxfSource;

/// An 80 x 40 mm plate: physical size stated, one closed rectangle.
const PLATE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="40mm" viewBox="0 0 80 40"><rect x="10" y="10" width="40" height="20"/></svg>"#;
/// No physical size: only drawing units.
const UNSIZED: &str = r#"<svg viewBox="0 0 4 2"><rect width="4" height="2"/></svg>"#;

fn svg(name: &str, text: &str) -> DxfSource {
    DxfSource::Bytes { name: name.to_owned(), data: Arc::from(text.as_bytes()) }
}

fn temp_svg(tag: &str, file: &str, text: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-svg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    let p = d.join(file);
    std::fs::write(&p, text).expect("write the drawing");
    p
}

#[test]
fn a_sized_svg_is_placed_through_import_svg_in_one_undo_step() {
    let mut h = stock_only();
    place(&mut h, svg("plate.svg", PLATE), None);
    let status = h.state().state.status.clone();
    let w = &h.state().state.world;
    let (_, s) = sketch::find(w, "plate").expect("placed");
    let (lo, hi) = s.data.bounds().expect("bounds");
    assert!(((hi.x - lo.x) - 40.0).abs() < 1e-6, "read at the file's stated size: {status}");
    for word in ["placed SVG profile plate", "Millimeters", "1 closed"] {
        assert!(status.contains(word), "the summary names {word}: {status}");
    }
    assert!(h.state().state.dxf_units_prompt.is_none(), "a sized SVG asks nothing");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert!(sketch::find(&h.state().state.world, "plate").is_none(), "one Ctrl+Z takes it away");
}

#[test]
fn a_unitless_svg_asks_millimeters_or_inches_and_never_guesses() {
    let mut h = stock_only();
    place(&mut h, svg("free.svg", UNSIZED), None);
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "nothing lands before the answer");
    assert!(h.state().state.dxf_units_prompt.is_some(), "the units prompt is open");
    h.run();
    for text in ["SVG units", "Millimeters", "Inches", "Cancel"] {
        assert!(h.query_by_label(text).is_some(), "the prompt offers {text}");
    }
    assert!(h.query_by_label_contains("4 x 2 mm").is_some(), "the size if read in millimeters");
    assert!(h.query_by_label_contains("4 x 2 in").is_some(), "the size if read in inches");
    h.get_by_label("Inches").click();
    h.run();
    let w = &h.state().state.world;
    let (_, s) = sketch::find(w, "free").expect("placed after the answer");
    let (lo, hi) = s.data.bounds().expect("bounds");
    assert!(((hi.x - lo.x) - 4.0 * 25.4).abs() < 1e-6, "read in inches");
    assert!(h.state().state.dxf_units_prompt.is_none(), "the prompt closes");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert!(sketch::find(&h.state().state.world, "free").is_none(), "one Ctrl+Z takes it away");

    // Cancel places nothing.
    place(&mut h, svg("free.svg", UNSIZED), None);
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "Cancel leaves the document unchanged");
    assert!(h.state().state.dxf_units_prompt.is_none());
}

#[test]
fn a_dropped_unitless_svg_opens_the_units_prompt() {
    let path = temp_svg("drop-free", "free.svg", UNSIZED);
    let mut h = stock_only();
    drop_file(&mut h, &path);
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "nothing lands before the answer");
    let prompt = h.state().state.dxf_units_prompt.clone().expect("the units prompt is open");
    assert!((prompt.width - 4.0).abs() < 1e-9 && (prompt.height - 2.0).abs() < 1e-9, "{prompt:?}");
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}

#[test]
fn a_dropped_svg_lands_on_the_stock_or_asks_for_one() {
    let path = temp_svg("drop", "Drop.SVG", PLATE);
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run();
    drop_file(&mut h, &path);
    let status = h.state().state.issues_view.reasons.text();
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "no stock, no profile");
    assert!(
        status.contains("Drop.SVG is an SVG profile") && status.contains("make a stock first"),
        "refused by name: {status}"
    );

    let mut h = stock_only();
    drop_file(&mut h, &path);
    let status = h.state().state.status.clone();
    assert!(sketch::find(&h.state().state.world, "Drop").is_some(), "placed: {status}");
    assert!(status.contains("placed SVG profile"), "through ImportSvg: {status}");
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
