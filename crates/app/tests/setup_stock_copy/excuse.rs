//! #8830: which cut lets a program pass an old copy. Only a cut in the source
//! setup of the copy or after it, and only when the simulation carries the real
//! block past the copy. In each other chain the simulation starts on the old
//! copy, so the copy holds the post.
//! Gate map: covers app::setup_stock_copy, app::stock_sim (route), app::pattern_folder
//! (off_their_place).
//! Provenance: our own blocks, our own numbers.

use super::*;
use camcraft_app::commands::{CreatePatternFolder, SetPatternInstanceEnabled};
use camcraft_app::schema::{PatternKind, PatternOrder};

/// Setup1 with a block of 60 x 60 x `dz`, and the two tools.
fn first(dz: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    set_stock(&world, &mut h, "Setup1", square(dz), 0.0);
    (world, h)
}

/// The next setup, made from `from` with a copy of its stock.
fn next(world: &World, h: &mut History, from: &str) {
    h.execute(world, CreateSetup::new(world, None, Some(from)).expect("the next setup"));
}

/// `setup` takes what the one before it leaves, and has a Face to Z19.
fn take_and_face(world: &World, h: &mut History, setup: &str, clearance: f64) {
    h.execute(world, SetSetupStockSource::new(world, setup, StockSource::FromPrevious).expect("carry"));
    face_from(world, h, setup, "Last", 19.0, clearance);
}

/// The one line of the clause: `copy` is old by `length` against `source`,
/// and `user` stands on it. The post is held.
fn assert_held(world: &World, copy: &str, source: &str, user: &str, length: &str, case: &str) {
    let why = held(world);
    assert_eq!(why.len(), 1, "{case}: {why:?}");
    assert!(why[0].contains(&format!("setup '{copy}' starts from its own stock, a copy of the stock of setup '{source}'")), "{case}: {why:?}");
    assert!(why[0].contains(length) && why[0].contains(&format!("a rapid in '{user}'")), "{case}: {why:?}");
    assert!(posting::post_setup_unwritten(world).is_err(), "{case}: the post is held");
}

/// The block that the user sets in Setup2 is the source of the copy in Setup3.
/// A Face in Setup1 is on the block before it.
#[test]
fn a_cut_before_the_source_setup_does_not_excuse_the_copy() {
    for (cut, probe, clearance) in [(false, false, 24.0), (true, false, 24.0), (true, true, 24.0), (true, false, 65.0)] {
        let case = format!("cut={cut}, probe={probe}, clearance {clearance}");
        let (world, mut h) = first(40.0);
        if cut {
            face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
        }
        next(&world, &mut h, "Setup1");
        set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
        next(&world, &mut h, "Setup2");
        next(&world, &mut h, "Setup3");
        take_and_face(&world, &mut h, "Setup4", clearance);
        if probe {
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("probe"));
        }
        h.execute(&world, RegenerateProgram::new(&world));
        let posted = posting::post_setup_unwritten(&world);
        assert!(posted.is_ok(), "{case}: an equal copy posts: {:?}", posted.err());

        set_stock(&world, &mut h, "Setup2", square(30.0), 0.0);
        h.execute(&world, RegenerateProgram::new(&world));
        assert_held(&world, "Setup3", "Setup2", "Setup4", "10 mm in +Z", &case);
    }
}

/// The same with Setup2 in a different hold: its block is a new piece, and the
/// Face in Setup1 is on another one.
#[test]
fn a_cut_on_a_different_block_does_not_excuse_the_copy() {
    let (world, mut h) = first(40.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    next(&world, &mut h, "Setup1");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own"));
    set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
    next(&world, &mut h, "Setup2");
    next(&world, &mut h, "Setup3");
    take_and_face(&world, &mut h, "Setup4", 24.0);
    assert!(!setup_stock::same_hold(&world, "Setup1", "Setup2") && setup_stock::same_hold(&world, "Setup2", "Setup3"));
    assert!(held(&world).is_empty(), "{:?}", held(&world));

    set_stock(&world, &mut h, "Setup2", square(30.0), 0.0);
    h.execute(&world, RegenerateProgram::new(&world));
    assert_held(&world, "Setup3", "Setup2", "Setup4", "10 mm in +Z", "a new block");
}

/// The Face is in the source setup, but a block that the user set stands
/// between it and the copy. The simulation goes through each setup then, and is
/// clipped to the copy of 20 where 30 stand.
#[test]
fn a_cut_in_the_source_setup_behind_a_stated_block_does_not_excuse_the_copy() {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup3");
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    set_stock(&world, &mut h, "Setup2", square(30.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    take_and_face(&world, &mut h, "Setup4", 24.0);
    h.execute(&world, RegenerateProgram::new(&world));
    assert_held(&world, "Setup3", "Setup1", "Setup4", "20 mm in +Z", "a stated block between");
}

/// Setup4 holds the part as Setup1 does, with the turned Setup3 between them and
/// no picked source. The simulation enters it from Setup1 with a clip to its own
/// copy of 20, which is as old as the one in Setup2.
#[test]
fn a_clip_to_an_equally_old_copy_does_not_excuse_the_copy() {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 90.0]).expect("turn"));
    next(&world, &mut h, "Setup2");
    face_from(&world, &mut h, "Setup4", "Last", 19.0, 24.0);
    assert_eq!(setup_stock::stored(&world, "Setup4"), None);
    assert_eq!(setup_stock::effective(&world, "Setup4"), Some(StockSource::FromPrevious));
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    h.execute(&world, RegenerateProgram::new(&world));
    assert_held(&world, "Setup2", "Setup1", "Setup4", "20 mm in +Z", "a turned setup between");
}

/// Setup1 (20, later 40, with a Face to Z39.5), Setup2 an old copy, Setup3 turned,
/// and Setup4 in the hold of Setup1 with no picked source. `middle` adds the
/// operation of Setup3.
fn turned_between(middle: impl Fn(&World, &mut History), last: f64, clearance: f64) -> (World, History) {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 90.0]).expect("turn"));
    next(&world, &mut h, "Setup2");
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    middle(&world, &mut h);
    face_from(&world, &mut h, "Setup4", "Last", last, clearance);
    assert_eq!(setup_stock::stored(&world, "Setup4"), None);
    h.execute(&world, RegenerateProgram::new(&world));
    (world, h)
}

/// Setup3 has only a probe. The simulation carries the real block into Setup3,
/// so Setup3 is excused. That says nothing about Setup4: a probe removes no
/// stock, so the simulation enters Setup4 from Setup1 and is clipped to 20.
#[test]
fn the_excuse_of_a_setup_with_a_probe_does_not_pass_to_the_next_setup() {
    let probe = |world: &World, h: &mut History| {
        h.execute(world, SetSetupProbeWorkOffset::new(world, Some("Setup3"), true).expect("probe"));
    };
    let (world, _h) = turned_between(probe, 19.0, 24.0);
    assert_held(&world, "Setup2", "Setup1", "Setup4", "20 mm in +Z", "a probe in the turned setup");
}

/// The control: with a Face in Setup3 the simulation enters Setup4 from Setup3,
/// and carries the real block. The program is right and posts.
#[test]
fn a_cut_after_the_copy_brings_the_real_block_into_the_next_setup() {
    let cut = |world: &World, h: &mut History| face_from(world, h, "Setup3", "Middle", 39.0, 80.0);
    let (world, _h) = turned_between(cut, 38.5, 80.0);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "the program is right for the block of 40: {:?}", posted.err());
}

/// The Face is before the source setup, and the simulation carries what it
/// leaves in one step: the block of Setup3 is equal to the old copy in Setup2.
/// The simulation holds 9.5 mm where the user set 20.
#[test]
fn a_carry_from_before_the_source_setup_does_not_excuse_the_copy() {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    set_stock(&world, &mut h, "Setup3", square(15.0), 0.0);
    next(&world, &mut h, "Setup3");
    next(&world, &mut h, "Setup4");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup5", StockSource::FromPrevious).expect("carry"));
    face_from(&world, &mut h, "Setup5", "Last", 9.0, 24.0);
    set_stock(&world, &mut h, "Setup1", square(10.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 9.5, 80.0);
    set_stock(&world, &mut h, "Setup3", square(20.0), 0.0);
    h.execute(&world, RegenerateProgram::new(&world));
    assert_held(&world, "Setup4", "Setup3", "Setup5", "5 mm in +Z", "a block equal to an old copy");
}

/// The control: a Face in the source setup itself brings its block of 30 past
/// the copy, also with a stated block and a Face before it.
#[test]
fn a_cut_in_the_source_setup_excuses_the_copy() {
    let (world, mut h) = first(40.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    next(&world, &mut h, "Setup1");
    set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
    next(&world, &mut h, "Setup2");
    next(&world, &mut h, "Setup3");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup4", StockSource::FromPrevious).expect("carry"));
    set_stock(&world, &mut h, "Setup2", square(30.0), 0.0);
    face_from(&world, &mut h, "Setup2", "Face2", 29.5, 80.0);
    face_from(&world, &mut h, "Setup4", "Last", 29.0, 80.0);
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "the program is right for the block of 30: {:?}", posted.err());
}

/// A pattern folder with `op` and a second copy 200 mm along X.
fn folder_of(world: &World, h: &mut History, op: &str) -> String {
    let row = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 200.0 };
    let folder = CreatePatternFolder::new(world, &row, PatternOrder::ByTool, &[op.to_owned()]).expect("folder");
    let key = folder.name().to_owned();
    h.execute(world, folder);
    key
}

/// #9101: the Face of the source setup is in a pattern folder with copy 1 off, so
/// the incoming stock does not have its cut and starts on the old copy of 20. The
/// copy then holds the post. With each copy on, the Face excuses it.
#[test]
fn a_cut_that_only_the_other_copies_make_does_not_excuse_the_copy() {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("carry"));
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup3", "Last", 38.5, 80.0);
    let key = folder_of(&world, &mut h, "Face1");
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(held(&world).is_empty(), "each copy on: {:?}", held(&world));
    let top = setup_stock::incoming(&world, "Setup3").expect("incoming").max[2];
    assert!((top - 39.5).abs() < 1e-6, "each copy on: {top}");
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "each copy on: {:?}", posted.err());

    h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("copy 1"));
    h.execute(&world, RegenerateProgram::new(&world));
    assert_held(&world, "Setup2", "Setup1", "Setup3", "20 mm in +Z", "copy 1 off");
    // The carry starts on the copy now, and the Face is before it: the sheet names it too.
    let sheet = camcraft_app::setup_sheet::render(&world, Some("Setup3")).expect("sheet");
    assert!(sheet.contains("not in these numbers: what 'Face1' cuts at the other copies"), "{sheet}");
}

/// #9101: Setup3 and Setup5 are turned, and the Face of Setup3 is in a folder. The
/// rapids of Setup5 are judged after Setup3, with a clip to the old block of 20.
/// Copy 1 off takes that Face out of the incoming stock only: the copy is held as
/// before, although the way from Setup1 carries the real block.
#[test]
fn a_member_with_copy_1_off_does_not_hide_the_clip_behind_its_setup() {
    let (world, mut h) = first(20.0);
    next(&world, &mut h, "Setup1");
    next(&world, &mut h, "Setup2");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 90.0]).expect("turn"));
    next(&world, &mut h, "Setup2");
    next(&world, &mut h, "Setup3");
    assert!(setup_stock::same_hold(&world, "Setup3", "Setup5") && !setup_stock::same_hold(&world, "Setup4", "Setup5"));
    assert_eq!(setup_stock::effective(&world, "Setup5"), Some(StockSource::FromPrevious));
    set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
    face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
    face_from(&world, &mut h, "Setup3", "Middle", 39.0, 80.0);
    face_from(&world, &mut h, "Setup5", "Last", 19.0, 24.0);
    let key = folder_of(&world, &mut h, "Middle");
    for on in [true, false] {
        if !on {
            h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("copy 1"));
        }
        h.execute(&world, RegenerateProgram::new(&world));
        assert_held(&world, "Setup2", "Setup1", "Setup5", "20 mm in +Z", &format!("copy 1 on: {on}"));
    }
}

/// #9101, the control: one more Face of Setup1 is in a folder with copy 1 off. The
/// cuts in no folder bring the real block past the copy in both ways, so the job posts.
#[test]
fn a_member_with_copy_1_off_beside_the_real_cuts_holds_nothing() {
    let cuts = |world: &World, h: &mut History| {
        face_from(world, h, "Setup1", "Extra", 39.25, 80.0);
        face_from(world, h, "Setup3", "Middle", 39.0, 80.0);
    };
    let (world, mut h) = turned_between(cuts, 38.5, 80.0);
    let key = folder_of(&world, &mut h, "Extra");
    h.execute(&world, SetPatternInstanceEnabled::new(&world, &key, 1, false).expect("copy 1"));
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "the program is right for the block of 40: {:?}", posted.err());
}
