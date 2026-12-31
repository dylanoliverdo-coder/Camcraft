//! #8351: main's refusal stands for a ride toward the chuck. Where main
//! (the walk away from the chuck) refuses an op - its pick law refusing
//! its own pick move, or its rapid law convicting a rapid through stock
//! that main's program ahead left standing - the default insert's op is
//! refused too, though its own path goes elsewhere. The documents come
//! from the pre-review's random probe: each one posted on the previous
//! head and is refused on main.
//!
//! Gate map (M4.4): covers app::operation (generate's shadow of a turned
//! op: `generate::shadow`).
//! Lane shape: seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock, SetUnits};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{Height, MAIN_KEPT, OpParams, SrcRef};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TN: &str = "TN-1600-0R8";
/// The issue's part: Ø40 over Z -40 .. -20, Ø30 over Z -20 .. 0.
const PART: [(f64, f64); 6] = [(0.0, -40.0), (20.0, -40.0), (20.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)];

fn revolve(meridian: &[(f64, f64)], segs: usize) -> Mesh {
    let tau = std::f64::consts::TAU;
    let v = |j: usize, r: f64, z: f64| {
        let th = tau * j as f64 / segs as f64;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..segs {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(facets)
}

/// The bar and the tool of one document.
struct Doc {
    bar_r: f64,
    bar: (f64, f64),
    orientation: Option<u8>,
    nose: f64,
    inch: bool,
}

/// A lathe document on `meridian`, posted by Fanuc Lathe.
fn world(meridian: &[(f64, f64)], d: &Doc) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, d.bar.0), ..Location::default() };
    let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 2.0 * d.bar_r, height: d.bar.1 - d.bar.0 };
    h.execute(&world, SetStock::new(&world, bar, at).expect("bar"));
    let lathe = Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    };
    h.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    h.execute(&world, SelectPost::new(&world, camcraft_app::schema::PostRef::Named("Fanuc Lathe".into())).expect("post"));
    if d.inch {
        h.execute(&world, SetUnits::new(&world, camcraft_app::units::Unit::Inches).expect("inch"));
    }
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TN).map(|(_, t)| t).expect("catalog insert");
    tool.orientation = d.orientation;
    tool.nose_radius = d.nose;
    h.execute(&world, AddTool::new(&world, TN, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", revolve(meridian, 48)));
    (world, h)
}

/// Create and generate `op`: its cached warnings, or the refusal.
fn generate(world: &World, h: &mut History, op: &str, params: OpParams) -> Result<Vec<Warning>, String> {
    generate_by(world, h, op, TN, params)
}

/// [`generate`] with the tool named `tool`.
fn generate_by(world: &World, h: &mut History, op: &str, tool: &str, params: OpParams) -> Result<Vec<Warning>, String> {
    h.execute(world, CreateOperation::new(world, op, tool, SrcRef::Entity("part".into()), params).expect("create"));
    let cmd = GenerateOperation::new(world, op).map_err(|e| e.to_string())?;
    h.execute(world, cmd);
    let e = model::find_by_name(world, op).expect("op");
    Ok(model::toolpath_of(world, &e).expect("cache").warnings.clone())
}

fn at(z: f64, r: f64) -> PathPick {
    PathPick { xy: Point2::new(r, 0.0), z: Some(z) }
}

fn h(v: f64) -> Height {
    Height::fixed(v)
}

#[test]
fn an_exit_pick_main_refuses_over_the_raw_bar_is_refused_in_main_s_words() {
    // Pre-review r3, class A: one Profile Finish over the issue's part in a raw Ø44 bar ending at Z 0, with
    // an exit pick at (Z -41, r 24). Main's move from the window's top to the pick crosses the part, and
    // its pick law refuses the op. The ride toward the chuck leaves at the bottom, so its own pick move is
    // clear, and the previous head posted a finish over raw bar. Both ways refuse now, in main's words.
    for orientation in [None, Some(1)] {
        let (world, mut h_) = world(&PART, &Doc { bar_r: 22.0, bar: (-42.0, 0.0), orientation, nose: 0.8, inch: false });
        let picks = PathPicks { exit: vec![at(-41.0, 24.0)], ..Default::default() };
        let finish = OpParams::ProfileFinish { tolerance: 0.05, clearance_z: h(25.0), top_z: h(0.0), bottom_z: h(-40.0), feed: 200.0, plunge_feed: 80.0, picks };
        let e = generate(&world, &mut h_, "F1", finish).expect_err("main refuses this exit pick");
        assert!(
            e.contains("Profile Finish: the move from the last pass to the exit point (Z -41.000, radius 24.000) crosses the part"),
            "orientation {orientation:?}: {e}"
        );
    }
}

#[test]
fn a_start_pick_main_refuses_is_refused_in_main_s_words() {
    // Pre-review probe document 1110: a Ø30.2 bar part in a Ø48.9 bar to Z 0, one Profile Rough over its
    // top 3.9 mm with a start pick at (Z 2.035, r 9.796) and a 1.2 nose. Main's move from the pick down to
    // its first pass crosses the part; the previous head entered from the pick to its front entry and
    // posted.
    let part = [(0.0, -55.824), (15.101, -55.824), (15.101, 0.0), (0.0, 0.0)];
    let (world, mut h_) = world(&part, &Doc { bar_r: 24.432, bar: (-57.824, 0.0), orientation: None, nose: 1.2, inch: false });
    let picks = PathPicks { start: vec![at(2.035, 9.796)], ..Default::default() };
    let rough = OpParams::ProfileRough {
        tolerance: 0.1,
        clearance_z: h(7.364),
        top_z: h(0.0),
        bottom_z: h(-3.8781734041095284),
        stepdown: 0.846,
        stock_to_leave: 0.0,
        feed: 200.0,
        plunge_feed: 60.0,
        picks,
    };
    let e = generate(&world, &mut h_, "OP0", rough).expect_err("main refuses this start pick");
    assert!(e.contains("Profile Rough: the move from the start point (Z 2.035, radius 9.796) to the first pass crosses the part"), "{e}");
}

/// The post's verdict on `world`: refused, naming `op`'s rapid in stock (its own, or main's kept).
fn post_refuses_rapid_of(world: &World, op: &str) -> String {
    match posting::post_setup_unwritten(world) {
        Ok(_) => panic!("{op}: a rapid main convicts posted"),
        Err(e) => {
            let kept = format!("{op}: {MAIN_KEPT} rapid move");
            assert!(e.contains("post blocked") && (e.contains(&format!("{op}: rapid move")) || e.contains(&kept)), "{op}: {e}");
            e
        }
    }
}

#[test]
fn a_finish_after_a_rough_that_cut_toward_the_chuck_keeps_main_s_conviction() {
    // Pre-review r3, class B (probe document 20250): a stepped part whose flange (r 16.056) stands wider than
    // the r 15.025 bar running 1.822 past its end; orientation 7 (both Z sides: toward the chuck). OP0 roughs
    // the whole part, OP1 finishes the top 5.9 mm from Z 0.571. Main's rough leaves the bar's overhang
    // standing where its finish rapids, and main convicts OP1. The rough toward the chuck turns that
    // overhang down, and the previous head posted OP1. OP1 is now judged as main judges it: against the
    // program ahead walked away from the chuck.
    let part = [(0.0, -28.824), (16.056, -28.824), (16.056, -26.482), (12.741, -26.482), (12.741, -21.915), (9.162, -21.915), (9.162, 0.0), (0.0, 0.0)];
    let (world, mut h_) = world(&part, &Doc { bar_r: 15.025, bar: (-30.824, 1.822), orientation: Some(7), nose: 0.8, inch: false });
    let rough = OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: h(11.632),
        top_z: h(0.0),
        bottom_z: h(-26.482),
        stepdown: 0.483,
        stock_to_leave: 0.0,
        feed: 200.0,
        plunge_feed: 60.0,
        picks: PathPicks::default(),
    };
    assert_eq!(generate(&world, &mut h_, "OP0", rough), Ok(Vec::new()), "the rough posts as on main");
    let finish = OpParams::ProfileFinish { tolerance: 0.02, clearance_z: h(25.076), top_z: h(0.571), bottom_z: h(-5.941228773245431), feed: 200.0, plunge_feed: 60.0, picks: PathPicks::default() };
    let warns = generate(&world, &mut h_, "OP1", finish).expect("the finish generates");
    assert!(warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{warns:?}");
    post_refuses_rapid_of(&world, "OP1");
}

#[test]
fn a_finish_after_a_multi_pass_that_cut_toward_the_chuck_keeps_main_s_conviction() {
    // Pre-review r3, class B (probe document 20044, an inch document): a part whose Ø22.5 base stands as wide
    // as the bar, which runs 1.423 past the part's end; orientation 6 (toward the chuck), nose 1.2. OP0
    // finishes the whole part, OP1 is a 3-pass Multi-Pass over the top 8 mm, OP2 a finish over the top
    // 1.95 mm. Main convicts OP2's rapids through the overhang its walks leave; the walks toward the chuck
    // turn it down, and the previous head posted OP2.
    let part = [(0.0, -24.716), (11.274, -24.716), (11.274, -17.491), (8.404, -17.069), (8.404, 0.0), (0.0, 0.0)];
    let (world, mut h_) = world(&part, &Doc { bar_r: 11.274, bar: (-26.716, 1.423), orientation: Some(6), nose: 1.2, inch: true });
    let finish = |clear: f64, tol: f64, bottom: f64| OpParams::ProfileFinish {
        tolerance: tol,
        clearance_z: h(clear),
        top_z: h(0.0),
        bottom_z: h(bottom),
        feed: 200.0,
        plunge_feed: 60.0,
        picks: PathPicks::default(),
    };
    assert_eq!(generate(&world, &mut h_, "OP0", finish(11.029, 0.1, -24.716)), Ok(Vec::new()), "OP0 posts as on main");
    let multi = OpParams::MultiPassTurning {
        tolerance: 0.05,
        clearance_z: h(24.894),
        top_z: h(0.0),
        bottom_z: h(-7.953770851524005),
        stepdown: 1.282,
        stock_to_leave: 0.0,
        passes: 3,
        feed: 200.0,
        plunge_feed: 60.0,
        picks: PathPicks::default(),
    };
    generate(&world, &mut h_, "OP1", multi).expect("the Multi-Pass generates");
    let warns = generate(&world, &mut h_, "OP2", finish(3.722, 0.05, -1.951)).expect("OP2 generates");
    assert!(warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{warns:?}");
    post_refuses_rapid_of(&world, "OP2");
}

#[test]
fn a_rough_over_a_faced_overhang_posts_and_an_unfaced_one_is_refused() {
    // Pre-review r3, SF2: a flange part as wide as the Ø44 bar, which runs 2 mm past the part's end. OP0 roughs
    // the part's top 20 mm and leaves the bar's overhang (Z 0 .. 2) standing; OP1 roughs the neck's top 10 mm,
    // and main's rapids along the part's radius cross that overhang: refused. A Face op ahead takes the
    // overhang off, and OP1 is clean. Both hold with the default insert as with orientation 1 (main's walk).
    const FLANGE: [(f64, f64); 6] = [(0.0, -40.0), (22.0, -40.0), (22.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)];
    let rough = |bottom: f64| OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: h(25.0),
        top_z: h(0.0),
        bottom_z: h(bottom),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: 300.0,
        plunge_feed: 80.0,
        picks: PathPicks::default(),
    };
    for orientation in [None, Some(1)] {
        for faced in [false, true] {
            let (world, mut h_) = world(&FLANGE, &Doc { bar_r: 22.0, bar: (-42.0, 2.0), orientation, nose: 0.8, inch: false });
            if faced {
                let face = OpParams::Facing { tolerance: 0.05, clearance_z: h(25.0), top_z: h(2.0), bottom_z: h(0.0), stepdown: 0.5, feed: 150.0, plunge_feed: 80.0, picks: PathPicks::default() };
                assert_eq!(generate(&world, &mut h_, "FACE", face), Ok(Vec::new()));
            }
            assert_eq!(generate(&world, &mut h_, "OP0", rough(-20.0)), Ok(Vec::new()), "orientation {orientation:?}, faced {faced}");
            let warns = generate(&world, &mut h_, "OP1", rough(-10.0)).expect("OP1 generates");
            if faced {
                assert_eq!(warns, Vec::new(), "orientation {orientation:?}: the faced overhang convicts OP1");
                if orientation.is_none() {
                    // Orientation 1 cannot present the facing contacts, so only the default insert posts the face.
                    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{e}"));
                }
            } else {
                assert!(warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "orientation {orientation:?}: {warns:?}");
                post_refuses_rapid_of(&world, "OP1");
            }
        }
    }
}

/// A document of the pre-review r4 probe: the bar from 2 mm under the part's foot (Z -`len`) to `over` past
/// its end, the meridian revolved in 40 facets, and the inserts `(name, orientation, nose)`.
fn probe_world(meridian: &[(f64, f64)], len: f64, bar_r: f64, over: f64, inserts: &[(&str, Option<u8>, f64)]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, -len - 2.0), ..Location::default() };
    let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 2.0 * bar_r, height: len + 2.0 + over };
    h.execute(&world, SetStock::new(&world, bar, at).expect("bar"));
    let coolants = vec![Coolant { name: "Flood".into(), m_code: "M8".into() }];
    let lathe = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), spindle_max: Some(4000.0), coolants, ..Default::default() };
    h.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    h.execute(&world, SelectPost::new(&world, camcraft_app::schema::PostRef::Named("Fanuc Lathe".into())).expect("post"));
    for &(name, orientation, nose) in inserts {
        let mut tool = catalog().into_iter().find(|(n, _)| *n == TN).map(|(_, t)| t).expect("catalog insert");
        tool.orientation = orientation;
        tool.nose_radius = nose;
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, ImportModel::from_mesh("part", revolve(meridian, 40)));
    (world, h)
}

#[test]
fn a_kept_rapid_names_main_s_rapid_not_the_head_s_clear_one() {
    // Pre-review r4, SF1 (probe seed 7000006): one Profile Finish with the default insert over a stepped
    // part in a Ø38.3 bar ending at Z 0. Main convicts its closing rapid, move 26, along Z 0 out through the
    // bar's end ring (#159). The head's rapid nearest it, move 1, runs 0.9 mm in front of the bar's end, in
    // air. The post stays refused, and its text names main's rapid as main's verdict kept.
    let part = [(0.0, -51.866), (18.848, -51.866), (18.848, -27.546), (15.428, -27.546), (15.428, 0.0), (0.0, 0.0)];
    let (world, mut h_) = probe_world(&part, 51.866, 19.152, 0.0, &[("TB", None, 0.8)]);
    let finish = OpParams::ProfileFinish { tolerance: 0.1, clearance_z: h(3.703), top_z: h(0.0), bottom_z: h(-45.464), feed: 200.0, plunge_feed: 60.0, picks: PathPicks::default() };
    assert_eq!(generate_by(&world, &mut h_, "OP0", "TB", finish), Ok(vec![Warning::RapidInStock { at: 1 }]));
    let e = post_refuses_rapid_of(&world, "OP0");
    for text in ["OP0: Held for safety: rapid move 1 holds the post", "exit rapid, move 26 (Z 0.000 r 16.228 -> Z 0.000 r 20.952, mm) travels through stock"] {
        assert!(e.contains(text), "{text}: {e}");
    }
    assert!(!e.contains("OP0: rapid move 1 travels through stock"), "{e}");
}

#[test]
fn a_finish_cut_away_from_the_chuck_behind_a_multi_pass_toward_it_keeps_main_s_conviction() {
    // Pre-review r4, SF2 mutation F (probe seed 7600026, pick-free): a part stepping and coning down to a
    // Ø6.75 top in a Ø33.0 bar running 1.522 past its end. OP0 is a one-pass Multi-Pass with TA
    // (orientation 2, toward the chuck); OP1 and OP2 are Profile Finishes with TB (orientation 1, away from
    // the chuck). OP2's own ride is main's, so only the Multi-Pass ahead gives it a shadow. Main convicts
    // OP2's rapids 0 and 18 through the overhang main's Multi-Pass leaves; both are named (r4 NIT 1: move 18
    // lies on move 0's line, and the same path keeps main's index).
    let part = [(0.0, -41.755), (16.787, -41.755), (16.787, -31.535), (14.172, -31.535), (14.172, -14.235), (8.859, -14.235), (4.3, -11.248), (4.3, -0.924), (3.376, 0.0), (0.0, 0.0)];
    let (world, mut h_) = probe_world(&part, 41.755, 16.508, 1.522, &[("TA", Some(2), 1.2), ("TB", Some(1), 0.4)]);
    let multi = OpParams::MultiPassTurning {
        tolerance: 0.1,
        clearance_z: h(19.021),
        top_z: h(0.0),
        bottom_z: h(-23.803),
        stepdown: 1.195,
        stock_to_leave: 0.2,
        passes: 1,
        feed: 200.0,
        plunge_feed: 60.0,
        picks: PathPicks::default(),
    };
    assert_eq!(generate_by(&world, &mut h_, "OP0", "TA", multi), Ok(Vec::new()));
    let finish = |tol: f64, clear: f64, bottom: f64| OpParams::ProfileFinish { tolerance: tol, clearance_z: h(clear), top_z: h(0.0), bottom_z: h(bottom), feed: 200.0, plunge_feed: 60.0, picks: PathPicks::default() };
    assert_eq!(generate_by(&world, &mut h_, "OP1", "TB", finish(0.05, 6.971, -35.225)), Ok(Vec::new()));
    let warns = generate_by(&world, &mut h_, "OP2", "TB", finish(0.1, 11.835, -11.599)).expect("OP2 generates");
    assert_eq!(warns, vec![Warning::RapidInStock { at: 0 }, Warning::RapidInStock { at: 18 }]);
    let e = post_refuses_rapid_of(&world, "OP2");
    assert!(e.contains("OP2: Held for safety: rapid move 0 holds") && e.contains("OP2: Held for safety: rapid move 18 holds"), "{e}");
}

#[test]
fn a_default_bar_bore_main_holds_is_held() {
    // Pre-review r4, SF2 mutation A (probe seed 7400144): a sleeve (bore r 5.161) whose flange stands past
    // the r 18.52 bar, which ends 8.6 mm under the part's end. A drill, a Taper with the default insert, then
    // a Boring op with the default bar (orientation 3, toward the chuck) over Z -1.8 .. -9.5. Main's bore is
    // held (its opening rapid in stock, and shank hits); the head's own laws judge its bore clean, so only
    // the bore's own shadow keeps the post held.
    let part = [(15.083, -18.798), (15.083, -14.346), (18.978, -14.346), (13.645, -10.329), (13.645, 0.0), (5.161, 0.0), (5.161, -18.798), (15.083, -18.798)];
    let (world, mut h_) = probe_world(&part, 18.798, 18.52, -8.601, &[("TB", None, 0.4)]);
    let tool = |name: &str, d: f64, flute: f64| {
        let mut t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        (t.diameter, t.shank_d, t.flute_len) = (d, d, flute);
        t
    };
    h_.execute(&world, AddTool::new(&world, "BR", tool("BR-1000", 9.701, 38.798)).expect("bar"));
    h_.execute(&world, AddTool::new(&world, "DR", tool("DR-0400", 9.278, 43.798)).expect("drill"));
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 4.867, entry_z: 0.0, floor_z: -19.798, through: false, stepped: false };
    let drill = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: h(10.0),
        retract_z: None,
        top_z: h(0.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: PathPicks::default(),
        deep_peck: None,
    };
    assert!(generate_by(&world, &mut h_, "OP0", "DR", drill).is_ok_and(|w| !w.iter().any(Warning::blocks_post)));
    let taper = OpParams::TaperTurning { tolerance: 0.02, clearance_z: h(10.916), top_z: h(-10.329), bottom_z: h(-14.346), bottom_dia: 37.956, top_dia: 27.29, feed: 200.0, plunge_feed: 50.0, picks: PathPicks::default() };
    assert_eq!(generate_by(&world, &mut h_, "OP2", "TB", taper), Ok(Vec::new()));
    let bore = OpParams::BoringTurning { tolerance: 0.02, clearance_z: h(17.842), top_z: h(-1.818), bottom_z: h(-9.531), feed: 100.0, plunge_feed: 50.0, picks: PathPicks::default() };
    assert_eq!(generate_by(&world, &mut h_, "OP3", "BR", bore), Ok(vec![Warning::RapidInStock { at: 0 }]));
}
