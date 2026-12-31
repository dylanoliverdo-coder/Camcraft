//! #9727: a 3+2 pocket in the front face of a block on a machine whose head
//! tilts. The post writes the clearance height of the plane as the Z of the
//! upright tool, goes to X/Y there, and turns the head in one rapid to the
//! tilted start. The block is 40 mm high and its front face is at Y-20:
//!
//! - Plane origin Z20, clearance 25 (5 mm off the face): the upright tool
//!   crosses at Z25, 15 mm under the top, 3 mm in the face.
//! - Plane origin Z40, clearance 43 or 45 (3 or 5 mm off the face): the traverse
//!   is over the block, and the rapid that turns the head goes 2.66 or 1.00 mm
//!   through its top edge.
//! - 15 mm off the face, and at the default clearance (Z65), the way is free.
//!
//! A slot on the stock gives the same reads for a head that turns in B, and for a
//! tilt of 30 degrees. A tilt in A and B together is read in the joints that the post
//! writes: on this machine A carries B, so they are not the letters of the plane.
//!
//! Provenance: the job of the issue, our own synthetic block; no vendor material.
//!
//! Gate map (#9727): covers app::operation (first_traverse_head,
//! first_traverse_live), machine::head_turn, machine::tilt_chain, sim::verify (warning).

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetPostScriptOptions, SetStock, SetWcsOrigin, TagFixture};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::machine::AxisLimits;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt, first_traverse_entity_warnings};
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

const HEAD: &str = "Tilt-head 5-axis";

/// The block X -30..30, Y -20..20, Z 0..40 with a round blind pocket in its front
/// face: 24 mm in diameter, 8 mm deep, centre X0 Z20.
fn part() -> Mesh {
    let ring: Vec<(f64, f64)> = (0..64).map(|i| (std::f64::consts::TAU * f64::from(i) / 64.0).sin_cos()).map(|(s, c)| (12.0 * c, 12.0 * s)).collect();
    let up = super::pocket_support::block_with_pocket(30.0, 20.0, &ring, 32.0, 40.0);
    // A quarter turn about X puts the open side (+Z) on -Y.
    let turned = |p: Point3| Point3::new(p.x, 20.0 - p.z, p.y + 20.0);
    Mesh::from_facets(up.facets.iter().map(|t| Triangle::new(turned(t.a), turned(t.b), turned(t.c))).collect::<Vec<_>>())
}

pub(super) struct Job<'a> {
    pub(super) machine: &'a str,
    pub(super) post: &'a str,
    /// The height of the plane's origin on the face.
    pub(super) origin: f64,
    pub(super) clearance: f64,
    /// The A and B of the plane: A on the front face, B on the right one.
    pub(super) tilt: (f64, f64),
    /// The X and Y of the plane's origin, where it is not on a face.
    pub(super) at: Option<(f64, f64)>,
    /// Where a slot starts in the plane; it goes to the point opposite the origin.
    pub(super) slot: Option<(f64, f64)>,
    pub(super) tool_d: f64,
    /// The box of a clamp.
    pub(super) clamp: Option<(Point3, Point3)>,
}

pub(super) const JOB: Job<'static> = Job { machine: HEAD, post: "Fanuc", origin: 20.0, clearance: 65.0, tilt: (90.0, 0.0), at: None, slot: None, tool_d: 16.0, clamp: None };

pub(super) fn world_of(job: &Job<'_>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 40.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, job.machine).expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(job.post.into())).expect("post"));
    let em = catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == camcraft_app::tools::ToolKind::EndMill).expect("a flat end mill");
    let em = Tool { diameter: job.tool_d, flute_len: 40.0, shank_d: 16.0, shank_len: 20.0, holder_d: 40.0, holder_len: 60.0, rpm: 8000.0, ..em };
    h.execute(&world, AddTool::new(&world, "EM16", em).expect("tool"));
    if job.tilt == JOB.tilt {
        h.execute(&world, ImportModel::from_mesh("part", part()));
    }
    if let Some((lo, hi)) = job.clamp {
        h.execute(&world, ImportModel::from_mesh("clamp", cube(lo, hi)));
        h.execute(&world, TagFixture::new(&world, "clamp", None).expect("fixture"));
    }
    let (a_deg, b_deg) = job.tilt;
    let (x, y) = job.at.unwrap_or(if b_deg == 0.0 { (0.0, -20.0) } else { (30.0, 0.0) });
    let origin = [x, y, job.origin];
    let tilt = Some(Tilt { basis_version: 1, a_deg, b_deg, origin });
    let (source, params) = if job.tilt == JOB.tilt { (SrcRef::Entity("part".into()), pocket(job, tilt)) } else { (SrcRef::Stock, slot(job, tilt)) };
    h.execute(&world, CreateOperation::new(&world, "P", "EM16", source, params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P").expect("generate"));
    world
}

fn slot(job: &Job<'_>, tilt: Option<Tilt>) -> OpParams {
    // The local X of a plane on a face goes along the face. The local Y of the B plane
    // goes up, so its slot is 10 mm under the top: a true strike, not a touch.
    let (x, y) = if job.at.is_some() { (4.0, 0.0) } else { (10.0, if job.tilt.1 == 0.0 { 0.0 } else { -10.0 }) };
    let (a, b) = job.slot.map_or((Point2::new(-x, y), Point2::new(x, y)), |(x, y)| (Point2::new(x, y), Point2::new(-x, -y)));
    OpParams::Slot {
        a,
        b,
        width: job.tool_d,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(job.clearance),
        retract_z: None,
        top_z: Height::fixed(job.origin),
        bottom_z: Height::fixed(job.origin - 0.5),
        stepdown: 0.5,
        stepover: 4.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn pocket(job: &Job<'_>, tilt: Option<Tilt>) -> OpParams {
    OpParams::Pocket {
        floor_stock: 0.0,
        pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(job.clearance),
        retract_z: None,
        top_z: Height::fixed(job.origin),
        bottom_z: Height::fixed(job.origin - 8.0),
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        corner_relief: Default::default(),
        picks: Default::default(),
    }
}

/// The findings that hold the post, as the user reads them, and the program.
pub(super) fn run(job: &Job<'_>) -> (Vec<Warning>, Result<String, String>) {
    let world = world_of(job);
    (held_in(&world), posting::post_setup_unwritten(&world).map(|p| p.program).map_err(|e| e.to_string()))
}

pub(super) fn held_in(world: &World) -> Vec<Warning> {
    let op = model::find_by_name(world, "P").expect("op");
    first_traverse_entity_warnings(world, &op).into_iter().filter(Warning::blocks_post).collect()
}

/// The clear height of a held job. The job with it has no finding, and it posts.
pub(super) fn cleared(job: &Job<'_>, held: &[Warning]) -> f64 {
    let named = held.iter().find_map(|w| if let Warning::HeadTurnHit { clear_mm, .. } = w { *clear_mm } else { None });
    let clearance = named.unwrap_or_else(|| panic!("no clear height: {held:?}"));
    assert!(clearance > job.clearance, "{clearance} is no raise");
    let (held, posted) = run(&Job { clearance, ..*job });
    assert!(held.is_empty(), "{clearance}: {held:?}");
    posted.unwrap_or_else(|e| panic!("{clearance}: {e}"));
    clearance
}

#[test]
fn the_upright_tool_under_the_top_of_the_block_is_held() {
    let job = Job { clearance: 25.0, ..JOB };
    let (held, posted) = run(&job);
    let [low, turn] = held[..] else { panic!("{held:?}") };
    assert!(matches!(low, Warning::FirstTraverseLow { at: 0, height_mm: 25.0, top_mm: 40.0, fixture: false, tilted: false, lathe: false }), "{low:?}");
    assert!(matches!(turn, Warning::HeadTurnHit { at: 0, height_mm: 25.0, fixture: false, .. }), "{turn:?}");
    let refusal = posted.expect_err("the program must not post");
    assert!(refusal.contains("the first rapid (move 0)") && refusal.contains("Z25.000, under the stock top at Z40.000"), "{refusal}");
    assert!(cleared(&job, &held) > 40.0);
}

#[test]
fn the_rapid_that_turns_the_head_through_the_edge_is_held() {
    // 3 mm and 5 mm off the face: 2.66 mm and 1.00 mm deep.
    for clearance in [43.0, 45.0] {
        let job = Job { origin: 40.0, clearance, ..JOB };
        let (held, posted) = run(&job);
        assert!(matches!(held[..], [Warning::HeadTurnHit { at: 0, height_mm, fixture: false, .. }] if height_mm == clearance), "{clearance}: {held:?}");
        let clear = cleared(&job, &held);
        let refusal = posted.expect_err("the program must not post");
        assert!(refusal.contains("turns the head on the way") && refusal.contains("can go through the stock"), "{clearance}: {refusal}");
        assert!(refusal.contains(&format!("raise the clearance height to {clear:.3} mm, at which this turn is clear")), "{clearance}: {refusal}");
    }
}

/// The same on the right face, for the B of the head.
#[test]
fn a_head_that_turns_in_b_is_read_the_same() {
    let near = Job { origin: 40.0, clearance: 43.0, tilt: (0.0, 90.0), ..JOB };
    let (held, posted) = run(&near);
    assert!(matches!(held[..], [Warning::HeadTurnHit { at: 0, fixture: false, .. }]), "{held:?}");
    posted.expect_err("the program must not post");
    cleared(&near, &held);
}

/// The turn at 30 degrees has 1.4 to 1.8 mm of air at these clearances (#9905, second
/// review). The verdict does not change from one to the next.
#[test]
fn a_turn_with_air_is_not_held_at_any_clearance() {
    for k in 0..12 {
        let clearance = 43.0 + 0.04 * f64::from(k);
        let (held, _) = run(&Job { origin: 40.0, clearance, tilt: (30.0, 0.0), ..JOB });
        assert!(held.is_empty(), "{clearance}: {held:?}");
    }
}

/// Tilts in A and B together, with a 63 mm cutter: the A and B of the plane, the X, Y
/// and Z of its origin, and the clearance. The way of the joints goes 0.93 to 1.96 mm in the block
/// (#9905, first review). The way of the letters of the plane is clear of it.
const COMPOUND: [[f64; 6]; 6] = [
    [84.0, -88.0, -30.0, -20.0, 26.0, 49.0],
    [80.0, -46.0, -30.0, -20.0, 27.0, 49.0],
    [72.0, -87.0, -30.0, -20.0, 26.0, 48.0],
    [82.0, -70.0, -30.0, -20.0, 25.0, 49.0],
    [-81.0, -86.0, -30.0, 20.0, 28.0, 50.0],
    [-85.0, -60.0, -30.0, 20.0, 27.0, 50.0],
];

#[test]
fn a_tilt_in_a_and_b_is_read_in_the_joints_that_are_posted() {
    for [a, b, x, y, origin, clearance] in COMPOUND {
        let tilt = (a, b);
        let job = Job { origin, clearance, tilt, at: Some((x, y)), tool_d: 63.0, ..JOB };
        let (held, posted) = run(&job);
        assert!(held.iter().any(|w| matches!(w, Warning::HeadTurnHit { at: 0, fixture: false, .. })), "{tilt:?}: {held:?}");
        posted.expect_err("the program must not post");
        cleared(&job, &held);
    }
}

/// B 180 and B -180 are one pose, with one turn of the head (A105 B0). The start is 45 mm
/// off the face, so the turn is clear. The rim of the tilted cutter goes in the face on the
/// next rapid: that finding is not of this law, and it is the same on the three.
#[test]
fn a_plane_at_b_minus_180_is_read_as_the_one_at_b_180() {
    let read = |b: f64| run(&Job { tilt: (75.0, b), at: Some((0.0, -20.0)), ..JOB }).0;
    let rows = [180.0, -180.0, -179.9999].map(|b| (b, read(b)));
    for (b, held) in &rows {
        assert!(!held.iter().any(|w| matches!(w, Warning::HeadTurnHit { .. })), "B{b}: {rows:?}");
        assert_eq!(format!("{held:?}"), format!("{:?}", rows[0].1), "B{b}");
    }
}

/// At 30 degrees the start is over the block and the way is free. A tall clamp
/// behind the block is under the clearance plane, and it is in the way of the upright
/// tool.
#[test]
fn a_tilt_of_30_degrees_is_held_for_the_upright_tool_only() {
    let near = Job { origin: 40.0, clearance: 43.0, tilt: (30.0, 0.0), ..JOB };
    let (held, posted) = run(&near);
    assert!(held.is_empty(), "{held:?}");
    posted.expect("the program posts");
    let clamp = Some((Point3::new(-10.0, 22.0, 0.0), Point3::new(10.0, 28.0, 60.0)));
    let (held, posted) = run(&Job { clamp, ..near });
    assert!(held.iter().any(|w| matches!(w, Warning::FirstTraverseLow { height_mm: 43.0, top_mm: 60.0, fixture: true, tilted: false, .. })), "{held:?}");
    posted.expect_err("the program must not post");
}

/// What holds the job on its machine with `change` made to the axes.
fn held_with(job: &Job<'_>, change: impl Fn(&mut AxisLimits)) -> Vec<Warning> {
    let world = world_of(job);
    let mut head = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
    head.axes.iter_mut().for_each(change);
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "head.mch".into(), Some(head)).expect("machine"));
    held_in(&world)
}

/// 7 mm off the face, the flank of an upright tool that goes down first is 1 mm in
/// the block. A slow head does that. A fast head is turned before Z is down.
#[test]
fn a_head_that_turns_slower_than_z_goes_down_is_held() {
    let job = Job { origin: 40.0, clearance: 47.0, ..JOB };
    let turns_at = |rate: Option<f64>| held_with(&job, |a| a.rapid = if a.rotary { rate } else { a.rapid });
    let hit = |rate| turns_at(rate).iter().any(|w| matches!(w, Warning::HeadTurnHit { fixture: false, .. }));
    assert!(!hit(Some(1.0e7)), "a fast head");
    assert!(hit(Some(100.0)), "a slow head");
    assert!(hit(None), "a rate that is not stated is read as each of the two");
}

/// The first rapids of the program: each line up to the one that turns the head.
fn first_rapids(program: &str) -> Vec<&str> {
    let lines: Vec<&str> = program.lines().map(str::trim).collect();
    let from = lines.iter().position(|l| l.contains("G43.4")).expect("tool centre point control");
    let turn = lines.iter().position(|l| l.contains("A90.")).expect("the head turns");
    lines[from + 1..=turn].to_vec()
}

#[test]
fn a_start_clear_of_the_face_posts_as_before() {
    for (origin, clearance, z, y) in [(40.0, 55.0, "Z55.", "Y-35."), (20.0, 65.0, "Z65.", "Y-65.")] {
        let (held, posted) = run(&Job { origin, clearance, ..JOB });
        assert!(held.is_empty(), "{origin}, {clearance}: {held:?}");
        let program = posted.unwrap_or_else(|e| panic!("{origin}, {clearance}: {e}"));
        let rapids = first_rapids(&program);
        let [up, over, turn] = rapids[..] else { panic!("{rapids:?}") };
        assert!(up.ends_with(z) && !up.contains('X'), "{rapids:?}");
        assert!(over.contains(y) && !over.contains('Z') && !over.contains('A'), "{rapids:?}");
        assert!(turn.contains(y) && turn.contains("A90.") && turn.contains("B0."), "{rapids:?}");
    }
}

/// A clamp is read as the stock is: over it, and on the way of the turn.
#[test]
fn a_clamp_in_the_way_of_the_first_rapids_is_held() {
    let clear = Job { origin: 40.0, clearance: 55.0, ..JOB };
    let beside = |top: f64| Some((Point3::new(-10.0, -32.0, 0.0), Point3::new(10.0, -26.0, top)));
    let (held, _) = run(&Job { clamp: beside(60.0), ..clear });
    assert!(held.iter().any(|w| matches!(w, Warning::FirstTraverseLow { height_mm: 55.0, top_mm: 60.0, fixture: true, tilted: false, .. })), "{held:?}");
    let (held, _) = run(&Job { clamp: beside(50.0), ..clear });
    assert!(held.iter().any(|w| matches!(w, Warning::HeadTurnHit { fixture: true, .. })), "{held:?}");
}

/// The finding names no height that is over the Z travel of the machine.
#[test]
fn a_clear_height_that_the_machine_cannot_reach_is_not_named() {
    let job = Job { origin: 40.0, clearance: 43.0, ..JOB };
    let named = |top: f64| held_with(&job, |a| if a.name == "Z" { a.travel = Some((-500.0, top)) }).iter().find_map(|w| if let Warning::HeadTurnHit { clear_mm, .. } = w { Some(*clear_mm) } else { None }).expect("held");
    let clear = named(500.0).expect("a clear height");
    assert_eq!(named(clear), Some(clear));
    for top in [clear - 0.5, 43.0, 0.0] {
        assert_eq!(named(top), None, "travel to {top}");
    }
}

/// The travel is in the program and the heights are in the world: a WCS that stands
/// higher or lower moves the highest clearance with it.
#[test]
fn the_highest_clearance_counts_from_the_wcs_origin() {
    let named = |wcs: f64, top: f64| {
        let world = world_of(&Job { origin: 40.0, clearance: 43.0, ..JOB });
        let mut h = History::default();
        let pos = Point3::new(0.0, 0.0, wcs);
        h.execute(&world, SetWcsOrigin::new(&world, Location { pos, ..Location::default() }).expect("wcs"));
        let mut head = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
        head.axes.iter_mut().filter(|a| a.name == "Z").for_each(|a| a.travel = Some((-900.0, top)));
        h.execute(&world, LoadMachine::new(&world, "head.mch".into(), Some(head)).expect("machine"));
        held_in(&world).iter().find_map(|w| if let Warning::HeadTurnHit { clear_mm, .. } = w { Some(*clear_mm) } else { None }).expect("held")
    };
    let clear = named(0.0, 500.0).expect("a clear height");
    for wcs in [40.0, -450.0] {
        assert_eq!(named(wcs, clear - wcs), Some(clear), "WCS Z{wcs}");
        assert_eq!(named(wcs, clear - wcs - 0.5), None, "WCS Z{wcs}");
    }
}

/// Whether the program turns the head before the first X and Y, or in the rapid that
/// goes down.
fn turns_first(program: &str) -> Option<bool> {
    let motion = |l: &&str| !l.starts_with(['(', ';', '%']);
    let has = |l: &str, axis: char| l.split_whitespace().any(|w| w.starts_with(axis));
    let lines: Vec<&str> = program.lines().map(str::trim).filter(motion).collect();
    let turn = lines.iter().position(|l| has(l, 'A') && l.contains("90"))?;
    let xy = lines.iter().position(|l| has(l, 'X') && has(l, 'Y'))?;
    Some(turn < xy)
}

/// One row for each shipped post that writes a tilted plane on this machine: the law
/// reads the order that the program has. Each other post refuses a tilt of the head (#9864).
#[test]
fn each_shipped_post_is_read_in_the_order_that_it_writes() {
    let (clear, near) = (world_of(&JOB), world_of(&Job { origin: 40.0, clearance: 43.0, ..JOB }));
    let mut rows = Vec::new();
    for (name, _) in posting::BUILTINS {
        let post = PostRef::Named((*name).into());
        for world in [&clear, &near] {
            // A post for a different kind of machine does not go on the mill.
            let Ok(select) = SelectPost::new(world, post.clone()) else { continue };
            History::default().execute(world, select);
            if *name == "Doosan DNM" {
                // It turns no rotary without the codes of the brake.
                let brake = [("rotaryBrake".to_owned(), OptionValue::Bool(true))].into();
                History::default().execute(world, SetPostScriptOptions::for_post(world, &post, brake).expect("option"));
            }
        }
        let Some(first) = posting::post_setup_unwritten(&clear).ok().and_then(|p| turns_first(&p.program)) else { continue };
        rows.push((*name, first, held_in(&near).iter().any(|w| matches!(w, Warning::HeadTurnHit { .. }))));
    }
    rows.sort_unstable();
    assert_eq!(rows, [("Doosan DNM", false, true), ("Fanuc", false, true)]);
}

/// The law does not read a machine that turns the part.
#[test]
fn a_table_that_tilts_keeps_its_verdict() {
    let near = Job { origin: 40.0, clearance: 43.0, ..JOB };
    let world = world_of(&near);
    let mut table = camcraft_app::machine::of_setup(&world, None).1.expect("machine");
    table.axes.iter_mut().filter(|a| a.rotary).for_each(|a| a.turns_part = Some(true));
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "table.mch".into(), Some(table)).expect("machine"));
    let held = held_in(&world);
    assert!(!held.iter().any(|w| matches!(w, Warning::HeadTurnHit { .. })), "{held:?}");
}
