//! The law, one condition after the other.
//! Provenance: our own tests.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, SetOperationSetup};
use camcraft_app::commands::operation::ReorderSetup;
use camcraft_app::operation::{KindInfo, SrcRef, seed_params};
use camcraft_app::stock_one_piece::{Piece, Reading, pieces};
use camcraft_app::tools::catalog;

use flecs_ecs::prelude::World;

use super::doc::*;
use super::oracle;

/// What holds the post.
pub fn problems(w: &World) -> Vec<String> {
    Reading::of(w).problems()
}

/// Steel in Setup1; Setup2 has brass, takes the stock over and has a Face.
pub fn pair() -> Doc {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.takes(2);
    d.face(2);
    d
}

pub fn held(d: &Doc) -> bool {
    let held = !problems(&d.w).is_empty();
    assert!(held || oracle::of_the_pages(d).is_empty(), "a hold of #9632 is gone");
    if let Some(pairs) = oracle::pairs(d) {
        assert_eq!(held, !pairs.is_empty(), "{:?}, {pairs:?}", problems(&d.w));
    }
    held
}

pub fn one(d: &Doc) -> Piece {
    let mut found = pieces(&d.w);
    assert!(found.len() == 1 && found[0].is_held(), "{found:?}");
    found.remove(0)
}

#[test]
fn each_condition_of_the_law_is_needed() {
    let mut d = pair();
    assert!(held(&d));
    d.suppress(2, true);
    assert!(!held(&d), "the cut is suppressed");
    d.suppress(2, false);
    d.own(2);
    assert!(!held(&d), "Setup2 has its own stock");
    d.undo(1);
    d.material(2, STEEL);
    assert!(!held(&d), "the same material");
    d.material(2, None);
    assert!(!held(&d), "Setup2 states none, and the document none");
    d.document(BRASS);
    assert!(held(&d), "the document says brass for Setup2");
    d.document(STEEL);
    assert!(!held(&d), "the same by the stock and by the document");
    d.material(2, BRASS);
    d.document(None);
    d.material(1, None);
    assert!(!held(&d), "Setup1 states none");
    d.document(STEEL);
    assert!(held(&d), "the document says steel for Setup1");
    d.delete_stock(1);
    assert!(!held(&d), "Setup1 has no block");
    let mut d = pair();
    d.delete_setup(1);
    assert!(!held(&d), "Setup1 is gone");
}

/// The word of a setup with no cut counts only as the reference: the root, or the first one that states
/// a material.
#[test]
fn an_empty_setup_counts_only_as_the_reference() {
    // Setup1 states none, and Setup2 with no cut is the first one that does.
    let mut d = Doc::blocks(&[None, STEEL, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(3);
    assert!(held(&d));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    // The job of two metals in one piece whose first setup is silent.
    d.face(2);
    assert!(held(&d));
    // Setup2 is empty and has an old brass: nothing cuts in it.
    let mut d = Doc::blocks(&[STEEL, BRASS, STEEL]);
    d.takes(2);
    d.takes(3);
    d.face(3);
    assert!(!held(&d) && pieces(&d.w).is_empty() && d.posts().is_ok());
    d.face(2);
    assert!(held(&d), "its first cut");
    let piece = one(&d);
    assert_eq!((piece.facts().as_str(), piece.note("Setup3").as_deref()), ("Setup2 cuts what Setup1 leaves behind", Some("Setup2 says Brass for the same piece. The post waits until the two agree.")));
    d.suppress(2, true);
    assert!(!held(&d), "the cut is off");
    d.suppress(2, false);
    assert!(held(&d), "the cut is back");
}

/// Setup1 has no stock, so it leaves no block behind: the piece is the one of Setup2, and Setup3 cuts
/// that in another metal.
#[test]
fn a_piece_starts_at_the_first_setup_with_a_stock() {
    let mut d = Doc::blocks(&[None, STEEL, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(2);
    d.face(3);
    d.delete_stock(1);
    assert!(held(&d));
    assert_eq!(one(&d).title(), "One piece, two materials: Setup2 says Mild steel, Setup3 says Brass");
    // The document speaks for Setup1, but there is no metal of it.
    d.document(Some(camcraft_app::tools::WorkMaterial::Copper));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    d.material(3, STEEL);
    assert!(!held(&d));
    // On `main` the post refuses the job for another reason.
    assert!(d.generated_where_it_can().posts_as_it_is().is_err_and(|why| !why.contains("one piece")));
}

/// The mark of a center punch takes no material away.
#[test]
fn a_center_punch_is_no_cut() {
    let mut d = pair();
    d.h.execute(&d.w, AddTool::new(&d.w, "M", catalog().into_iter().find(|(n, _)| *n == "PT-KERF-150").expect("a torch").1).expect("tool"));
    // No mill makes the mark, but a file can have one.
    let mark = seed_params(KindInfo::ALL.iter().position(|k| k.label == "Center Punch").expect("kind"));
    let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
    let op = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Op2").expect("Op2");
    op["operation"]["tool"] = serde_json::json!("M");
    assert!(held(&Doc::open(&file.to_string())), "a cut with the torch");
    let op = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Op2").expect("Op2");
    op["operation"]["params"] = camcraft_app::project::params_to_json(&mark);
    let marked = Doc::open(&file.to_string());
    assert!(!held(&marked) && pieces(&marked.w).is_empty());
}

/// The block of a chain is the one of its first setup, and it does not matter that the one between cuts.
#[test]
fn a_chain_reads_the_block_that_it_really_is() {
    for between_cuts in [false, true] {
        let mut d = Doc::blocks(&[STEEL, STEEL, BRASS]);
        d.takes(2);
        d.takes(3);
        d.face(3);
        if between_cuts {
            d.face(2);
        }
        assert!(held(&d));
        assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
        // Setup2 is another piece now, and Setup3 cuts that one.
        d.block(2, 30.0);
        d.own(2);
        d.material(2, BRASS);
        assert!(!held(&d), "Setup3 cuts the brass of Setup2");
        d.material(3, STEEL);
        assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    }
    // Setup1 cuts, and Setup2 has its own stock and no cut. Setup3 takes what Setup2 leaves behind. The
    // page names the brass of Setup2, and the simulation brings the steel of Setup1 in: held (#9854).
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.own(2);
    d.takes(3);
    d.face(1);
    d.face(3);
    assert!(held(&d));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
    d.material(3, STEEL);
    assert!(held(&d));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    d.material(2, STEEL);
    assert!(!held(&d));
}

#[test]
fn the_order_of_the_program_counts() {
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.own(2);
    d.takes(3);
    d.face(3);
    assert!(!held(&d), "Setup3 takes the brass of Setup2");
    // `main` keeps a setup beside the one whose stock it takes.
    assert!(ReorderSetup::new(&d.w, "Setup2", 0).is_err());
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(3);
    d.face(3);
    d.takes(2);
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
    d.delete_setup(1);
    assert!(!held(&d), "Setup2 is the first one now, and has brass");
}

/// A probe takes no material away.
#[test]
fn a_probe_is_no_cut() {
    let mut d = pair();
    let probe = catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe");
    d.h.execute(&d.w, AddTool::new(&d.w, "P", probe.1).expect("tool"));
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Probe").expect("a probe kind");
    d.on(2);
    d.suppress(2, true);
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Touch", "P", SrcRef::Stock, seed_params(kind)).expect("a probe operation"));
    assert!(!held(&d));
    d.suppress(2, false);
    assert!(held(&d));
}

/// Jobs that `main` posts right and that stay quiet.
#[test]
fn normal_jobs_are_not_held() {
    let mut d = Doc::blocks(&[BRASS]);
    d.face(1);
    d.document(STEEL);
    assert!(!held(&d) && d.posts().is_ok(), "one setup");
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.own(2);
    d.face(1);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "two setups, and the own stock of the second one is picked");
    let mut d = Doc::blocks(&[STEEL, None]);
    d.takes(2);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "it takes over and states no material: a warning, no hold");
    d.document(STEEL);
    assert!(!held(&d) && d.posts().is_ok(), "the same material by the document");
    let mut d = Doc::blocks(&[STEEL]);
    d.setup(None);
    d.takes(2);
    d.face(2);
    assert!(!held(&d) && d.posts().is_ok(), "it has no stock of its own, and no material");
}

#[test]
fn the_words_name_the_setups_the_materials_and_each_way_out() {
    let mut d = pair();
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass");
    assert_eq!(piece.facts(), "Setup2 cuts what Setup1 leaves behind");
    assert_eq!(piece.note("Setup2").as_deref(), Some("Setup1 says Mild steel for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup1").as_deref(), Some("Setup2 says Brass for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup3"), None);
    assert_eq!(
        problems(&d.w),
        ["one piece, two materials: Setup1 says Mild steel, Setup2 says Brass, and Setup2 cuts what Setup1 leaves behind - \
          state Mild steel on the stock of Setup2, or state Brass on the stock of Setup1, or let Setup2 start from its own stock if it is another piece"]
    );
    // The document speaks for Setup2.
    d.material(2, None);
    d.document(BRASS);
    assert_eq!(one(&d).title(), "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass (document)");
    // Three setups, two of them with brass; the third one does not cut.
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    d.takes(2);
    d.takes(3);
    d.face(2);
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Mild steel, Setup2 and Setup3 say Brass");
    assert_eq!((piece.facts().as_str(), piece.note("Setup3")), ("Setup2 cuts what Setup1 leaves behind", None));
    d.material(3, Some(camcraft_app::tools::WorkMaterial::Copper));
    d.face(3);
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, three materials: Setup1 says Mild steel, Setup2 says Brass, Setup3 says Copper (C11000)");
    assert_eq!(piece.note("Setup1").as_deref(), Some("Setup2 says Brass, Setup3 says Copper (C11000) for the same piece. The post waits until they agree."));
}

/// The hold is a comparison of the document as it is: the same after a save, an undo and a move of an operation.
#[test]
fn nothing_is_kept_beside_the_document() {
    let mut d = pair();
    let text = d.text();
    assert!(!text.contains("one_piece") && !text.contains("confirmed"));
    let line = problems(&d.w);
    d.reopen();
    assert_eq!((problems(&d.w), d.text()), (line.clone(), text));
    d.h.execute(&d.w, SetOperationSetup::new(&d.w, "Op2", Some("Setup1")).expect("move"));
    assert!(!held(&d), "Setup2 has no cut");
    d.undo(1);
    assert_eq!(problems(&d.w), line);
    d.h.execute(&d.w, CreateSetup::new(&d.w, Some("Copy"), Some("Setup2")).expect("a copy"));
    let with_copy = line[0].replace("Setup2 says Brass", "Setup2 and Copy say Brass").replace("on the stock of Setup2", "on the stock of Setup2 and Copy");
    assert_eq!(problems(&d.w), [with_copy], "a copy is on the piece too, also without a cut");
}
