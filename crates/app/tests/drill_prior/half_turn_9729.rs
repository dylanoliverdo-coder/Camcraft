//! #9729: a 5-Axis Contour with lead 0 and lag 0 round a plain box, from a start
//! pick on one wall to an exit pick on the opposite wall. The tool lies on each
//! wall, so a rapid turns from B 90 to B -90, or from A -90 to A 90 between two Y
//! walls: exactly a half turn, which a machine can make over the tip or under it.
//! Under the tip the holder goes into the block. Verify must name the turn. A high
//! Clearance leaves it clear each way. The post is not read: the limits of the
//! machine hold it at each Clearance.
//!
//! #10007: a Multi-Axis Contour on two ridges, which turns from A 90 to A -90 beside a column
//! of stock. There the post is read.
//!
//! Provenance: the jobs of the review and the pre-check of #9766, our own synthetic
//! fixture (a 30 x 20 x 20 box in a 32 x 22 x 20 block, and the same turned by 90
//! degrees); no vendor material.
//!
//! Gate map (#9729): covers app::operation (rapid_stack), sim::verify
//! (rapid_stack_lean, midpose).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, feature};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef, TWO_WAY_TURN, plunge_named};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;

/// The two walls that the picks are on.
#[derive(Clone, Copy, Debug)]
enum Walls {
    X,
    Y,
}

/// One step of a 32-bit number at 15 mm: the noise of a wall in an STL file.
const STL_STEP: f64 = 9.5367431640625e-7;

/// [`run_tapered`] on a part whose two walls run parallel.
fn run(walls: Walls, clearance: f64, wider: f64) -> (Vec<usize>, Vec<usize>) {
    run_tapered(walls, clearance, wider, 0.0)
}

/// The rapids that turn from one of the `walls` to the other, and those of them
/// that verify names for the holder. The part is `wider` at its bottom on each side.
/// Seen from the top, each of the two walls is `taper` farther out at its one end.
fn run_tapered(walls: Walls, clearance: f64, wider: f64, taper: f64) -> (Vec<usize>, Vec<usize>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    // The long side is across the two walls.
    let turned = |along: f64, across: f64| match walls {
        Walls::X => (along, across),
        Walls::Y => (across, along),
    };
    let (dx, dy) = turned(32.0, 22.0);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    let ball = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 10.0, holder_len: 25.0, ..ball };
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    let (px, py) = turned(15.0, 10.0);
    let mut part = cube(Point3::new(-px, -py, 0.0), Point3::new(px, py, 20.0));
    for p in std::sync::Arc::make_mut(&mut part.facets).iter_mut().flat_map(|t| [&mut t.a, &mut t.b, &mut t.c]) {
        let (sx, sy) = (p.x.signum(), p.y.signum());
        if p.z == 0.0 {
            (p.x, p.y) = (p.x + wider * sx, p.y + wider * sy);
        }
        match walls {
            Walls::X if sy > 0.0 => p.x += taper * sx,
            Walls::Y if sx > 0.0 => p.y += taper * sy,
            _ => {}
        }
    }
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = |along: f64| {
        let (x, y) = turned(along, 0.0);
        vec![PathPick::xy(Point2::new(x, y))]
    };
    let params = OpParams::Contour5D {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(clearance),
        retract_z: None,
        top_z: Height::fixed(15.0),
        bottom_z: Height::fixed(5.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        shank_avoid: false,
        picks: PathPicks { start: at(18.0), exit: at(-18.0), tabs: Vec::new() },
    };
    h.execute(&world, CreateOperation::new(&world, "Walls", "Ball", SrcRef::Entity("part".into()), params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Walls").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Walls").expect("op")).expect("path");
    let moves = &tp.path.moves;
    let side = match walls {
        Walls::X => 0,
        Walls::Y => 1,
    };
    let over = |k: &usize| {
        let (Some(a), Some(b)) = (moves[k - 1].axis, moves[*k].axis) else { return false };
        moves[*k].kind == MoveKind::Rapid && a[2].abs() < 1e-7 && b[2].abs() < 1e-7 && a[side] * b[side] < -0.999
    };
    let turns: Vec<usize> = (1..moves.len()).filter(over).collect();
    let named = |k: &usize| tp.warnings.iter().any(|w| matches!(w, Warning::ShankHit { at, part: false, .. } if at == k));
    let hits: Vec<usize> = turns.iter().copied().filter(named).collect();
    // The text names the turn and the way out, on these findings alone.
    let op = model::operation_of(&world, &model::find_by_name(&world, "Walls").expect("op")).expect("operation");
    for w in &tp.warnings {
        let on_a_turn = matches!(w, Warning::ShankHit { at, part: false, .. } if turns.contains(at));
        assert_eq!(plunge_named(w, &op, &tp.path).contains(TWO_WAY_TURN), on_a_turn, "{w:?}");
    }
    (turns, hits)
}

#[test]
fn a_half_turn_from_wall_to_wall_with_the_holder_in_the_block_is_named() {
    for walls in [Walls::X, Walls::Y] {
        for clearance in [30.0, 40.0, 50.0] {
            let (turns, hits) = run(walls, clearance, 0.0);
            assert_eq!(turns.len(), 10, "{walls:?} at {clearance}: the rapids from wall to wall");
            assert_eq!(hits, turns, "{walls:?} at {clearance}: each turn is named");
        }
    }
}

/// The walls of an STL lean by the rounding of its numbers, and the program has the
/// same B 90. to B -90.
#[test]
fn a_half_turn_between_the_walls_of_an_stl_is_named() {
    for walls in [Walls::X, Walls::Y] {
        let (turns, hits) = run(walls, 40.0, STL_STEP);
        assert_eq!(turns.len(), 10, "{walls:?}: the rapids from wall to wall");
        assert_eq!(hits, turns, "{walls:?}: each turn is named");
    }
}

/// #9823: far from the origin the step of a 32-bit number is larger: 3.05e-5 mm at 300 mm,
/// 6.1e-5 mm at 600 mm. Two walls that are off by it in the plan view have an axis off the
/// YZ plane, and the program still has A-90. to A90. Off by 1e-3 mm, it has A-89.997 to
/// A89.997 between two Y walls, one way round. Between two X walls it has B90. to B-90.
#[test]
fn a_half_turn_between_walls_that_are_off_in_the_plan_view_is_named() {
    for taper in [3.0517578125e-5, 6.103515625e-5, 1e-4, 1e-3] {
        for walls in [Walls::X, Walls::Y] {
            let (turns, hits) = run_tapered(walls, 40.0, 0.0, taper);
            assert_eq!(turns.len(), 10, "{walls:?} off by {taper}: the rapids from wall to wall");
            let one_way = matches!(walls, Walls::Y) && taper > 5e-4;
            assert_eq!(hits, if one_way { Vec::new() } else { turns }, "{walls:?} off by {taper}");
            let (turns, hits) = run_tapered(walls, 100.0, 0.0, taper);
            assert_eq!((turns.len(), hits), (10, Vec::new()), "{walls:?} off by {taper}: clear each way");
        }
    }
}

#[test]
fn a_half_turn_from_wall_to_wall_in_clear_air_is_not_named() {
    for (walls, wider) in [(Walls::X, 0.0), (Walls::Y, 0.0), (Walls::X, STL_STEP), (Walls::Y, STL_STEP)] {
        let (turns, hits) = run(walls, 100.0, wider);
        assert_eq!(turns.len(), 10, "{walls:?}: the rapids from wall to wall");
        assert_eq!(hits, Vec::<usize>::new(), "{walls:?}: clear each way");
    }
}

/// The height of the ridge that each Y side of [`ridged`] has.
const RIDGE_Z: f64 = 10.0;

/// #10007: a bar along X with a ridge on each Y side. Its middle length is 20 mm, and the tool
/// on the two ridges there is level: A 90 and A -90. Both ends of the bar get narrower, so that
/// a ridge ends at a bend. At an end face the tool would lean in X.
fn ridged() -> Mesh {
    const RING: [(f64, f64); 6] = [(-12.0, 0.0), (12.0, 0.0), (15.0, RIDGE_Z), (12.0, 20.0), (-12.0, 20.0), (-15.0, RIDGE_Z)];
    let bends = [(-20.0, 10.0), (-10.0, 0.0), (10.0, 0.0), (20.0, 10.0)];
    let p = |k: usize, (x, inward): (f64, f64)| Point3::new(x, RING[k % 6].0 - inward * RING[k % 6].0.signum(), RING[k % 6].1);
    let mut f = Vec::new();
    for w in bends.windows(2) {
        for k in 0..6 {
            f.push(Triangle::new(p(k, w[0]), p(k + 1, w[0]), p(k + 1, w[1])));
            f.push(Triangle::new(p(k, w[0]), p(k + 1, w[1]), p(k, w[1])));
        }
    }
    for k in 1..5 {
        f.push(Triangle::new(p(0, bends[0]), p(k + 1, bends[0]), p(k, bends[0])));
        f.push(Triangle::new(p(0, bends[3]), p(k, bends[3]), p(k + 1, bends[3])));
    }
    Mesh::from_facets(f)
}

/// The blank: [`ridged`] itself and a column of stock beside it in X, from `gap` mm off X 0
/// and up to Z 62.
fn blank_with_column(side: f64, gap: f64) -> Mesh {
    let mut facets = ridged().facets.to_vec();
    let (near, end) = (side * gap, side * (gap + 12.0));
    let column = cube(Point3::new(near.min(end), -17.0, 0.0), Point3::new(near.max(end), 17.0, 62.0));
    facets.extend(column.facets.iter().copied());
    Mesh::from_facets(facets)
}

/// Mill the two ridges with a link at Z 65, where the tool turns by A alone at X -10: the turn,
/// the findings and the refusal of the post. Over the tip and under it the holder is clear of the
/// column. Past a side in X it comes to 37 mm from the tip, at Z 60 to 70.
fn between_the_ridges(side: f64, gap: f64) -> (usize, Vec<Warning>, String) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    h.execute(&world, ImportModel::from_mesh("blank", blank_with_column(side, gap)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    let ball = Tool { flute_len: 8.0, shank_d: 6.0, shank_len: 4.0, holder_d: 10.0, holder_len: 25.0, ..ball };
    h.execute(&world, AddTool::new(&world, "Ball", ball).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", ridged()));
    // With an operation ahead the stock is read at its height in each place. Raw stock is read
    // as its outline up to the top of the column.
    super::add_tool(&world, &mut h, "DR-0400");
    let mut hole = super::drill(20.0, 15.0, 22.0);
    let OpParams::Drill { clearance_z, .. } = &mut hole else { panic!("a drill") };
    *clearance_z = Height::fixed(65.0);
    super::create(&world, &mut h, "Hole", "DR-0400", "part", hole);
    super::generate(&world, &mut h, "Hole").expect("the hole");
    let part = model::find_by_name(&world, "part").expect("part");
    let f = model::features_of(&world, &part).expect("features");
    let ridge = |y: f64| {
        let on = |p: &[f64; 3]| (p[2] - RIDGE_Z).abs() < 1e-6 && (p[1] - y).abs() < 1e-6;
        let c = feature::chains(&f).into_iter().find(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2 && pts.iter().all(on)
        });
        GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.expect("a ridge").id) }
    };
    let params = OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(65.0),
        retract_z: None,
        top_z: Height::fixed(RIDGE_Z + 1.0),
        bottom_z: Height::fixed(RIDGE_Z - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 90.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    let src = SrcRef::Selection(vec![ridge(-15.0), ridge(15.0)]);
    h.execute(&world, CreateOperation::new(&world, "Ridges", "Ball", src, params).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Ridges").expect("generate"));
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Ridges").expect("op")).expect("path");
    let turns = |w: &[camcraft_app::cl::Move]| match (w[0].axis, w[1].axis) {
        (Some(a), Some(b)) => w[1].kind == MoveKind::Rapid && a[1] * b[1] < -0.999_999,
        _ => false,
    };
    let turn = 1 + tp.path.moves.windows(2).position(turns).expect("a rapid from A 90 to A -90");
    let refusal = camcraft_app::posting::post_setup_unwritten(&world).map(|_| ()).expect_err("the post");
    (turn, tp.warnings.clone(), format!("{refusal:?}"))
}

/// #10007: the X of the two axes is 0 here, so B is 0 and the canonical turn goes over the tip.
/// A control can turn past each side: a column of stock there is named and holds the post.
///
/// With the column out of reach the turn is not named. The post is still held, by one finding on
/// the plunge after the turn: law (c3) reads the turn there, on each job that turns from wall to
/// wall (`leaning_link_9056`, `the_turn_to_the_second_edge_holds_this_job_with_a_clear_link_too`).
#[test]
fn a_half_turn_between_two_y_walls_past_a_column_of_stock_is_named() {
    for (side, near) in [(-1.0, 34.0), (1.0, 24.0)] {
        let (turn, warnings, refusal) = between_the_ridges(side, near);
        let plunge = Warning::SweepHit { at: turn + 1, part: true };
        let hit = Warning::ShankHit { at: turn, part: false, point: None, short_mm: 0.0 };
        assert_eq!(warnings, vec![plunge, hit], "a column at {side} x {near} mm");
        assert!(refusal.contains(&format!("shank/holder at move {turn} ")) && refusal.contains(TWO_WAY_TURN), "{refusal}");
        let (_, warnings, refusal) = between_the_ridges(side, 60.0);
        assert_eq!(warnings, vec![plunge], "a column at {side} x 60 mm");
        assert!(!refusal.contains(TWO_WAY_TURN), "{refusal}");
    }
}
