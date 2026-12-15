//! #5049: the Stock page's profile row moves chains to a layer and splits
//! a profile into parts. Each action runs the undoable command of #4581
//! (`MoveChainsToLayer`, `SplitSketch`), the document shows the result, and
//! each refusal shows as its own text. Structural; no pixels.
//! Provenance: our own tests over our own page and the #4581 commands.
//!
//! Gate map (#5049): covers ui::state (state_sketch), ui::egui_app
//! (stock_profiles chain_edit).

use std::sync::Arc;

use super::dxf_profile::{place, stock_only};
use super::*;
use camcraft_app::sketch;

use crate::state::{DxfSource, ErrorScope};

fn rect(layer: &str, x: f64, y: f64) -> String {
    let (x2, y2) = (x + 10.0, y + 10.0);
    format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n10\n{x2}\n20\n{y}\n10\n{x2}\n20\n{y2}\n10\n{x}\n20\n{y2}\n")
}

fn bytes(rects: &[(&str, f64)]) -> DxfSource {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (layer, x) in rects {
        s.push_str(&rect(layer, *x, 0.0));
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    DxfSource::Bytes { name: "plate.dxf".into(), data: Arc::from(s.into_bytes()) }
}

fn page(rects: &[(&str, f64)]) -> Harness<'static, ShellUi> {
    let mut h = stock_only();
    h.set_size(Vec2::new(1280.0, 2400.0)); // the chain rows push the buttons down
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run();
    place(&mut h, bytes(rects), None);
    h.run();
    h
}

fn layers(h: &Harness<'static, ShellUi>, name: &str) -> Vec<String> {
    sketch::find(&h.state().state.world, name).map(|(_, s)| s.data.layers().to_vec()).unwrap_or_default()
}

fn chains_on(h: &Harness<'static, ShellUi>, layer: &str) -> usize {
    sketch::find(&h.state().state.world, "plate").map_or(0, |(_, s)| s.data.chains().by_layer(layer).len())
}

#[test]
fn the_move_chains_action_moves_the_ticked_chain_to_a_layer() {
    let mut h = page(&[("OUTLINE", 0.0), ("HOLES", 30.0)]);
    for label in ["Move chains to layer", "Split into parts", "Target layer"] {
        assert!(h.query_by_label(label).is_some(), "the profile row offers {label}");
    }
    h.get_by_label("plate chain 1 · closed · HOLES").click();
    h.run();
    h.state_mut().state.sketch_ui.layer_drafts.insert("plate".into(), "SLOTS".into());
    h.run();
    h.get_by_label("Move chains to layer").click();
    h.run();
    assert_eq!(chains_on(&h, "SLOTS"), 1, "the ticked chain is on SLOTS");
    assert_eq!(chains_on(&h, "HOLES"), 0, "the ticked chain left HOLES");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!((chains_on(&h, "HOLES"), chains_on(&h, "SLOTS")), (1, 0), "undo restores the chain");
}

#[test]
fn the_move_chains_action_refuses_a_blank_layer_by_name() {
    let mut h = page(&[("OUTLINE", 0.0), ("HOLES", 30.0)]);
    h.get_by_label("Move chains to layer").click();
    h.run_steps(2);
    let why = h.state().state.error_for(ErrorScope::Setup).map(str::to_owned).expect("a refusal");
    assert!(why.starts_with("DXF profile chains not moved: "), "{why}");
    assert!(h.query_by_label(&why).is_some(), "the refusal is visible");
    assert_eq!(layers(&h, "plate"), vec!["HOLES".to_owned(), "OUTLINE".to_owned()], "the document is unchanged");
}

#[test]
fn the_move_chains_action_refuses_no_ticked_chain_by_name() {
    let mut h = page(&[("OUTLINE", 0.0), ("HOLES", 30.0)]);
    h.state_mut().state.sketch_ui.layer_drafts.insert("plate".into(), "SLOTS".into());
    h.run();
    h.get_by_label("Move chains to layer").click();
    h.run_steps(2);
    let why = h.state().state.error_for(ErrorScope::Setup).map(str::to_owned).expect("a refusal");
    assert!(why.starts_with("DXF profile chains not moved: no chain"), "{why}");
    assert!(h.query_by_label(&why).is_some(), "the refusal is visible");
    assert_eq!(layers(&h, "plate"), vec!["HOLES".to_owned(), "OUTLINE".to_owned()], "no empty layer is made");
}

#[test]
fn the_split_action_makes_one_profile_for_each_part() {
    let mut h = page(&[("OUTLINE", 0.0), ("OUTLINE", 30.0)]);
    h.get_by_label("Split into parts").click();
    h.run();
    let w = &h.state().state.world;
    assert!(sketch::find(w, "plate").is_none(), "the whole profile is gone");
    assert!(sketch::find(w, "plate part 1").is_some() && sketch::find(w, "plate part 2").is_some(), "one profile for each part");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    let w = &h.state().state.world;
    assert!(sketch::find(w, "plate").is_some() && sketch::find(w, "plate part 1").is_none(), "undo restores the whole");
}

#[test]
fn the_split_action_refuses_a_profile_of_one_part_by_name() {
    let mut h = page(&[("OUTLINE", 0.0)]);
    h.get_by_label("Split into parts").click();
    h.run_steps(2);
    let why = h.state().state.error_for(ErrorScope::Setup).map(str::to_owned).expect("a refusal");
    assert!(why.starts_with("DXF profile not split: "), "{why}");
    assert!(h.query_by_label(&why).is_some(), "the refusal is visible");
    assert!(sketch::find(&h.state().state.world, "plate").is_some(), "the document is unchanged");
}
