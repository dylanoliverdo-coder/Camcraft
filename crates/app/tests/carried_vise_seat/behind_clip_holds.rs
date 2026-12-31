//! #10010: steel in the stock that a setup takes over, behind an own stock in the same hold. Each job is held,
//! by the chain of the rest, by the uncut block or by the body of the simulation.
//! Provenance: our own fixtures.

use super::*;
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;

pub(super) type Job = (World, History);

/// `n` setups on one block, one after the other, all in the first hold. The part and the block, and three tools.
pub(super) fn chain(n: usize, mesh: Mesh, block: StockShape) -> Job {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    for name in [TOOL, "DR-0400", "DR-0200"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    for i in 1..=n {
        let before = (i > 1).then(|| format!("Setup{}", i - 1));
        h.execute(&world, CreateSetup::new(&world, Some(&format!("Setup{i}")), before.as_deref()).expect("setup"));
    }
    (world, h)
}

pub(super) fn slab(half: [f64; 2], low: f64, high: f64) -> Mesh {
    cube(Point3::new(-half[0], -half[1], low), Point3::new(half[0], half[1], high))
}

pub(super) fn boxed(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

pub(super) fn block_at(j: &mut Job, setup: &str, shape: StockShape, z: f64) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, SetStock::new(&j.0, shape, at(0.0, 0.0, z)).expect("a block"));
}

pub(super) fn turned(j: &mut Job, setup: &str) {
    j.1.execute(&j.0, AlignPartToSetup::preset(&j.0, setup, AlignPreset::FlipX).expect("turn"));
}

pub(super) fn takes(j: &mut Job, setup: &str) {
    assert!(pick(&j.0, &mut j.1, setup, StockSource::FromPrevious), "{setup}");
}

pub(super) fn face_in(j: &mut Job, setup: &str, name: &str, z: f64) {
    activate(&j.0, &mut j.1, setup);
    let mut p = face(z);
    if let OpParams::Face { clearance_z, .. } = &mut p {
        *clearance_z = Height::fixed(80.0);
    }
    op(&j.0, &mut j.1, name, SrcRef::Stock, p);
}

/// One hole on the X axis.
pub(super) fn hole(radius: f64, x: f64, (top, floor): (f64, f64)) -> OpParams {
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: Height::fixed(80.0), retract_z: Some(Height::fixed(60.0)),
        top_z: Height::fixed(top), bottom_z: Some(Height::fixed(floor)), cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 120.0,
        plunge_feed: 120.0, cross: Vec::new(), picks: Default::default(), deep_peck: None,
        holes: vec![Hole { xy: Point2::new(x, 0.0), radius, entry_z: top, floor_z: floor, through: false, stepped: false }],
    }
}

pub(super) fn drill_in(j: &mut Job, setup: &str, name: &str, (tool, radius): (&str, f64), x: f64, (top, floor): (f64, f64)) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, CreateOperation::new(&j.0, name, tool, SrcRef::Stock, hole(radius, x, (top, floor))).expect(name));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, name).expect(name));
}

/// An imported strap over the box from `low` to `high`, tagged for `setup`. Before the first cut: a tag marks each
/// operation for a review that cuts a stock with the strap in it (#10060).
pub(super) fn strap(j: &mut Job, setup: &str, low: [f64; 3], high: [f64; 3]) {
    activate(&j.0, &mut j.1, setup);
    j.1.execute(&j.0, ImportModel::from_mesh("strap", cube(Point3::new(low[0], low[1], low[2]), Point3::new(high[0], high[1], high[2]))));
    j.1.execute(&j.0, TagFixture::new(&j.0, "strap", Some(setup)).expect("a strap"));
}

/// New steel in the stock of an operation asks for a look at that operation, and the note holds the post (#10163). The
/// user looks, so that each hold here says something of the stock.
pub(super) fn reviewed(world: &World, h: &mut History) {
    for (name, e) in camcraft_app::setup::operation_order(world) {
        if !model::operation_meta_of(world, &e).needs_review.is_empty() {
            h.execute(world, camcraft_app::commands::MarkOperationReviewed::new(world, &name).expect("a look"));
        }
    }
}

/// A soft jaw that fills the box from `low` to `high`.
pub(super) fn jaw(j: &mut Job, setup: &str, low: [f64; 3], high: [f64; 3]) {
    let a = Accessory::SoftJaw { width: high[0] - low[0], height: high[2] - low[2], thickness: high[1] - low[1], spec: Default::default() };
    let to = at((low[0] + high[0]) * 0.5, low[1], low[2]);
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, Some(setup), AccessoryPlacement::At(to)).expect("a jaw"));
    reviewed(&j.0, &mut j.1);
}

/// What the gate says of the fixtures of the last setup, in one word for each line.
pub(super) fn answer(world: &World) -> String {
    let last = camcraft_app::setup::names(world).pop().expect("a setup");
    let mine: Vec<String> = fixture::tagged(world, Some(&last)).into_iter().map(|t| format!("fixture '{}'", t.0)).collect();
    let word = |line: &String| {
        mine.iter().any(|f| line.contains(f)).then(|| match line {
            l if l.contains("stands inside the stock carried from") => "in the carried stock",
            l if l.contains("a part of it stands inside the stock that") => "in the uncut stock",
            l if l.contains("could not be judged against the stock") => "not judged",
            _ => "off the stock",
        })
    };
    let words: std::collections::BTreeSet<&str> = posting::verification_report(world).problems.iter().filter_map(word).collect();
    if words.is_empty() { "nothing".into() } else { words.into_iter().collect::<Vec<_>>().join(", ") }
}

/// The new block of Setup2 is empty, and a narrower one clips it later.
fn an_empty_new_block_before_a_narrow_clip() -> Job {
    let mut j = chain(5, slab([30.0, 24.0], 0.0, 26.0), RAW);
    for s in ["Setup2", "Setup3", "Setup4", "Setup5"] {
        turned(&mut j, s);
    }
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    block_at(&mut j, "Setup3", boxed(60.0, 53.72, 29.0), 0.0);
    drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), 0.0, (29.0, 27.0));
    block_at(&mut j, "Setup4", RAW, 0.0);
    takes(&mut j, "Setup5");
    jaw(&mut j, "Setup5", [30.5, -5.0, 5.0], [40.0, -3.0, 15.0]);
    face_in(&mut j, "Setup5", "Last", 27.5);
    j
}

/// The clip of Setup2 is cut on the grid, and the drill of Setup4 makes that grid finer.
fn a_smaller_cutter_in_the_last_setup() -> Job {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 20.0), boxed(60.9, 53.72, 29.0));
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(60.1, 53.72, 25.0), 0.0);
    block_at(&mut j, "Setup3", boxed(60.9, 53.72, 29.0), 0.0);
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [29.0, -5.0, 25.2], [39.0, 5.0, 26.2]);
    drill_in(&mut j, "Setup4", "Last", ("DR-0200", 1.0), 0.0, (29.0, 24.5));
    j
}

/// The same with no wider block after it, so only the body of the simulation has the strip beside the clip. On a
/// coarse grid the clip takes that strip off too.
fn the_grid_of_the_body_is_the_one_of_the_simulation() -> Job {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 20.0), boxed(60.9, 53.72, 29.0));
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(60.1, 53.72, 25.0), 0.0);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.2, -5.0, 25.2], [39.0, 5.0, 26.2]);
    drill_in(&mut j, "Setup3", "Last", ("DR-0200", 1.0), 0.0, (29.0, 24.5));
    j
}

/// Back on a machine that cut before: which part lies there is not known, and the line of the jaw says so.
fn a_body_that_the_simulation_refuses_holds_by_name() -> Job {
    let mut j = chain(4, slab([24.0, 24.0], 0.0, 20.0), RAW);
    j.1.execute(&j.0, SetSetupMachine::builtin(&j.0, "Setup2", "Tormach 770M").expect("a machine"));
    // The block of Setup3 is narrower, so it does not hold the part of Setup1.
    block_at(&mut j, "Setup3", boxed(60.0, 53.72, 29.0), 0.0);
    for (s, z) in [("Setup1", 27.0), ("Setup2", 26.0), ("Setup3", 25.0)] {
        face_in(&mut j, s, &format!("Face{s}"), z);
    }
    takes(&mut j, "Setup4");
    jaw(&mut j, "Setup4", [33.0, -5.0, 5.0], [40.0, 5.0, 15.0]);
    face_in(&mut j, "Setup4", "Last", 24.0);
    j
}

/// Two parts are cut free from one block, and the jaw stands in the frame round them.
fn a_stock_in_pieces_that_nobody_can_tell() -> Job {
    let part = |low: f64, high: f64| cube(Point3::new(low, -20.0, 0.0), Point3::new(high, 20.0, 27.0));
    let mut j = chain(4, part(-40.0, -15.0), boxed(100.0, 100.0, 29.0));
    j.1.execute(&j.0, ImportModel::from_mesh("right", part(15.0, 40.0)));
    turned(&mut j, "Setup3");
    face_in(&mut j, "Setup1", "Top", 27.0);
    for (name, src) in [("Free", "part"), ("Free2", "right")] {
        op(&j.0, &mut j.1, name, SrcRef::Entity(src.into()), contour(27.0, 0.0));
    }
    j.1.execute(&j.0, camcraft_app::commands::RegenerateProgram::new(&j.0));
    jaw(&mut j, "Setup4", [-5.0, 40.0, 5.0], [5.0, 60.0, 6.0]);
    face_in(&mut j, "Setup4", "Last", 27.0);
    j
}

/// Setup2 is picked and empty, Setup3 drills, and Setup4 is an empty copy: the block at the jaw is whole.
fn a_picked_block_that_was_only_drilled() -> Job {
    let mut j = chain(5, slab([30.0, 24.0], 0.0, 26.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    assert!(pick(&j.0, &mut j.1, "Setup2", StockSource::Own));
    takes(&mut j, "Setup3");
    drill_in(&mut j, "Setup3", "Hole", ("DR-0400", 2.0), -20.0, (29.0, 26.5));
    takes(&mut j, "Setup5");
    jaw(&mut j, "Setup5", [25.0, -4.0, 27.5], [45.0, 2.0, 35.5]);
    drill_in(&mut j, "Setup5", "Last", ("DR-0400", 2.0), -10.0, (29.0, 26.5));
    j
}

/// The part is tilted after a narrow block: the metal beside that block is still there.
fn a_tilted_part_wider_than_its_clip() -> Job {
    let mut j = chain(3, slab([24.0, 24.0], 0.0, 27.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(50.0, 53.72, 29.0), 0.0);
    let turn = AlignPartToSetup::turn_by(&j.0, "Setup3", [30.0, 0.0, 0.0], TurnPivot::PartCentre).expect("30 degrees");
    j.1.execute(&j.0, turn);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.5, -5.0, 5.0], [40.0, 5.0, 6.0]);
    face_in(&mut j, "Setup3", "Last", 37.5);
    j
}

/// The floor of the block of Setup2 is 0.019 mm over the metal, and the jaw is 0.017 mm deep in it.
fn a_floor_that_is_a_hair_over_the_metal(up: f64) -> Job {
    let mut j = chain(3, slab([30.0, 24.0], 0.5, 26.0), RAW);
    face_in(&mut j, "Setup1", "Top", 27.0);
    block_at(&mut j, "Setup2", boxed(64.0, 53.72, 29.0 - up), up);
    takes(&mut j, "Setup3");
    jaw(&mut j, "Setup3", [30.5, -5.0, -1.0], [40.0, 5.0, 0.017]);
    face_in(&mut j, "Setup3", "Last", 26.5);
    j
}

/// Setup1 only probes, and Setup2 takes the stock over: the block is whole.
fn a_probe_in_the_setup_before() -> Job {
    let mut j = chain(2, slab([30.0, 24.0], 0.0, 26.0), RAW);
    let tool = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("tool");
    j.1.execute(&j.0, AddTool::new(&j.0, "PRB-0400", tool).expect("tool"));
    takes(&mut j, "Setup2");
    strap(&mut j, "Setup2", [30.5, -5.0, 5.0], [60.0, 5.0, 6.0]);
    activate(&j.0, &mut j.1, "Setup1");
    let mut p = KindInfo::ALL.iter().position(|k| k.label == "Probe").map(seed_params).expect("a probe kind");
    let OpParams::Probe { target, clearance_z, .. } = &mut p else { panic!("a probe") };
    (*target, *clearance_z) = ([0.0, 0.0, 29.0], Height::fixed(60.0));
    j.1.execute(&j.0, CreateOperation::new(&j.0, "Probe", "PRB-0400", SrcRef::Stock, p).expect("a probe"));
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Probe").expect("its path"));
    face_in(&mut j, "Setup2", "Last", 28.0);
    j
}

/// The press of "Seat on the stock" lifts the saved vise into a strap: it is refused, and the strap is named.
fn a_press_that_meets_a_clamp() -> String {
    let (world, mut h) = job_with(Mid::Copy);
    let cmd = fit3(&world).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    let was = pose(&world, &name);
    h.execute(&world, MoveFixture::new(&world, &name, at(was.x, was.y, -3.0)).expect("as it was saved"));
    let mut clamp = Accessory::default_of("strap_clamp").expect("a clamp");
    if let Accessory::StrapClamp { clamp_height, .. } = &mut clamp {
        *clamp_height = 10.0;
    }
    let cmd = InsertAccessory::new(&world, &clamp, Some("Setup3"), AccessoryPlacement::At(at(50.0, 45.0, 0.0))).expect("a clamp");
    let strap = cmd.name().to_owned();
    h.execute(&world, cmd);
    match SeatFixture::new(&world, &name).err().map(|e| e.to_string()) {
        Some(why) if why.contains(&format!("'{strap}'")) => "refused, and the clamp is named".into(),
        Some(why) if why.contains("stands at its stock already") => "refused: it stands at its stock already".into(),
        said => format!("{said:?}"),
    }
}

/// The fit reads the wide block of Setup2 too, and not the narrow one that is cut first.
#[test]
fn the_fit_starts_on_the_block_that_nothing_cut() {
    let j = an_empty_new_block_before_a_narrow_clip();
    let held = held_stock::rough(&j.0, Some("Setup5")).expect("known").expect("taken over").whole().expect("a box");
    let body = setup_stock::incoming(&j.0, "Setup5").expect("a body");
    assert!(near(held.max.x, 32.0) && near(held.max.x, body.max[0]) && near(held.max.z, body.max[2]), "{held:?}, {body:?}");
}

/// A strap in Setup3 over the box from `low` to `high`, and Setup2 is `mid`.
fn strapped(mid: Mid, low: [f64; 3], high: [f64; 3]) -> Job {
    let (world, mut h) = job_after(mid, |j| strap(j, "Setup3", low, high));
    outline(&world, &mut h, 12.5);
    (world, h)
}

/// The same with a block of Setup2 that is 50 wide.
fn strapped_at_a_narrow_block(low: [f64; 3], high: [f64; 3]) -> Job {
    let mut j = strapped(Mid::Copy, low, high);
    block_at(&mut j, "Setup2", boxed(50.0, 53.72, 29.0), 0.0);
    activate(&j.0, &mut j.1, "Setup3");
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Outline").expect("again"));
    j
}

/// The vise of a project of before: at `low`, where the face of Setup1 goes down to `top`.
fn saved(top: f64, low: f64) -> Job {
    let (world, mut h) = job_with(Mid::Copy);
    h.execute(&world, EditOperationParams::new(&world, "Top", face(top)).expect("another depth"));
    h.execute(&world, GenerateOperation::new(&world, "Top").expect("its path"));
    let cmd = InsertVise::new(&world, &low_vise(12.0).with_opening(53.72), Some("Setup3"), VisePlacement::At(at(0.0, 26.86, low))).expect("a vise");
    h.execute(&world, cmd);
    outline(&world, &mut h, 14.0);
    (world, h)
}

/// Each input that `main` holds or refuses beside this change, and its neighbours. The first answer is the one
/// of `main` at af409936ce, as this test read it there. The second one is the answer now. No answer of `main`
/// that holds is lost; one that says nothing can get a hold.
#[test]
fn each_answer_of_main_and_the_one_now() {
    const CHAIN: &str = "in the carried stock";
    const UNCUT: &str = "in the uncut stock";
    const BOTH: &str = "in the carried stock, in the uncut stock";
    const NONE: &str = "nothing";
    const OFF: &str = "off the stock";
    type Row = (&'static str, fn() -> Job, &'static str, &'static str);
    let rows: [Row; 35] = [
        ("1: an empty new block before a narrow clip", an_empty_new_block_before_a_narrow_clip, BOTH, BOTH),
        ("2: a smaller cutter in the last setup", a_smaller_cutter_in_the_last_setup, BOTH, BOTH),
        ("2, beside it: the strip alone", the_grid_of_the_body_is_the_one_of_the_simulation, NONE, CHAIN),
        ("3: a stock in pieces", a_stock_in_pieces_that_nobody_can_tell, UNCUT, BOTH),
        ("4: a picked block that was only drilled", a_picked_block_that_was_only_drilled, UNCUT, BOTH),
        ("5: a tilted part wider than its clip", a_tilted_part_wider_than_its_clip, NONE, CHAIN),
        ("6: a floor 0.019 mm over the metal", || a_floor_that_is_a_hair_over_the_metal(0.019), NONE, CHAIN),
        ("6: a floor 0.021 mm over the metal", || a_floor_that_is_a_hair_over_the_metal(0.021), NONE, CHAIN),
        ("7: a saved vise 0.019 mm too low", || saved(28.981, -3.0), NONE, NONE),
        ("7: a saved vise 0.021 mm too low", || saved(28.979, -3.0), NONE, "off the stock"),
        ("9: a saved vise 2 mm too low", || saved(27.0, -3.0), NONE, "off the stock"),
        ("9, beside it: the vise at the real height", || saved(27.0, -1.0), "off the stock", NONE),
        ("10: a probe in the setup before", a_probe_in_the_setup_before, NONE, UNCUT),
        ("a strap in the air, an empty copy", || strapped(Mid::Copy, [30.5, -5.0, -2.8], [60.0, 5.0, -1.8]), UNCUT, UNCUT),
        ("a strap in the air, a higher block", || strapped(Mid::Higher, [30.5, -5.0, -2.8], [60.0, 5.0, -1.8]), BOTH, BOTH),
        ("a strap in the air, a hole in Setup2", || strapped(Mid::Drills, [30.5, -5.0, -2.8], [60.0, 5.0, -1.8]), CHAIN, CHAIN),
        ("a strap in the metal, an empty copy", || strapped(Mid::Copy, [30.5, -5.0, 5.0], [60.0, 5.0, 6.0]), BOTH, BOTH),
        ("a strap in the air of a narrow block", || strapped_at_a_narrow_block([20.0, -5.0, -2.8], [60.0, 5.0, -1.8]), BOTH, BOTH),
        ("a strap in the metal beside a narrow block", || strapped_at_a_narrow_block([30.5, -5.0, 5.0], [60.0, 5.0, 6.0]), NONE, CHAIN),
        ("a body that the simulation refuses", a_body_that_the_simulation_refuses_holds_by_name, NONE, "not judged"),
        ("a picked own stock, a strap in it", || strapped(Mid::Picked, [30.5, -5.0, -2.8], [60.0, 5.0, -1.8]), UNCUT, BOTH),
        ("a vise 1.86 mm in the metal beside a picked block", leads::a_vise_in_the_metal_beside_a_picked_block, OFF, UNCUT),
        ("a block 1.5 mm in the metal beside a picked block", leads::a_block_in_the_metal_beside_a_picked_block, UNCUT, UNCUT),
        ("a block in the metal behind a copy", leads::a_block_in_the_metal_behind_a_copy, BOTH, BOTH),
        ("a block under the real part, behind a copy", leads::a_block_under_the_real_part, OFF, NONE),
        ("a picked block through a narrow empty setup, beside it", leads::a_picked_block_through_a_narrow_empty_setup, NONE, BOTH),
        ("the same, at its top", leads::the_top_of_a_picked_block_through_a_narrow_empty_setup, NONE, BOTH),
        ("a vise after a picked block and a narrow empty one", leads::an_old_vise_after_a_narrow_empty_setup, NONE, "in the carried stock, off the stock"),
        ("a vise after a picked block and a higher empty one", leads::an_old_vise_after_a_higher_empty_setup, NONE, OFF),
        ("a saved vise 6.86 mm in the metal beside a picked block", leads::a_saved_vise_beside_forty, OFF, UNCUT),
        ("parallels in the metal beside a picked block", leads::parallels_beside_forty, UNCUT, UNCUT),
        ("a soft jaw in the metal beside a picked block", leads::a_nest_beside_forty, UNCUT, UNCUT),
        ("a lower block after a stated one on another machine", leads::a_stated_block_on_another_machine, NONE, "not judged"),
        ("a lower block after a copy on another machine", leads::a_copy_on_another_machine, NONE, "not judged"),
        ("a vise that was fitted before a small drill", leads::a_vise_that_was_fitted_before_the_small_drill, NONE, "in the carried stock, off the stock"),
    ];
    let mut wrong = Vec::new();
    for (what, job, main, now) in rows {
        let said = answer(&job().0);
        println!("ANSWER {what} | main {main} | now {now} | here {said}");
        // A seat that main misses is the one hold that may go: the steel stands at the real stock.
        if said == NONE && main != NONE && main != OFF {
            wrong.push(format!("{what}: a hold of main is gone"));
        }
        if said != now {
            wrong.push(format!("{what}: {said}, and not {now}"));
        }
    }
    // Not steel in the stock: numbers and refusals that read the same body.
    type Other = (&'static str, fn() -> String, &'static str, &'static str);
    let others: [Other; 11] = [
        ("8: the top of a new hole pattern", readers::top_of_a_new_pattern, "Z 29.000", "Z 27.000"),
        ("8: a new stock corner, turned over", readers::a_new_stock_corner, "Z -9.000", "Z -7.000"),
        ("8: a V-Carve 1 mm under the metal", readers::a_carve_under_the_metal, "made", "refused"),
        ("9: the press where a clamp is over the jaw", a_press_that_meets_a_clamp, "refused: it stands at its stock already", "refused, and the clamp is named"),
        ("a new vise after a picked block and a narrow empty one", leads::a_new_vise_after_a_narrow_empty_setup, "Z -3.000, open 40.000", "Z -3.000, open 53.720"),
        ("a new vise after a picked block and a higher empty one", leads::a_new_vise_after_a_higher_empty_setup, "Z -9.000, open 53.720", "Z -3.000, open 53.720"),
        ("a new vise over a copy and a passed setup on another machine", leads::a_vise_over_a_copy_and_a_passed_setup, "Z -3.000", "Z -1.000"),
        ("a new vise over a passed setup on another machine and a copy", leads::a_vise_over_a_passed_setup_and_a_copy, "Z -3.000", "Z -1.000"),
        ("the same with a suppressed cut that has no path", leads::a_vise_over_a_suppressed_cut_with_no_path, "Z -3.000", "Z -1.000"),
        ("the same with a path on record", leads::a_vise_over_a_suppressed_cut_with_a_path, "refused: different machines", "refused: different machines"),
        ("the seat check and the simulation on a strip of 1 mm", leads::the_seat_on_a_strip, "2.000 mm apart", "0.000 mm apart"),
    ];
    for (what, ask, main, now) in others {
        let said = ask();
        println!("ANSWER {what} | main {main} | now {now} | here {said}");
        if said != now {
            wrong.push(format!("{what}: {said}, and not {now}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
