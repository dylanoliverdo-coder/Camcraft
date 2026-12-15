//! #6124: a whole-model 3D Pocket rough of a round part in round stock
//! with a 1 mm margin and a 10 mm tool. Before the fix the footprint
//! reached only a radius past the stock, no cutter centre fit beside the
//! part at any level, every level beside it was skipped, and the op read
//! ok with the 1 mm skin standing. Now the footprint reaches two radii
//! past the wall: every level cuts, the skin is cleared to the floor, and
//! no feed's disc enters the part.
//! Gate map: covers app::operation (generate's Pocket3D arm, open_side),
//! motion::machining3d (ladder, tool_fit).
//! Provenance: made-up round parts in cylinder stock, our own repro.

use super::*;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::links::Links;

/// The base's radius and height, the boss's (the knob's neck) radius.
const BASE_R: f64 = 20.0;
const SHOULDER: f64 = 12.0;
const BOSS_R: f64 = 12.0;
const PART_TOP: f64 = 20.0;
const STOCK_TOP: f64 = 22.0;
const BOTTOM: f64 = 2.0;
/// The 96-gon's chord sag on the 20 mm radius, and the offsets' chords.
const CHORD: f64 = 0.05;
const SEGMENTS: usize = 96;

/// A round part on Z: radius `BASE_R` to `SHOULDER`, then `top_r` to
/// `PART_TOP` (`top_r == BASE_R`: a plain cylinder). Outward-wound.
fn round_part(top_r: f64) -> Mesh {
    let at = |r: f64, i: usize, z: f64| {
        let a = std::f64::consts::TAU * (i % SEGMENTS) as f64 / SEGMENTS as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f = Vec::new();
    for i in 0..SEGMENTS {
        let j = i + 1;
        let (b0, b1, t0, t1) = (at(BASE_R, i, 0.0), at(BASE_R, j, 0.0), at(BASE_R, i, SHOULDER), at(BASE_R, j, SHOULDER));
        f.push(Triangle::new(b0, b1, t1));
        f.push(Triangle::new(b0, t1, t0));
        f.push(Triangle::new(Point3::ZERO, b1, b0));
        let (s0, s1) = (at(top_r, i, SHOULDER), at(top_r, j, SHOULDER));
        if top_r < BASE_R {
            f.push(Triangle::new(s0, t0, t1));
            f.push(Triangle::new(s0, t1, s1));
        }
        let (d0, d1) = (at(top_r, i, PART_TOP), at(top_r, j, PART_TOP));
        f.push(Triangle::new(s0, s1, d1));
        f.push(Triangle::new(s0, d1, d0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, PART_TOP), d0, d1));
    }
    Mesh::from_facets(f)
}

/// The part in a 42 mm cylinder stock (1 mm beside the base).
fn round_world(top_r: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", round_part(top_r)));
    let stock = StockShape::Cylinder { diameter: 2.0 * BASE_R + 2.0, height: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn rough(strategy: PocketStrategy) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(BOTTOM),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// Every feed's tip, sampled at most 0.25 mm apart.
fn samples(t: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    for m in t.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let len = ((m.to.x - m.from.x).powi(2) + (m.to.y - m.from.y).powi(2) + (m.to.z - m.from.z).powi(2)).sqrt();
        let n = ((len / 0.25).ceil() as usize).clamp(1, 4000);
        for k in 0..=n {
            let s = k as f64 / n as f64;
            let q = m.arc.and_then(|a| a.point_at(m.from, m.to, s)).unwrap_or_else(|| {
                Point3::new(m.from.x + (m.to.x - m.from.x) * s, m.from.y + (m.to.y - m.from.y) * s, m.from.z + (m.to.z - m.from.z) * s)
            });
            out.push(q);
        }
    }
    out
}

/// The part's radius at `z`.
fn part_r(z: f64, top_r: f64) -> f64 {
    if z < SHOULDER - EPS { BASE_R } else { top_r }
}

/// Generate, then the reading: the feeds, and the stock standing at the
/// highest column of the 1 mm skin beside the base (the lowest tip whose
/// disc covers it, or the stock top).
fn reading(top_r: f64, strategy: PocketStrategy) -> Result<(Toolpath, f64), String> {
    let world = round_world(top_r);
    let o = op(SrcRef::Entity("part".into()), rough(strategy), AreaControls::default());
    let (path, _) = run(&world, &o)?;
    let s = samples(&path);
    for q in &s {
        if q.z < PART_TOP - EPS {
            let d = q.x.hypot(q.y) - part_r(q.z, top_r);
            assert!(d >= R - CHORD, "{strategy:?}: feed at ({:.3}, {:.3}, {:.3}) is {d:.3} off the part's wall", q.x, q.y, q.z);
        }
    }
    let mut worst = f64::NEG_INFINITY;
    for k in 0..360 {
        let a = (k as f64).to_radians();
        let (x, y) = (20.6 * a.cos(), 20.6 * a.sin());
        let z = s.iter().filter(|q| (q.x - x).hypot(q.y - y) <= R - 1e-6).map(|q| q.z).fold(STOCK_TOP, f64::min);
        worst = worst.max(z);
    }
    Ok((path, worst))
}

/// The issue's case: offset rings clear the 1 mm skin beside the base at
/// every level, down to the bottom, with no level skipped.
#[test]
fn a_thin_margin_round_part_is_roughed_at_every_level() {
    for top_r in [BASE_R, BOSS_R] {
        let (path, worst) = reading(top_r, PocketStrategy::OffsetRings).unwrap_or_else(|e| panic!("top {top_r}: the rough generates: {e}"));
        println!("#6124 rings top_r {top_r}: {} feeds, skin standing to Z {worst:.3}, notes {:?}", samples(&path).len(), path.notes);
        assert!(
            !path.notes.iter().any(|n| n.starts_with(camcraft_app::machining3d::SKIPPED_LEVELS)),
            "top {top_r}: no level is skipped: {:?}",
            path.notes
        );
        assert!(worst <= BOTTOM + 1e-3, "top {top_r}: the skin beside the base stands to Z {worst:.3}; the bottom is Z {BOTTOM}");
    }
}

/// A 30 mm block in 32 mm stock (1 mm beside it) with the setup's other
/// parts standing all round past the stock, so the footprint cannot grow
/// past the stock.
fn walled_world() -> World {
    walled(cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, PART_TOP)), 32.0)
}

/// `part` in a square stock `side` mm across, the other parts all round
/// from 16 mm off its axis.
fn walled(part: Mesh, side: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    let walls = [([16.0, -40.0], [40.0, 40.0]), ([-40.0, -40.0], [-16.0, 40.0]), ([-16.0, 16.0], [16.0, 40.0]), ([-16.0, -40.0], [16.0, -16.0])];
    for (k, (lo, hi)) in walls.iter().enumerate() {
        h.execute(&world, ImportModel::from_mesh(&format!("wall{k}"), cube(Point3::new(lo[0], lo[1], 0.0), Point3::new(hi[0], hi[1], PART_TOP))));
    }
    let stock = StockShape::Box { dx: side, dy: side, dz: STOCK_TOP };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    for name in [TOOL, BALL] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    world
}

/// Multi-Axis Rough's ball-nose tool (6 mm).
const BALL: &str = "BN-0600";

/// The refusal both whole-model kinds give on [`walled_world`] with `tool`.
fn assert_refused(params: OpParams, tool: &str, what: &str) {
    let mut o = op(SrcRef::Entity("part".into()), params, AreaControls::default());
    o.tool = tool.into();
    let err = match run(&walled_world(), &o) {
        Err(e) => e,
        Ok((path, _)) => {
            let low = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
            panic!("{what}: a run that cut only above the block must not read ok (lowest feed Z {low:.3}, notes {:?})", path.notes)
        }
    };
    println!("#6124 {what} refusal: {err}");
    assert!(err.contains(camcraft_app::machining3d::NO_LEVEL_ON_MODEL), "{what}: {err}");
    assert!(err.contains("stock beside the model stays standing"), "{what}: {err}");
}

/// The rule behind the fix: every level beside the block is too narrow,
/// only the level above it cuts, and the stock beside it stands: the op
/// refuses by name, never reads ok with a note.
#[test]
fn cutting_only_above_the_model_with_stock_beside_it_refuses_by_name() {
    assert_refused(rough(PocketStrategy::OffsetRings), TOOL, "3D Pocket");
}

/// The same law on the 3D Pocket's stamped twin, Multi-Axis Rough, with
/// its ball-nose tool: the walls stand above every level, so the ball's
/// full radius guards them and no centre fits in the 1 mm beside the block.
#[test]
fn multi_axis_rough_cutting_only_above_the_model_refuses_by_name() {
    let params = OpParams::MultiAxisRough {
        links: Links::ROUGH3D,
        tolerance: 0.1,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(STOCK_TOP),
        bottom_z: Height::fixed(BOTTOM),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 2.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 1.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    assert_refused(params, BALL, "Multi-Axis Rough");
}

/// The refusal's other half: a block whose stock is its own footprint has
/// no stock beside it, so a run that cuts only the stock above the block
/// is the real cut. It reads ok, and the ladder's note still names the
/// skipped levels beside the block.
#[test]
fn stock_flush_with_the_part_cuts_above_it_and_reads_ok_with_the_note() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, PART_TOP))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 30.0, dz: STOCK_TOP }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let o = op(SrcRef::Entity("part".into()), rough(PocketStrategy::OffsetRings), AreaControls::default());
    let (path, _) = run(&world, &o).unwrap_or_else(|e| panic!("stock flush with the part reads ok: {e}"));
    assert!(path.notes.iter().any(|n| n.starts_with(camcraft_app::machining3d::NO_LEVEL_ON_MODEL)), "{:?}", path.notes);
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed), "the stock above the block is cut");
}

/// The counted review's case: a 30 mm block on a 32 mm flange (Z 0 to 4)
/// in 34 mm stock, the other parts flush with the flange. Every level
/// beside the block is too narrow, and the flange fills the lowest one:
/// a filled level cut nothing, so the op still refuses by name.
#[test]
fn a_flanged_block_whose_lowest_level_the_flange_fills_still_refuses() {
    let mut f = cube(Point3::new(-16.0, -16.0, 0.0), Point3::new(16.0, 16.0, 4.0)).facets.to_vec();
    f.extend(cube(Point3::new(-15.0, -15.0, 4.0), Point3::new(15.0, 15.0, PART_TOP)).facets.iter().cloned());
    let mut o = op(SrcRef::Entity("part".into()), rough(PocketStrategy::OffsetRings), AreaControls::default());
    o.tool = TOOL.into();
    let err = match run(&walled(Mesh::from_facets(f), 34.0), &o) {
        Err(e) => e,
        Ok((path, _)) => panic!("a flanged block cut only above must not read ok (notes {:?})", path.notes),
    };
    assert!(err.contains(camcraft_app::machining3d::NO_LEVEL_ON_MODEL), "{err}");
}
