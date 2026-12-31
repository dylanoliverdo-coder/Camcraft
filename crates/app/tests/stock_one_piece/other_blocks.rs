//! Which blank really lies there: a first one that nothing cut, a first setup that cuts and has no stock,
//! and the setup where another part begins.
//! Provenance: our own tests.

use camcraft_app::commands::piece_material::{give_material, keep_own_stock};
use camcraft_app::commands::{CreateOperation, GenerateOperation, SetPostOptions};
use camcraft_app::operation::{Height, KindInfo, OpParams, SrcRef, seed_params};
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::setup_stock;
use camcraft_app::stock_one_piece::pieces;
use camcraft_app::posting;

use super::doc::*;
use super::held::{held, one, problems};

/// Setup1 has a steel block that nothing cuts. The simulation starts on the brass block of Setup2.
#[test]
fn an_unused_first_blank_is_no_part_of_the_piece() {
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.face_to(2, Some(18.0));
    let incoming = |d: &Doc| setup_stock::incoming(&d.generated().w, "Setup2").expect("a body").volume;
    assert!((incoming(&d) - 72_000.0).abs() < 1.0, "the whole block of Setup2");
    assert!(!held(&d) && pieces(&d.w).is_empty(), "{:?}", problems(&d.w));
    let free = d.program().expect("the post");
    // No word on the first one: nothing to warn about.
    d.material(1, None);
    assert!(pieces(&d.w).is_empty());
    d.material(1, STEEL);
    // Its first cut: now the body of Setup1 comes in.
    d.face_to(1, Some(19.0));
    assert!((incoming(&d) - 68_400.0).abs() < 1.0);
    assert!(held(&d));
    // The cut is off: as before it.
    d.suppress(1, true);
    assert!(!held(&d) && d.program().is_ok_and(|text| text == free));
    // Setup3 on the second one is compared with that one, and not with the first.
    d.setup(Some(2));
    d.face_to(3, Some(17.0));
    assert!(!held(&d));
    d.material(3, STEEL);
    assert_eq!(one(&d).facts(), "Setup3 cuts what Setup2 leaves behind");
    // A blank that a setup takes over is on its piece without a cut, as before.
    let mut d = Doc::blocks(&[STEEL, BRASS]);
    d.takes(2);
    d.face(2);
    assert!(held(&d));
}

/// Setup1 has no word and no cut, Setup2 takes it over and cuts in steel, Setup3 has no word and a cut. The
/// file of Setup2 has the warning about Setup1, as before the piece was wider, and the one of Setup3 too.
#[test]
fn each_file_keeps_its_warning_on_a_wider_piece() {
    let mut d = Doc::blocks(&[None, STEEL, None]);
    d.takes(2);
    d.face(2);
    d.face(3);
    let mut d = d.generated();
    let warned = |w: &[String]| w.iter().filter(|w| w.contains("states no material") || w.contains("state no material")).map(|w| w.split(':').next().unwrap_or_default().to_owned()).collect::<Vec<_>>();
    let dir = tempfile::tempdir().expect("a folder");
    let files = posting::post_per_op(&d.w, dir.path(), "p").expect("the files");
    let found: Vec<_> = files.iter().map(|f| (f.op.clone(), warned(&f.posted.warnings))).collect();
    assert_eq!(found, [("Op2".to_owned(), vec!["Op2".to_owned()]), ("Op3".to_owned(), vec!["Op3".to_owned()])]);
    let options = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&d.w) };
    d.h.execute(&d.w, SetPostOptions::new(&d.w, options).expect("the option"));
    let files = posting::post_mounts(&d.w, &dir.path().join("a.nc")).expect("the files");
    assert_eq!(files.iter().map(|f| warned(&f.posted.warnings).len()).collect::<Vec<_>>(), [1, 1]);
}

/// Setup2 is the blank of another part and has no cut. Setup3 takes it over and has no stock of its own.
/// Held in another way, the own stock of Setup2 is a new block, so the answer goes there.
#[test]
fn the_own_stock_is_for_the_setup_where_the_other_part_begins() {
    let job = |turned: bool| {
        let mut d = Doc::blocks(&[BRASS, STEEL]);
        d.document(STEEL);
        d.part();
        d.setup(None);
        if turned {
            d.turned(2);
            d.turned(3);
        }
        d.takes(3);
        d.face(1);
        d.face(3);
        assert!(held(&d));
        d
    };
    let mut d = job(true);
    let piece = one(&d);
    assert_eq!((piece.facts().as_str(), piece.with_own_stock()), ("Setup3 cuts what Setup1 leaves behind", Some("Setup2")));
    assert!(piece.problem().ends_with(", or let Setup2 start from its own stock if it is another piece"), "{}", piece.problem());
    let before = d.text();
    assert!(keep_own_stock(&d.w, &mut d.h, &piece, "Setup3").is_err());
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup2").expect("the answer");
    assert!(!held(&d) && pieces(&d.w).is_empty());
    d.undo(1);
    assert_eq!(d.text(), before);
    // The other blank says a third material: its own stock does not end it, and no line says that it does.
    d.material(2, Some(camcraft_app::tools::WorkMaterial::Copper));
    let piece = one(&d);
    assert!(piece.with_own_stock().is_none() && !piece.problem().contains("another piece"), "{}", piece.problem());
    // In the same hold the body of Setup1 comes past Setup2 also after that pick, so it is no answer.
    let mut d = job(false);
    assert!(one(&d).with_own_stock().is_none() && !one(&d).problem().contains("another piece"), "{}", one(&d).problem());
    d.own(2);
    assert!(held(&d));
    // The way that the line names: a stock for Setup3. Then the pick is there.
    assert!(one(&d).problem().contains("give Setup3 a stock"), "{}", one(&d).problem());
    d.stock(3);
    d.material(3, STEEL);
    let piece = one(&d);
    assert_eq!(piece.with_own_stock(), Some("Setup3"));
    keep_own_stock(&d.w, &mut d.h, &piece, "Setup3").expect("the answer");
    assert!(pieces(&d.w).is_empty());
}

/// Setup2 has its own stock picked and no cut. The metal in Setup3 is the one that the simulation brings
/// in: each row has the volume, and the hold follows it.
#[test]
fn the_metal_comes_past_an_empty_setup_with_an_own_stock() {
    let into = |d: &Doc| setup_stock::incoming(&d.generated().w, "Setup3").expect("a body").volume;
    let job = |second, third, z: f64| {
        let mut d = Doc::blocks(&[STEEL, second, third]);
        d.face_to(1, Some(19.0));
        d.own(2);
        d.face_to(3, Some(z));
        d
    };
    let holds = |d: &Doc, volume: f64, by: Option<&str>| {
        assert!((into(d) - volume).abs() < 1.0, "{} and {volume}", into(d));
        assert_eq!(held(d), by.is_some());
        if let Some(by) = by {
            assert_eq!(one(d).facts(), format!("Setup3 cuts what {by} leaves behind"));
            assert!(d.program().is_err_and(|why| why.contains(&format!("Setup3 cuts what {by} leaves behind"))));
        }
    };
    // Nobody picked in Setup2.
    let mut d = Doc::blocks(&[STEEL, STEEL, BRASS]);
    d.face_to(1, Some(19.0));
    d.face_to(3, Some(18.0));
    holds(&d, 68_400.0, Some("Setup1"));
    // The own stock is picked, and Setup2 is empty.
    holds(&job(STEEL, BRASS, 18.0), 68_400.0, Some("Setup1"));
    // Its block is 30 high.
    let mut d = job(STEEL, BRASS, 18.0);
    d.block(2, 30.0);
    d.material(2, STEEL);
    holds(&d, 68_400.0, Some("Setup1"));
    // It has a cut: the metal is the one of Setup2.
    let mut d = job(STEEL, BRASS, 18.0);
    d.face_to(2, Some(18.5));
    holds(&d, 66_600.0, Some("Setup2"));
    // The cut is off. One click there does not take the hold away.
    d.suppress(2, true);
    holds(&d, 68_400.0, Some("Setup1"));
    // It has a probe only.
    let mut d = job(STEEL, BRASS, 18.0);
    super::metal::probe(&mut d, 2);
    holds(&d, 68_400.0, Some("Setup1"));
    // Setup2 and Setup3 are turned over: the block of Setup2 that nothing cut, 15 high.
    let mut d = Doc::blocks(&[STEEL, STEEL, BRASS]);
    d.part();
    d.block(2, 15.0);
    d.material(2, STEEL);
    d.turned(2);
    d.turned(3);
    d.own(2);
    d.face_to(1, Some(19.0));
    d.face_to(3, Some(14.0));
    assert!(setup_stock::stored(&d.w, "Setup3").is_none());
    holds(&d, 54_000.0, Some("Setup2"));
    // Setup2 is turned over and Setup3 is turned back, each with its own block and no cut: the last one counts.
    let mut d = Doc::blocks(&[STEEL, STEEL, BRASS, STEEL]);
    d.part();
    d.block(3, 15.0);
    d.material(3, BRASS);
    d.turned(2);
    d.own(2);
    d.own(3);
    d.face_to(1, Some(19.0));
    d.face_to(4, Some(14.0));
    let volume = setup_stock::incoming(&d.generated().w, "Setup4").expect("a body").volume;
    assert!((volume - 54_000.0).abs() < 1.0, "{volume}");
    assert!(held(&d) && one(&d).facts() == "Setup4 cuts what Setup3 leaves behind", "{}", one(&d).facts());
    // All cuts are in steel: the brass of the empty Setup2 is in no body.
    holds(&job(BRASS, STEEL, 18.0), 68_400.0, None);
    // Setup3 says by its word that it takes over what Setup2 leaves: the body of Setup1 comes in there too.
    let mut d = job(BRASS, BRASS, 18.0);
    d.takes(3);
    holds(&d, 68_400.0, Some("Setup1"));
}

/// Setup3 is a copy of Setup1 from before that block got higher. Its own stock would hold the post as an old
/// copy, so it is no answer here.
#[test]
fn an_old_copy_is_no_answer() {
    for old in [false, true] {
        let mut d = Doc::blocks(&[BRASS, BRASS]);
        d.block(1, 18.0);
        d.material(1, BRASS);
        d.block(2, if old { 20.0 } else { 18.0 });
        d.material(2, BRASS);
        d.setup(Some(1));
        if old {
            d.block(1, 20.0);
        }
        d.material(1, STEEL);
        d.face_to(1, Some(17.0));
        d.takes(3);
        d.face_to(3, Some(16.0));
        assert!(held(&d));
        assert_eq!(one(&d).with_own_stock(), (!old).then_some("Setup3"));
        assert_eq!(one(&d).problem().contains("another piece"), !old, "{}", one(&d).problem());
        d.own(3);
        assert!(!held(&d));
        assert_eq!(d.program().is_ok(), !old, "{:?}", d.program());
    }
}

/// The page asks for the pick only where it ends the hold, alone or with the pick in each other setup.
#[test]
fn the_page_asks_only_for_a_pick_that_helps() {
    use camcraft_app::tools::WorkMaterial;
    let asks = |d: &Doc| (1..=one(d).0.len()).map(|i| one(d).pick_line(&name(i)).is_some()).collect::<Vec<_>>();
    // Setup3 takes over the empty Setup2 by its word: a pick in Setup2 changes nothing.
    let mut d = Doc::blocks(&[STEEL, BRASS, STEEL]);
    d.takes(3);
    d.face(1);
    d.face(3);
    assert!(held(&d));
    assert_eq!(asks(&d), [false, false, false]);
    d.own(2);
    assert!(held(&d));
    // Three metals: each later setup needs its own pick.
    let mut d = Doc::blocks(&[STEEL, BRASS, Some(WorkMaterial::Copper)]);
    (1..=3).for_each(|i| d.face(i));
    assert_eq!(asks(&d), [false, true, true]);
    // A fourth one in steel with no cut agrees with the first one: nothing is wrong there.
    let mut d = Doc::blocks(&[STEEL, BRASS, Some(WorkMaterial::Copper), STEEL]);
    (1..=3).for_each(|i| d.face(i));
    assert_eq!(asks(&d), [false, true, true, false]);
    // Setup3 goes with Setup2: one pick there.
    let mut d = Doc::blocks(&[STEEL, BRASS, BRASS]);
    (1..=3).for_each(|i| d.face(i));
    assert_eq!(asks(&d), [false, true, false]);
}

/// A contour round the part at stated heights needs no stock.
fn contour(d: &mut Doc, setup: usize) {
    d.on(setup);
    let mut p = (0..KindInfo::ALL.len()).map(seed_params).find(|p| matches!(p, OpParams::Contour { .. })).expect("kind");
    let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &mut p else { panic!("a contour") };
    (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(25.0), Height::fixed(15.0), Height::fixed(5.0));
    let made = CreateOperation::new(&d.w, &format!("Op{setup}"), "T", SrcRef::Entity("part".to_owned()), p).expect("a contour");
    d.h.execute(&d.w, made);
}

/// Setup1 cuts at stated heights and has no stock: the document speaks for it, and its cut counts.
#[test]
fn a_first_setup_that_cuts_without_a_stock_counts() {
    let mut d = Doc::new();
    d.document(BRASS);
    d.part();
    d.setup(None);
    contour(&mut d, 1);
    d.setup(None);
    d.stock(2);
    d.material(2, STEEL);
    contour(&mut d, 2);
    assert!(GenerateOperation::new(&d.w, "Op1").is_ok(), "no stock is necessary");
    println!("CASE 3 | {:?}", d.generated().posts_as_it_is().map(|t| words(&t)));
    assert!(held(&d));
    let piece = one(&d);
    assert_eq!(piece.title(), "One piece, two materials: Setup1 says Brass (document), Setup2 says Mild steel");
    assert!(piece.problem().contains("give Setup1 a stock and state Mild steel there, or"), "{}", piece.problem());
    // The same material, and no cut in Setup1.
    d.material(2, BRASS);
    assert!(!held(&d));
    d.material(2, STEEL);
    d.suppress(1, true);
    assert!(!held(&d) && pieces(&d.w).is_empty());
}

/// Two setups of the piece have one stock: that is no setup beside it, and one answer ends the hold.
#[test]
fn a_stock_that_two_setups_of_the_piece_have_gets_the_answer() {
    let mut d = Doc::blocks(&[BRASS, BRASS, STEEL]);
    d.takes(2);
    d.takes(3);
    (1..=3).for_each(|i| d.face(i));
    let mut file: serde_json::Value = serde_json::from_str(&d.text()).expect("json");
    let two = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
    two["setup"]["stock"] = serde_json::json!("Stock");
    let mut d = Doc::open(&file.to_string());
    let (piece, steel) = (one(&d), STEEL.expect("steel"));
    assert_eq!((piece.0.len(), piece.why_not(steel)), (3, None));
    give_material(&d.w, &mut d.h, &piece, steel).expect("steel");
    assert!(!held(&d));
}
