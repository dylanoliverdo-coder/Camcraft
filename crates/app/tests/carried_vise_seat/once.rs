//! The seat check costs a read of the stock: one state of a document is judged
//! once, whoever asks.
//! Provenance: our own fixtures.

use super::*;

use camcraft_app::commands::{CreatePatternFolder, EditPatternFolder, MoveFixture, PatternEdit, SetPatternInstanceEnabled};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::seat_check::judgements;

/// The faced job in a right vise with a cut in Setup2.
fn right_job() -> (World, History, String) {
    let (world, mut h) = job(false, Some(AlignPreset::FlipX));
    let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some("Setup2"), VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    op(&world, &mut h, "Outline", part(), contour(27.0, 15.0));
    (world, h, name)
}

#[test]
fn one_post_judges_the_document_once() {
    let (world, mut h, vise) = right_job();
    let before = judgements();
    assert!(posting::post_setup_unwritten(&world).is_ok(), "a right job posts");
    assert_eq!(judgements() - before, 1, "one post, one judgement");
    let _ = (posting::verification_gate(&world), seat_check::findings(&world), posting::post_setup_unwritten(&world));
    assert_eq!(judgements() - before, 1, "and the gate, the list and a second post read the same");
    // Each change of the document is judged again, and the old answer is not used.
    h.execute(&world, MoveFixture::new(&world, &vise, at(0.0, 26.86, -2.0)).expect("move"));
    assert!(of(&world, Level::Hold).len() == 1 && judgements() - before == 2, "the vise moved");
    assert!(h.undo(&world) && of(&world, Level::Hold).is_empty(), "and back");
    activate(&world, &mut h, "Setup1");
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 66.0, dy: 53.72, dz: 29.0 }, Location::default()).expect("stock"));
    let asked = judgements();
    let _ = seat_check::findings(&world);
    assert_eq!(judgements() - asked, 1, "the stock changed");
}

/// #9101: the face of Setup1 is in a pattern folder, and Setup2 has a fixture and
/// no operation yet. An edit of the folder changes the stock round the fixture,
/// and no move, so the kept answer must not be used. The face is made again after
/// each edit: it is judged at each copy (#9281). Each row: the
/// fixture, and how many findings hold the post while the face is cut and while
/// it is not.
#[test]
fn an_edit_of_the_folder_ahead_is_judged_again() {
    type Put = fn(&World, &mut History);
    let raw: Put = |w, h| drop(vise_on_raw(w, h, 12.0));
    let faced: Put = |w, h| {
        let p = low_vise(12.0).with_opening(53.72);
        h.execute(w, InsertVise::new(w, &p, Some("Setup2"), VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise"));
    };
    let steel: Put = |w, h| import(w, h, "Steel", &[(Point3::new(-10.0, -4.0, 5.0), Point3::new(10.0, 4.0, 15.0))]);
    let rows = [("a vise at the raw block", raw, 1, 0), ("a vise at the faced side", faced, 0, 1), ("an imported block in the stock", steel, 0, 1)];
    for (what, put, cut, uncut) in rows {
        let (world, mut h) = job(false, Some(AlignPreset::FlipX));
        let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
        let folder = CreatePatternFolder::new(&world, &row, PatternOrder::ByTool, &["Top".to_owned()]).expect("folder");
        let key = folder.name().to_owned();
        h.execute(&world, folder);
        put(&world, &mut h);
        let judge = |h: &mut History, step: &str, holds: usize| {
            h.execute(&world, GenerateOperation::new(&world, "Top").expect("again"));
            let kept = seat_check::findings(&world);
            seat_check::forget();
            assert_eq!(format!("{kept:?}"), format!("{:?}", seat_check::findings(&world)), "{what}, {step}: kept and fresh");
            assert_eq!(of(&world, Level::Hold).len(), holds, "{what}, {step}: {kept:?}");
        };
        let switch = |h: &mut History, on: bool| h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, on).expect("copy 1"));
        let suppress = |h: &mut History, yes: bool| {
            let edit = PatternEdit { suppressed: Some(yes), ..Default::default() };
            h.execute(&world, EditPatternFolder::new(&world, &key, &edit).expect("suppress"));
        };
        judge(&mut h, "each copy on", cut);
        switch(&mut h, false);
        judge(&mut h, "copy 1 off", uncut);
        suppress(&mut h, true);
        judge(&mut h, "the folder suppressed", cut);
        suppress(&mut h, false);
        judge(&mut h, "copy 1 off again", uncut);
        switch(&mut h, true);
        judge(&mut h, "copy 1 on again", cut);
    }
}
