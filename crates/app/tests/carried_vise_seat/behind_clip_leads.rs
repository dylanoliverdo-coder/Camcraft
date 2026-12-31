//! #10010: steel that a fit seats, in a stock with a cut before the block where the carry starts, and bodies that
//! depend on a picked block or on the grid. The rows are in `each_answer_of_main_and_the_one_now`.
//! Provenance: our own fixtures.

use super::steel::{Job, block_at, boxed, chain, drill_in, face_in, jaw, slab, takes, turned};
use super::*;

/// Setup1 is 53.72 deep. The own stock of Setup2 is picked, 50 deep and drilled. Setup3 is an empty copy of the
/// first block, and Setup4 takes the part over, turned: the simulation has all 53.72 mm there.
fn a_narrow_picked_block() -> Job {
    let mut j = chain(4, slab([30.0, 20.0], 0.0, 20.0), RAW);
    turned(&mut j, "Setup4");
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(64.0, 50.0, 29.0), 0.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    drill_in(&mut j, "Setup2", "Hole", ("DR-0400", 2.0), 0.0, (29.0, 22.0));
    takes(&mut j, "Setup4");
    j
}

fn finish(j: &mut Job, setup: &str) {
    activate(&j.0, &mut j.1, setup);
    op(&j.0, &mut j.1, "Last", part(), contour(20.0, 6.0));
}

/// A vise of before that is 50 mm open: 1.86 mm of the metal is in each jaw.
pub(super) fn a_vise_in_the_metal_beside_a_picked_block() -> Job {
    let mut j = a_narrow_picked_block();
    let cmd = InsertVise::new(&j.0, &low_vise(12.0).with_opening(50.0), Some("Setup4"), VisePlacement::At(at(0.0, 25.0, -9.0))).expect("a vise");
    j.1.execute(&j.0, cmd);
    finish(&mut j, "Setup4");
    j
}

fn put(j: &mut Job, setup: &str, a: &Accessory, to: Location) {
    j.1.execute(&j.0, InsertAccessory::new(&j.0, a, Some(setup), AccessoryPlacement::At(to)).expect("steel"));
    super::steel::reviewed(&j.0, &mut j.1);
}

/// A block 10 wide, 1.5 mm in the metal beside the picked block.
pub(super) fn a_block_in_the_metal_beside_a_picked_block() -> Job {
    let mut j = a_narrow_picked_block();
    put(&mut j, "Setup4", &Accessory::Block { length: 20.0, width: 10.0, height: 8.0 }, at(0.0, 30.36, 2.0));
    finish(&mut j, "Setup4");
    j
}

/// No own stock is picked: a block in the metal of an empty copy.
pub(super) fn a_block_in_the_metal_behind_a_copy() -> Job {
    let mut j = job_with(Mid::Copy);
    put(&mut j, "Setup3", &Accessory::Block { length: 20.0, width: 10.0, height: 8.0 }, at(0.0, 30.0, 2.0));
    outline(&j.0, &mut j.1, 12.5);
    j
}

/// A block that the real part lies on: in the uncut block, and clear of the metal.
pub(super) fn a_block_under_the_real_part() -> Job {
    let mut j = job_with(Mid::Copy);
    put(&mut j, "Setup3", &Accessory::Block { length: 90.0, width: 80.0, height: 10.0 }, at(0.0, 0.0, -11.0));
    outline(&j.0, &mut j.1, 12.5);
    j
}

/// Setup1 cuts, the own stock of Setup2 is picked and empty, Setup3 has a narrower block and is empty too. The jaw
/// stands in the picked block beside that.
pub(super) fn a_picked_block_through_a_narrow_empty_setup() -> Job {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 26.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    block_at(&mut j, "Setup3", boxed(50.0, 53.72, 29.0), 0.0);
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [30.5, -5.0, 5.0], [40.0, 5.0, 15.0]);
    face_in(&mut j, "Setup4", "Last", 26.5);
    j
}

/// The same, and the jaw is in the top 2 mm that Setup1 cut from its own part.
pub(super) fn the_top_of_a_picked_block_through_a_narrow_empty_setup() -> Job {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 26.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    block_at(&mut j, "Setup3", boxed(50.0, 53.72, 29.0), 0.0);
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [30.5, -5.0, 27.5], [40.0, 5.0, 37.5]);
    drill_in(&mut j, "Setup4", "Last", ("DR-0400", 2.0), 0.0, (29.0, 26.5));
    j
}

/// The clip of Setup2 ends 1.4 mm beside the first block. The grid of a 50 mm cutter takes that strip off too, and
/// the part is 2 mm lower on the grid of the simulation. `small`: Setup3 has a 4 mm drill, which sizes that grid.
fn on_a_strip(small: bool) -> Job {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 20.0), RAW);
    let mut wide = model::tool_of(&j.0, &model::find_by_name(&j.0, TOOL).expect("tool")).expect("tool");
    wide.diameter = 50.0;
    j.1.execute(&j.0, AddTool::new(&j.0, "WIDE", wide).expect("tool"));
    turned(&mut j, "Setup3");
    activate(&j.0, &mut j.1, "Setup1");
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Top", "WIDE", SrcRef::Stock, face(27.0)).expect("a Face"));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Top").expect("its path"));
    activate(&j.0, &mut j.1, "Setup2");
    j.1.execute(&j.0, SetStock::new(&j.0, boxed(62.6, 53.72, 25.0), at(-0.7, 0.0, 0.0)).expect("a block"));
    takes(&mut j, "Setup3");
    activate(&j.0, &mut j.1, "Setup3");
    if small {
        drill_in(&mut j, "Setup3", "Last", ("DR-0400", 2.0), 0.0, (20.0, 19.0));
    }
    j
}

/// How far the stock of the seat check starts from the metal of the simulation.
pub(super) fn the_seat_on_a_strip() -> String {
    let j = on_a_strip(true);
    let body = setup_stock::incoming(&j.0, "Setup3").expect("a body").min[2];
    match held_stock::rough(&j.0, Some("Setup3")).map(|h| h.expect("taken over").whole().expect("a box").min.z) {
        Ok(z) => format!("{:.3} mm apart", (z - body).abs()),
        Err(why) => format!("refused: {why}"),
    }
}

/// The vise was fitted before the drill was there.
pub(super) fn a_vise_that_was_fitted_before_the_small_drill() -> Job {
    let mut j = on_a_strip(false);
    let cmd = InsertVise::new(&j.0, &low_vise(12.0), Some("Setup3"), VisePlacement::FitStockTurned(0.0)).expect("fits");
    j.1.execute(&j.0, cmd);
    drill_in(&mut j, "Setup3", "Last", ("DR-0400", 2.0), 0.0, (20.0, 19.0));
    j
}

/// A picked empty Setup2 and an empty Setup3 with another block; the part is `deep` deep.
fn picked_then_empty(deep: f64, block: StockShape) -> Job {
    let mut j = chain(4, slab([30.0, deep * 0.5], 0.0, 26.0), RAW);
    turned(&mut j, "Setup4");
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    block_at(&mut j, "Setup3", block, 0.0);
    takes(&mut j, "Setup4");
    j
}

fn narrow_or_high(high: bool) -> Job {
    if high { picked_then_empty(48.0, boxed(64.0, 53.72, 35.0)) } else { picked_then_empty(36.0, boxed(64.0, 40.0, 29.0)) }
}

/// The height and the opening of a new vise. The picked block is 53.72 deep and starts at Z -3.
fn new_vise(high: bool) -> String {
    let j = narrow_or_high(high);
    match InsertVise::new(&j.0, &low_vise(12.0), Some("Setup4"), VisePlacement::FitStockTurned(0.0)) {
        Ok(cmd) => format!("Z {:.3}, open {:.3}", seat(&cmd).0, seat(&cmd).1),
        Err(why) => format!("refused: {why}"),
    }
}

pub(super) fn a_new_vise_after_a_narrow_empty_setup() -> String {
    new_vise(false)
}

pub(super) fn a_new_vise_after_a_higher_empty_setup() -> String {
    new_vise(true)
}

/// A vise as `main` fitted it: to the block of Setup3.
fn vise_as_before(high: bool) -> Job {
    let mut j = narrow_or_high(high);
    let (z, open) = if high { (-9.0, 53.72) } else { (-3.0, 40.0) };
    let cmd = InsertVise::new(&j.0, &low_vise(12.0).with_opening(open), Some("Setup4"), VisePlacement::At(at(0.0, open * 0.5, z))).expect("a vise");
    j.1.execute(&j.0, cmd);
    activate(&j.0, &mut j.1, "Setup4");
    // Over the drawn jaws, and in the real ones after the higher block.
    op(&j.0, &mut j.1, "Last", part(), contour(26.0, z + 13.0));
    j
}

pub(super) fn an_old_vise_after_a_narrow_empty_setup() -> Job {
    vise_as_before(false)
}

pub(super) fn an_old_vise_after_a_higher_empty_setup() -> Job {
    vise_as_before(true)
}

/// Setup2 is picked, 40 deep, with a hole. Setup3 is an unedited copy of the first block. `steel` in Setup4.
fn beside_forty(steel: impl FnOnce(&mut Job)) -> Job {
    let mut j = chain(4, slab([30.0, 18.0], 0.0, 24.0), RAW);
    turned(&mut j, "Setup4");
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(64.0, 40.0, 29.0), 0.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    drill_in(&mut j, "Setup2", "Hole", ("DR-0400", 2.0), 0.0, (29.0, 25.0));
    takes(&mut j, "Setup4");
    steel(&mut j);
    activate(&j.0, &mut j.1, "Setup4");
    op(&j.0, &mut j.1, "Last", part(), contour(24.0, 10.0));
    j
}

pub(super) fn a_saved_vise_beside_forty() -> Job {
    beside_forty(|j| {
        let cmd = InsertVise::new(&j.0, &low_vise(12.0).with_opening(40.0), Some("Setup4"), VisePlacement::At(at(0.0, 20.0, -5.0))).expect("a vise");
        j.1.execute(&j.0, cmd);
    })
}

/// Bars that stand on both sides of the picked block, 5 mm of each in the metal.
pub(super) fn parallels_beside_forty() -> Job {
    beside_forty(|j| put(j, "Setup4", &Accessory::Parallels { height: 8.0, thickness: 5.0, length: 60.0, spacing: 41.0 }, at(0.0, 0.0, 2.0)))
}

/// A soft jaw with a nest beside the picked block: the part could lie in it.
pub(super) fn a_nest_beside_forty() -> Job {
    use camcraft_app::accessory::jaw::JawSpec;
    use camcraft_app::accessory::nest::{Nest, NestShape};
    let bore = Nest { shape: NestShape::Circle { diameter: 4.0, centre: [0.0, 14.0] }, depth: 2.0, clearance: 0.0 };
    let nest = Accessory::SoftJaw { width: 60.0, height: 20.0, thickness: 20.0, spec: JawSpec { nest: Some(bore), ..JawSpec::default() } };
    beside_forty(|j| put(j, "Setup4", &nest, at(0.0, 21.0, -5.0)))
}

/// Setup2 is on another machine, and Setup3 has a lower block. The jaw is in the top that Setup1 leaves. The simulation
/// goes over Setup2 and refuses the way, so nobody makes the clip of Setup3. `stated`: the block of Setup2 is set by
/// hand, and else it is a copy.
fn a_lower_block_after_another_machine(stated: bool) -> Job {
    let mut j = chain(4, slab([24.0, 24.0], 2.0, 18.0), RAW);
    turned(&mut j, "Setup4");
    j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, "Setup2", "Tormach 770M").expect("a machine"));
    face_in(&mut j, "Setup1", "Top", 27.0);
    if stated {
        block_at(&mut j, "Setup2", boxed(63.0, 53.72, 29.0), 0.0);
    }
    block_at(&mut j, "Setup3", boxed(64.0, 53.72, 24.0), 0.0);
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [20.0, -5.0, -6.0], [40.0, 5.0, -5.0]);
    drill_in(&mut j, "Setup4", "Last", ("DR-0400", 2.0), 0.0, (20.0, 18.5));
    j
}

pub(super) fn a_stated_block_on_another_machine() -> Job {
    a_lower_block_after_another_machine(true)
}

pub(super) fn a_copy_on_another_machine() -> Job {
    a_lower_block_after_another_machine(false)
}

/// The new vise after the higher empty Setup3 is held by the rest chain, which reads that block. The way out of its
/// line works.
#[test]
fn the_way_out_after_a_picked_block_and_a_higher_one() {
    let (world, mut h) = narrow_or_high(true);
    let cmd = InsertVise::new(&world, &low_vise(12.0), Some("Setup4"), VisePlacement::FitStockTurned(0.0)).expect("fits");
    let z = seat(&cmd).0;
    h.execute(&world, cmd);
    activate(&world, &mut h, "Setup4");
    // 1 mm over the jaws, and in the part of the picked block.
    op(&world, &mut h, "Last", part(), contour(26.0, z + 13.0));
    let why = posting::post_setup_unwritten(&world).expect_err("held by the chain").to_string();
    assert!(why.contains("set the stock of 'Setup3' to the one of 'Setup2', and let 'Setup3' take what 'Setup2' leaves behind"), "{why}");
    activate(&world, &mut h, "Setup3");
    h.execute(&world, SetStock::new(&world, RAW, Location::default()).expect("the block"));
    assert!(pick(&world, &mut h, "Setup3", StockSource::FromPrevious));
    activate(&world, &mut h, "Setup4");
    again(&world, &mut h);
    let post = posting::post_setup_unwritten(&world);
    assert!(post.is_ok(), "{:?}", post.err());
}

/// Setup1 has machine A of its own, and the others have the one of the document: first A, then another one.
#[test]
fn another_machine_of_the_document_is_judged_again() {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 26.0), RAW);
    j.1.execute(&j.0, camcraft_app::commands::LoadMachine::builtin(&j.0, "Tormach 770M").expect("a machine"));
    j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, "Setup1", "Tormach 770M").expect("a machine"));
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(50.0, 53.72, 29.0), 0.0);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.5, -5.0, 5.0], [40.0, 5.0, 15.0]);
    face_in(&mut j, "Setup3", "Last", 26.5);
    assert_eq!(super::steel::answer(&j.0), "in the carried stock");
    let held = || held_stock::rough(&j.0, Some("Setup3")).map(|h| h.is_some());
    assert_eq!(held(), Ok(true));
    j.1.execute(&j.0, camcraft_app::commands::LoadMachine::builtin(&j.0, "VMC 3-axis").expect("a machine"));
    // Nothing was cut on that machine, so the own block of Setup2 lies there (#404), and the jaw stands beside it.
    assert_eq!(held(), Ok(true));
    assert_eq!(super::steel::answer(&j.0), "nothing");
}

/// Setup1 cuts 2 mm off. Of the two setups after it, `passed` takes the part over on another machine and cuts nothing,
/// so the stock passes it (#9181), and the other one is an empty copy.
fn over_a_passed_setup(passed: &str) -> Job {
    let (world, mut h) = job_with(Mid::Two);
    h.execute(&world, SetSetupMachine::builtin(&world, passed, "Tormach 770M").expect("a machine"));
    // The pick is refused where the setups are on two machines, so it is made on one.
    if setup_stock::effective(&world, passed) != Some(StockSource::FromPrevious) {
        assert!(h.undo(&world) && pick(&world, &mut h, passed, StockSource::FromPrevious));
        h.execute(&world, SetSetupMachine::builtin(&world, passed, "Tormach 770M").expect("a machine"));
    }
    activate(&world, &mut h, "Setup3");
    (world, h)
}

/// The height of a new vise in Setup3, or why there is none.
fn new_vise_in_3(world: &World) -> String {
    match fit3(world) {
        Ok(cmd) => format!("Z {:.3}", seat(&cmd).0),
        Err(why) if why.to_string().contains("different machines") => "refused: different machines".into(),
        Err(why) => format!("refused: {why}"),
    }
}

pub(super) fn a_vise_over_a_copy_and_a_passed_setup() -> String {
    new_vise_in_3(&over_a_passed_setup("Setup2b").0)
}

pub(super) fn a_vise_over_a_passed_setup_and_a_copy() -> String {
    new_vise_in_3(&over_a_passed_setup("Setup2").0)
}

/// A cut in the `passed` setup that is off, with a `path` on record or with none. With one the stock stops there. The
/// path is made while all setups are on one machine.
fn over_a_suppressed_cut(passed: &str, path: bool) -> Job {
    let mut j = over_a_passed_setup(passed);
    assert!(j.1.undo(&j.0) && j.1.undo(&j.0), "back to one machine");
    off_in(&mut j, passed, path);
    activate(&j.0, &mut j.1, "Setup3");
    j
}

/// A cut in `setup`, off, and then that setup goes to another machine.
fn off_in(j: &mut Job, setup: &str, path: bool) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Off", TOOL, SrcRef::Stock, face(26.0)).expect("a Face"));
    if path {
        j.1.execute(&j.0, GenerateOperation::new(&j.0, "Off").expect("its path"));
    }
    j.1.execute(&j.0, EditOperationParams::with_suppressed(&j.0, "Off", true).expect("off"));
    j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, setup, "Tormach 770M").expect("a machine"));
}

pub(super) fn a_vise_over_a_suppressed_cut_with_no_path() -> String {
    new_vise_in_3(&over_a_suppressed_cut("Setup2b", false).0)
}

pub(super) fn a_vise_over_a_suppressed_cut_with_a_path() -> String {
    new_vise_in_3(&over_a_suppressed_cut("Setup2b", true).0)
}

/// A suppressed cut is on the way to the block where the carry starts. No kept answer is used when it gets a path: a
/// setup after it takes no stock over then, and the keys have that.
#[test]
fn a_path_of_a_suppressed_cut_is_judged_again() {
    let mut j = chain(6, slab([24.0, 24.0], 0.0, 20.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(60.0, 53.72, 29.0), 0.0);
    for s in ["Setup3", "Setup4", "Setup6"] {
        takes(&mut j, s);
    }
    let cmd = InsertVise::new(&j.0, &low_vise(12.0), Some("Setup6"), VisePlacement::FitStockTurned(0.0)).expect("fits");
    j.1.execute(&j.0, cmd);
    let held = |j: &Job| held_stock::rough(&j.0, Some("Setup6")).map(|h| h.is_some());
    let steps = j.1.done_len();
    for (path, ok) in [(false, true), (true, false), (false, true)] {
        off_in(&mut j, "Setup3", path);
        let said = held(&j);
        assert!(if ok { said == Ok(true) } else { said.as_ref().is_err_and(|why| why.contains("different machines")) }, "path {path}: {said:?}");
        // The kept answer of the seat check too.
        let found = seat_check::findings(&j.0);
        assert_eq!(found.iter().any(|f| f.level == Level::Hold), !ok, "path {path}: {found:?}");
        while j.1.done_len() > steps {
            assert!(j.1.undo(&j.0));
        }
    }
}
