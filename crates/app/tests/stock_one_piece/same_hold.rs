//! #9854: nobody picked a stock source for a setup, and it holds the part as the setup before it. The
//! simulation keeps the body there, so it is the same piece. "Its own stock" by hand is another one.
//! Provenance: our own tests.

use camcraft_app::commands::piece_material::keep_own_stock;
use camcraft_app::commands::{AddTool, CreateOperation, SetSetupMachine, SetSetupStockSource};
use camcraft_app::operation::{KindInfo, SrcRef, seed_params};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock_one_piece::{Reading, pieces};
use camcraft_app::tools::{WorkMaterial, catalog};
use serde_json::json;

use super::doc::*;
use super::held::{held, one, problems};
use super::same_hold_jobs::{copy_in_the_same_hold, copy_of_the_second, second_block, three_metals};

const LINE: &str = "one piece, two materials: Setup1 says Mild steel, Setup2 says Brass, and Setup2 cuts what Setup1 leaves behind - \
    state Mild steel on the stock of Setup2, or state Brass on the stock of Setup1, or let Setup2 start from its own stock if it is another piece";

fn unpicked(d: &Doc, setup: usize) -> bool {
    setup_stock::stored(&d.w, &name(setup)).is_none()
}

/// What the simulation has in the vise at the start of a setup, in mm3.
fn incoming(d: &Doc, setup: usize) -> f64 {
    setup_stock::incoming(&d.generated().w, &name(setup)).expect("a body").volume
}

/// The line of the job in the output of `main`.
fn as_on_main(job: &str, d: &Doc) {
    let line = super::table::line(job, &d.program());
    assert!(include_str!("jobs_on_main.txt").lines().any(|main| main == line), "{line}");
}

/// Pick the own stock by the answer of the row. The post is then the one of `main`, in one undo step.
fn another_piece(d: &mut Doc, job: &str) {
    let (before, steps, piece) = (d.text(), d.h.done_len(), one(d));
    let own = piece.with_own_stock().expect("the answer").to_owned();
    keep_own_stock(&d.w, &mut d.h, &piece, &own).expect("the answer");
    assert_eq!((setup_stock::stored(&d.w, &own), d.h.done_len()), (Some(StockSource::Own), steps + 1));
    assert!(!held(d) && pieces(&d.w).is_empty());
    as_on_main(job, d);
    let after = d.text();
    d.reopen();
    assert!(!held(d) && d.text() == after, "the file keeps the pick");
    assert!(SetSetupStockSource::new(&d.w, &own, StockSource::Own).is_err(), "it is picked");
    assert_ne!(before, after);
}

/// The job of the issue: a copy of Setup1, and then steel is picked on the stock of Setup1.
#[test]
fn a_copy_in_the_same_hold_is_the_same_piece() {
    let mut d = copy_in_the_same_hold();
    assert!(unpicked(&d, 2) && setup_stock::same_hold(&d.w, "Setup1", "Setup2"));
    assert!((incoming(&d, 2) - 68_400.0).abs() < 1.0, "the simulation gives what Setup1 left: {}", incoming(&d, 2));
    assert!(held(&d));
    assert_eq!(problems(&d.w), [LINE]);
    assert!(d.program().is_err_and(|why| why.contains(LINE)));
    another_piece(&mut d, "a copy in the same hold");
    // The same material: the post of `main`, and no word.
    let mut d = copy_in_the_same_hold();
    d.material(2, STEEL);
    assert!(!held(&d) && pieces(&d.w).is_empty());
    as_on_main("a copy in the same hold, the same material", &d);
    // None: a warning, and the post of `main`.
    let mut d = copy_in_the_same_hold();
    d.material(2, None);
    assert!(!held(&d));
    assert_eq!(Reading::of(&d.w).warnings(None).len(), 1);
    as_on_main("a copy in the same hold, its material is gone", &d);
}

/// An equal block that the user set by hand is no other piece by that.
#[test]
fn an_equal_block_by_hand_is_the_same_piece() {
    let mut d = second_block(20.0, 0.0);
    assert!(unpicked(&d, 2) && setup_stock::has_declared_stock(&d.w, Some("Setup2")));
    assert!((incoming(&d, 2) - 68_400.0).abs() < 1.0);
    assert!(held(&d));
    assert_eq!(problems(&d.w), [LINE]);
    another_piece(&mut d, "an equal second block by hand");
}

/// Another size or another place: the simulation keeps the body of Setup1 there too, so the program
/// cannot tell. It holds the post and names both, and one answer ends the hold.
#[test]
fn a_really_different_second_block_is_held_until_somebody_says_so() {
    for (dz, x, job) in [(30.0, 0.0, "a higher second block"), (20.0, 100.0, "a second block beside the first one")] {
        let mut d = second_block(dz, x);
        assert!((incoming(&d, 2) - 68_400.0).abs() < 1.0, "{job}: {}", incoming(&d, 2));
        assert!(held(&d), "{job}");
        assert_eq!(problems(&d.w), [LINE], "{job}");
        another_piece(&mut d, job);
    }
}

/// Setup3 is a copy of Setup2, which takes over the block of Setup1: one piece of three setups.
#[test]
fn a_copy_of_the_second_setup_is_on_the_piece_of_the_first() {
    let mut d = copy_of_the_second();
    assert_eq!((setup_stock::stored(&d.w, "Setup2"), setup_stock::stored(&d.w, "Setup3")), (Some(StockSource::FromPrevious), None));
    assert!(held(&d));
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup1 leaves behind");
    assert_eq!(one(&d).0.len(), 3);
    another_piece(&mut d, "Setup3 is a copy of Setup2");
    // A copy of a setup whose own stock was picked: nobody picked one for the copy.
    let mut d = second_block(20.0, 0.0);
    d.own(2);
    d.setup(Some(2));
    d.face(3);
    d.material(3, STEEL);
    assert!(unpicked(&d, 3) && held(&d));
    assert_eq!((one(&d).facts().as_str(), one(&d).0.len()), ("Setup3 cuts what Setup2 leaves behind", 2));
}

/// Setup2 is empty, says steel and has its own stock in force. Setup3 takes what Setup2 leaves behind
/// and cuts in the brass of Setup1. Its page names the steel of Setup2, so the post stays held as before.
#[test]
fn the_block_that_the_page_names_counts_too() {
    let mut d = Doc::blocks(&[BRASS, STEEL, BRASS]);
    d.takes(3);
    d.face(1);
    d.face(3);
    assert!(unpicked(&d, 2) && held(&d));
    let piece = one(&d);
    assert_eq!((piece.0.len(), piece.facts().as_str()), (3, "Setup3 cuts what Setup2 leaves behind"));
    assert_eq!(piece.note("Setup3").as_deref(), Some("Setup2 says Mild steel for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup2").as_deref(), Some("Setup3 says Brass for the same piece. The post waits until the two agree."));
    assert_eq!(piece.note("Setup1"), None);
    // Two pairs with two references are one line.
    d.material(3, Some(WorkMaterial::Copper));
    d.face(2);
    assert_eq!(one(&d).facts(), "Setup2 and Setup3 cut what Setup1 leaves behind");
    d.material(3, BRASS);
    assert_eq!(one(&d).facts(), "Setup2 cuts what Setup1 leaves behind, and Setup3 cuts what Setup2 leaves behind");
    // No word in Setup2: the warning of before stays, and one answer ends it.
    d.suppress(2, true);
    d.material(2, None);
    assert!(!held(&d));
    let piece = pieces(&d.w).remove(0);
    assert_eq!(piece.title(), "Setup2 states no material. Setup1 and Setup3 say Brass for the same piece");
    camcraft_app::commands::piece_material::give_material(&d.w, &mut d.h, &piece, WorkMaterial::Brass).expect("brass");
    assert!(pieces(&d.w).is_empty());
}

/// Setup2 has no stock, so the block that its page names is no metal. The word of the document there
/// is not compared with Setup3, and a cut in Setup2 is not compared with the stock of Setup3.
#[test]
fn a_setup_without_a_stock_names_no_block() {
    let job = |block, document, third, cut: usize| {
        let mut d = Doc::blocks(&[block]);
        d.document(document);
        d.setup(None);
        d.setup(None);
        d.stock(3);
        d.material(3, third);
        d.takes(3);
        // No Face is made on a setup without a stock that takes nothing over, but a file can have one.
        d.takes(2);
        d.face(cut);
        let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
        let two = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
        two["setup"].as_object_mut().expect("a setup").remove("stock_source").expect("the pick");
        let d = Doc::open(&file.to_string());
        assert!(unpicked(&d, 2) && setup_stock::effective(&d.w, "Setup2") == Some(StockSource::Own));
        d
    };
    let d = job(STEEL, BRASS, STEEL, 3);
    assert!(!held(&d), "{:?}", problems(&d.w));
    let d = job(BRASS, BRASS, STEEL, 2);
    assert!(!held(&d), "{:?}", problems(&d.w));
    let mut d = job(BRASS, BRASS, STEEL, 3);
    d.face(1);
    assert!(held(&d), "a cut in the brass of Setup1, and one in the steel of Setup3");
}

/// Undo and redo go over the pick of the material and over the answer, and the hold follows.
#[test]
fn undo_and_redo_keep_the_hold_true() {
    let mut d = copy_in_the_same_hold();
    let with_steel = d.text();
    // The pick of steel, and the change of the active setup before it.
    d.undo(1);
    assert!(!held(&d) && d.posts().is_ok(), "brass and brass");
    assert!(d.h.redo(&d.w));
    assert!(held(&d) && d.text() == with_steel);
    let piece = one(&d);
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("the answer");
    let after = d.text();
    d.undo(1);
    assert!(held(&d) && unpicked(&d, 2) && d.text() == with_steel);
    assert!(d.h.redo(&d.w));
    assert!(!held(&d) && d.text() == after);
}

/// A file of before has no word for the source. It is held in the same way, and nothing in it changes.
#[test]
fn an_old_file_is_held_and_no_number_changes() {
    let d = copy_in_the_same_hold().generated();
    let text = d.text();
    assert!(!text.contains("stock_source"));
    let opened = Doc::open(&text);
    assert!(held(&opened) && unpicked(&opened, 2));
    assert_eq!(problems(&opened.w), [LINE]);
    assert!(opened.posts_as_it_is().is_err_and(|why| why.contains(LINE)));
    assert_eq!(opened.text(), text);
}

/// "Its own stock" that somebody picked stays another piece, in the same hold and in another one.
#[test]
fn an_own_stock_by_hand_stays_another_piece() {
    let mut d = second_block(20.0, 0.0);
    d.own(2);
    assert!(!held(&d) && pieces(&d.w).is_empty() && d.posts().is_ok());
    d.part();
    d.turned(2);
    assert!(!held(&d) && pieces(&d.w).is_empty());
    d.undo(1);
    // Picked over, and back.
    d.takes(2);
    assert!(held(&d));
    d.own(2);
    assert!(!held(&d));
}

/// In force and picked are two things: only the own stock can be picked where it is in force.
#[test]
fn only_the_own_stock_can_be_confirmed() {
    let mut d = second_block(20.0, 0.0);
    d.part();
    d.turned(2);
    assert_eq!((setup_stock::effective(&d.w, "Setup2"), unpicked(&d, 2)), (Some(StockSource::FromPrevious), true));
    let again = SetSetupStockSource::new(&d.w, "Setup2", StockSource::FromPrevious).err().expect("in force").to_string();
    assert!(again.contains("already uses that stock"), "{again}");
}

/// Two machines: the simulation refuses the program, and the hold names the pair too.
#[test]
fn a_second_machine_does_not_hide_the_pair() {
    let mut d = copy_in_the_same_hold();
    d.h.execute(&d.w, SetSetupMachine::builtin(&d.w, "Setup2", "Tormach 770M").expect("a second machine"));
    assert!(held(&d));
    assert_eq!(problems(&d.w), [LINE]);
}

/// Three metals: one pick is not enough, so there is no button for it. The line says what to do, and
/// that ends the hold.
#[test]
fn three_parts_need_a_pick_each() {
    let mut d = three_metals();
    assert!(held(&d));
    assert_eq!(one(&d).with_own_stock(), None);
    assert!(problems(&d.w)[0].ends_with(", or pick \"Its own stock\" for each setup that is another piece"), "{:?}", problems(&d.w));
    d.own(2);
    assert!(held(&d));
    d.own(3);
    assert!(!held(&d) && pieces(&d.w).is_empty());
    as_on_main("three metals in one hold, each its own stock", &d);
}

/// The answer to a warning leaves no warning: Setup3 says steel, and it stands on Setup2, which says none.
#[test]
fn the_own_stock_is_no_answer_that_leaves_a_warning() {
    let mut d = Doc::blocks(&[STEEL, None, STEEL]);
    (1..=3).for_each(|i| d.face(i));
    assert!(!held(&d));
    let piece = pieces(&d.w).remove(0);
    assert_eq!((piece.silent().len(), piece.with_own_stock()), (1, None));
    assert!(piece.problem().ends_with("or pick \"Its own stock\" for each setup that is another piece"), "{}", piece.problem());
    d.own(3);
    let piece = pieces(&d.w).remove(0);
    assert_eq!(piece.with_own_stock(), Some("Setup2"));
    // The other half: Setup1 states none, and Setup2 cuts in steel before it.
    let mut d = Doc::blocks(&[None, STEEL, None]);
    (1..=3).for_each(|i| d.face(i));
    assert_eq!(pieces(&d.w).remove(0).with_own_stock(), None);
    // Only the setup of the block states none: no pick of a source takes that away.
    let mut d = Doc::blocks(&[None, STEEL]);
    (1..=2).for_each(|i| d.face(i));
    let piece = pieces(&d.w).remove(0);
    assert!(piece.with_own_stock().is_none() && !piece.problem().contains("another piece"), "{}", piece.problem());
}

/// The answer to a hold changes the setups that state another material. One that states none has its own
/// row after that, with its own answer.
#[test]
fn the_answer_to_a_hold_gives_no_word_to_a_silent_setup() {
    let mut d = Doc::blocks(&[STEEL, BRASS, None]);
    (1..=3).for_each(|i| d.face(i));
    assert!(held(&d));
    let steel = WorkMaterial::MildSteel;
    let change: Vec<String> = one(&d).to_change(steel).iter().map(|s| s.setup.clone()).collect();
    assert_eq!(change, ["Setup2"]);
    d.material(2, STEEL);
    let piece = pieces(&d.w).remove(0);
    assert_eq!((held(&d), piece.title().as_str()), (false, "Setup3 states no material. Setup1 and Setup2 say Mild steel for the same piece"));
}

/// A probe whose tool is gone takes no material away.
#[test]
fn a_probe_without_its_tool_is_no_cut() {
    let mut d = copy_in_the_same_hold();
    let probe = catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Probe).expect("a probe");
    d.h.execute(&d.w, AddTool::new(&d.w, "P", probe.1).expect("tool"));
    let kind = KindInfo::ALL.iter().position(|k| k.label == "Probe").expect("a probe kind");
    d.on(2);
    d.suppress(2, true);
    d.h.execute(&d.w, CreateOperation::new(&d.w, "Touch", "P", SrcRef::Stock, seed_params(kind)).expect("a probe operation"));
    assert!(!held(&d));
    let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
    let ops = file["entities"].as_array_mut().expect("entities");
    ops.iter_mut().find(|e| e["name"] == "Touch").expect("Touch")["operation"]["tool"] = json!("Gone");
    let d = Doc::open(&file.to_string());
    let op = camcraft_app::model::find_by_name(&d.w, "Touch").and_then(|e| camcraft_app::model::operation_of(&d.w, &e)).expect("Touch");
    assert_eq!(op.tool, "Gone");
    assert!(!held(&d) && pieces(&d.w).is_empty());
}

/// The line of the page says "(document)" where the document speaks, as the row does.
#[test]
fn the_note_says_that_the_document_speaks() {
    let mut d = copy_in_the_same_hold();
    d.material(2, None);
    d.document(BRASS);
    assert_eq!(one(&d).note("Setup1").as_deref(), Some("Setup2 says Brass (document) for the same piece. The post waits until the two agree."));
    assert_eq!(one(&d).note("Setup2").as_deref(), Some("Setup1 says Mild steel for the same piece. The post waits until the two agree."));
    d.document(Some(WorkMaterial::MildSteel));
    assert!(!held(&d));
}
