//! #7070: the read-back is given the setup stock and the machine travel in the posted work frame
//! of each setup, so a clean program reads "passed" and a rapid through stock or a move past a
//! travel limit is a finding. Provenance: CamCraft's own posted Klartext programs, changed by hand.

use super::super::{plan_of, readback_document, readback_of, Severity, Verdict};
use super::*;
use crate::commands::{
    AddTool, CreateOperation, CreateSetup, DeleteEntity, GenerateOperation, History, SetOperationSetup, SetSetupMachine,
    SetSetupPost, SetSetupWorkOffset, SetStock, SetWcsFlip, SetWcsOrigin,
};
use crate::geometry::Point3;
use crate::operation::{Height, OpParams, SrcRef};
use crate::schema::{Location, PostRef};
use crate::stock::StockShape;

const KLARTEXT: &str = "Heidenhain Klartext";
const PICOMAX: &str = "Fehlmann Picomax 55 (iTNC 530)";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: true, blend_radius: None,
        tilt: None, stepover: 3.0, clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5),
        top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
        picks: Default::default(),
    }
}

fn mount(world: &World, h: &mut History, setup: &str) {
    h.execute(world, SetSetupMachine::builtin(world, setup, PICOMAX).expect("mount the Picomax"));
    h.execute(world, SetSetupPost::new(world, setup, Some(PostRef::Named(KLARTEXT.into()))).expect("Klartext post"));
}

/// A Face job on the Picomax with 60 x 40 x 20 block stock: one setup for each work origin, the
/// second and later setups cloned from the first (with its machine and post). Operation `FaceN` with tool `EM-N` is in `SetupN`.
fn job(origins: &[[f64; 3]]) -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("first setup"));
    let stock = StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    mount(&world, &mut h, "Setup1");
    let mut def = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("catalog tool").1;
    def.rpm = 6000.0;
    for i in 1..=origins.len() {
        let tool = format!("EM-{i}");
        h.execute(&world, AddTool::new(&world, &tool, def.clone()).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, &format!("Face{i}"), &tool, SrcRef::Stock, face()).expect("face"));
    }
    for i in 2..=origins.len() {
        let setup = format!("Setup{i}");
        // The clone keeps the machine and the post of Setup1; it posts at its own preset (slot i-1).
        h.execute(&world, CreateSetup::new(&world, Some(&setup), Some("Setup1")).expect("cloned setup"));
        h.execute(&world, SetSetupWorkOffset::new(&world, &setup, Some(i - 1)).expect("own work offset"));
        h.execute(&world, SetOperationSetup::new(&world, &format!("Face{i}"), Some(&setup)).expect("move the face"));
    }
    for (i, o) in origins.iter().enumerate() {
        let loc = Location { pos: Point3::new(o[0], o[1], o[2]), ..Location::default() };
        h.execute(&world, SetWcsOrigin::for_setup(&world, Some(&format!("Setup{}", i + 1)), loc).expect("work origin"));
    }
    for i in 1..=origins.len() {
        h.execute(&world, GenerateOperation::new(&world, &format!("Face{i}")).expect("generate"));
    }
    world
}

/// The two-setup job with only `FaceN` of `SetupN` left. The built-in Klartext post writes no
/// setup change (it refuses `SetupChange`), so one Klartext program holds one setup; each setup of
/// the job is read back as its own program, in its own work frame.
fn only_setup(n: usize) -> World {
    let world = job(&TWO);
    let mut h = History::default();
    for i in (1..=TWO.len()).filter(|i| *i != n) {
        h.execute(&world, DeleteEntity::new(&world, &format!("Face{i}")).expect("drop the other face"));
    }
    world
}

/// The work origins of the two-setup job: Setup2 is 100 mm along X and 30 mm along -Y.
const TWO: [[f64; 3]; 2] = [[0.0; 3], [100.0, -30.0, 0.0]];

fn program(world: &World) -> crate::posting::Posted {
    crate::posting::post_setup_unwritten(world).expect("the job posts")
}

/// The program with `extra` blocks after the first rapid that follows the `nth` tool call, with
/// every block numbered again from the first number.
fn with_blocks(text: &str, nth: usize, extra: &[String]) -> String {
    let body: Vec<&str> = text
        .lines()
        .map(|l| l.split_once(' ').filter(|(n, _)| n.parse::<u64>().is_ok()).map_or(l, |(_, rest)| rest))
        .collect();
    let call = body.iter().enumerate().filter(|(_, l)| l.starts_with("TOOL CALL")).nth(nth).expect("tool call").0;
    let at = body.iter().enumerate().skip(call + 1)
        .find(|(_, l)| l.starts_with("L ") && l.contains("FMAX") && !l.contains("M140"))
        .expect("a rapid after the tool call").0;
    let mut out: Vec<String> = body.iter().map(|l| (*l).to_owned()).collect();
    out.splice(at + 1..at + 1, extra.iter().cloned());
    let first = text.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
    out.iter().zip(first..).map(|(l, n)| format!("{n} {l}\n")).collect()
}

fn read(world: &World, text: String) -> super::super::ReadbackView {
    let mut posted = program(world);
    posted.program = text;
    readback_of(world, &posted)
}

fn messages<'a>(v: &'a super::super::ReadbackView, rule: &str) -> Vec<&'a str> {
    v.rows.iter().filter(|r| r.rule == rule && r.severity == Severity::Error).map(|r| r.message.as_str()).collect()
}

/// A rapid over the work-frame point (`x`, `y`) at clearance, down to `z`, and up again to the
/// clearance (Z25 of the face).
fn rapid_down(x: f64, y: f64, z: f64) -> Vec<String> {
    vec![format!("L X{x:+.3} Y{y:+.3} FMAX"), format!("L Z{z:+.3} FMAX"), "L Z+25.000 FMAX".to_owned()]
}

fn centre(b: &StockBox) -> [f64; 3] {
    std::array::from_fn(|k| (b.min[k] + b.max[k]) / 2.0)
}

#[test]
fn one_travel_for_the_program_or_none() {
    let a: Travel = [Some((-500.0, 500.0)), Some((-255.0, 255.0)), Some((-147.0, 147.0))];
    let b: Travel = [Some((-400.0, 400.0)), Some((-255.0, 255.0)), Some((-147.0, 147.0))];
    assert_eq!(common_travel(&[a, a]), a);
    assert_eq!(common_travel(&[a, b]), [None; 3], "machines that disagree give no travel");
    assert_eq!(common_travel(&[]), [None; 3]);
}

#[test]
fn the_stock_box_and_the_travel_are_in_the_work_frame_of_each_setup() {
    let world = job(&TWO);
    let (_, ctx) = plan_of(&world).expect("plan");
    assert_eq!(ctx.len(), 2);
    let w = model::stock_world_aabb_for(&world, Some("Setup1")).expect("stock");
    let size = [w.max.x - w.min.x, w.max.y - w.min.y, w.max.z - w.min.z];
    assert_eq!(size, [60.0, 40.0, 20.0]);
    for (c, (setup, o)) in ctx.iter().zip([("Setup1", [0.0; 3]), ("Setup2", [100.0, -30.0, 0.0])]) {
        let (_, origin) = posting::wcs_context(&world, Some(setup));
        assert_eq!(origin, o, "{setup}");
        let w = model::stock_world_aabb_for(&world, Some(setup)).expect("stock");
        let want = StockBox {
            min: [w.min.x - o[0], w.min.y - o[1], w.min.z - o[2]],
            max: [w.max.x - o[0], w.max.y - o[1], w.max.z - o[2]],
        };
        assert_eq!(c.stock.as_ref(), Some(&want), "{setup}");
        assert_eq!(c.tool_radius, 2.0, "{setup}: EM-0400 is 4 mm across");
    }
    let s1 = ctx[0].stock.as_ref().expect("stock 1");
    let s2 = ctx[1].stock.as_ref().expect("stock 2");
    assert_eq!([s1.min[0] - s2.min[0], s1.min[1] - s2.min[1], s1.min[2] - s2.min[2]], [100.0, -30.0, 0.0]);
    let t = [Some((-500.0, 500.0)), Some((-255.0, 255.0)), Some((-147.0, 147.0))];
    assert_eq!(program_travel(&world), t, "the Picomax file's travel, X Y Z");
}

#[test]
fn a_clean_program_with_an_offset_work_origin_reads_passed() {
    let worlds = [("one setup at X12.5 Y-7.5", job(&[[12.5, -7.5, 0.0]])), ("Setup1", only_setup(1)), ("Setup2", only_setup(2))];
    for (what, world) in worlds {
        let v = readback_document(&world).expect("the job posts");
        assert_eq!((v.verdict, v.blocks_post), (Verdict::Passed, false), "{what}: {v:?}");
        assert!(v.rows.is_empty(), "{what}: {v:?}");
    }
}

#[test]
fn a_rapid_through_the_stock_is_found_in_the_work_frame_of_its_setup() {
    for (n, name) in [(1, "Face1"), (2, "Face2")] {
        let world = only_setup(n);
        let (_, ctx) = plan_of(&world).expect("plan");
        let b = ctx[0].stock.as_ref().expect("stock");
        let c = centre(b);
        let v = read(&world, with_blocks(&program(&world).program, 0, &rapid_down(c[0], c[1], c[2])));
        let want = format!("rapids to Z{:.3} inside the stock (top Z{:.3}) off the plan ({name})", c[2], b.max[2]);
        // A finding quotes its program line first: `"<line>": <what>`.
        let line = format!("L Z{:+.3} FMAX", c[2]);
        let first = messages(&v, "rapid-in-stock").first().copied().unwrap_or_default();
        assert!(first.starts_with('"') && first.contains(&line) && first.ends_with(&format!("\": {want}")), "{name}: {first} / {v:?}");
        assert_eq!((v.verdict, v.blocks_post), (Verdict::Failed, true), "{name}");
    }
}

#[test]
fn a_rapid_over_the_world_stock_but_beside_the_work_stock_is_not_in_the_stock() {
    // Setup2's origin is 100 mm along X: the world centre of its stock lies 70 mm beside the stock in
    // its work frame, so a rapid there misses the stock. A world-frame box would call it a finding.
    let world = only_setup(2);
    let w = model::stock_world_aabb_for(&world, Some("Setup2")).expect("stock");
    let c = [(w.min.x + w.max.x) / 2.0, (w.min.y + w.max.y) / 2.0, (w.min.z + w.max.z) / 2.0];
    let v = read(&world, with_blocks(&program(&world).program, 0, &rapid_down(c[0], c[1], c[2])));
    assert_eq!(messages(&v, "rapid-in-stock"), Vec::<&str>::new(), "{v:?}");
    assert!(v.rows.iter().all(|r| r.rule != "rapid-in-stock"), "the rule ran: {v:?}");
}

#[test]
fn a_move_past_the_travel_is_found_in_each_setup() {
    for n in [1, 2] {
        let world = only_setup(n);
        let v = read(&world, with_blocks(&program(&world).program, 0, &["L X+505.000 FMAX".to_owned()]));
        // Each move until the next X word stays at X505, so each says the same.
        let found = messages(&v, "travel-limits");
        let want = "X505.0000 is past the X stroke -500.0000..500.0000";
        assert!(!found.is_empty() && found.iter().all(|m| m.ends_with(&format!(": {want}"))), "Setup{n}: {v:?}");
        assert!(found[0].contains("L X+505.000 FMAX"), "the finding quotes the move: {found:?}");
        assert_eq!((v.verdict, v.blocks_post), (Verdict::Failed, true));
    }
    // At the limit is inside it.
    let world = only_setup(2);
    let v = read(&world, with_blocks(&program(&world).program, 0, &["L X+500.000 FMAX".to_owned()]));
    assert_eq!(messages(&v, "travel-limits"), Vec::<&str>::new(), "{v:?}");
}

#[test]
fn a_flipped_second_setup_is_never_read_as_passed() {
    // The read-back applies no flip to the stock or the plan. The built-in Klartext post refuses a
    // mirrored program by name, so nothing is read back (`qualify_source` refuses a flip too).
    let world = only_setup(2);
    let mut h = History::default();
    h.execute(&world, SetWcsFlip::for_setup(&world, Some("Setup2"), [true, false, false]).expect("flip X"));
    let refusal = readback_document(&world).expect_err("a flipped work offset is read back");
    assert!(refusal.contains("setup 'Setup2': its WCS (preset 2) has its X axis flipped"), "{refusal}");
}

