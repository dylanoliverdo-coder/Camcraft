//! #8351: a turning ride cuts the way the insert leads. With the input
//! of the issue (Ø40 / Ø30 part in a Ø44 bar, Fanuc Lathe, the catalog
//! insert), Profile Rough with the default orientation 2 feeds only
//! toward the chuck and starts in front of the free end; orientation 1
//! feeds only away from the chuck; a path toward the free end posted
//! with orientation 2 is refused by name. The same holds for Boring
//! with orientations 3 and 4. An orientation edit that flips the way
//! marks the ride stale; one that keeps it does not. A ride toward the
//! chuck is refused where the walk away from it rapids through stock at
//! the exit or the first approach it no longer makes, and a pick that
//! replaces that rapid lifts the refusal on both ways.
//!
//! Gate map (M4.4): covers app::posting (the nose module: cut_way,
//! checked_lead), app::operation (generate, stamp_tool) and
//! motion::turning (cut_way, prof, bore).
//! Lane shape: seconds.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::world::new_world;

const TAU: f64 = std::f64::consts::TAU;
const TN: &str = "TN-1600-0R8";
const BR: &str = "BR-1000";
const EPS: f64 = 1e-6;
/// The issue's part: Ø40 over Z -40 .. -20, Ø30 over Z -20 .. 0.
const PART: [(f64, f64); 6] = [(0.0, -40.0), (20.0, -40.0), (20.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)];
/// A sleeve with a Ø20 bore through it, Z -30 .. 0.
const SLEEVE: [(f64, f64); 5] = [(10.0, -30.0), (20.0, -30.0), (20.0, 0.0), (10.0, 0.0), (10.0, -30.0)];

fn tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry")
}

fn revolve(meridian: &[(f64, f64)], segs: usize) -> Mesh {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / segs as f64;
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

/// A lathe document: a Ø44 bar from Z -42 to Z +2, the tool, the model.
fn lathe_world(tool_name: &str, meridian: &[(f64, f64)]) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, -42.0), ..Location::default() };
    let cmd = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 44.0, height: 44.0 }, at);
    history.execute(&world, cmd.expect("bar stock"));
    let lathe = Machine {
        model: "TestBench lathe".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    history.execute(&world, AddTool::new(&world, tool_name, tool(tool_name)).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", revolve(meridian, 48)));
    (world, history)
}

fn rough() -> OpParams {
    OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-40.0),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: 300.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    }
}

fn boring() -> OpParams {
    OpParams::BoringTurning {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-30.0),
        feed: 100.0,
        plunge_feed: 50.0,
        picks: Default::default(),
    }
}

fn status(world: &World, op: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, op).expect("op"))
}

fn generate(world: &World, history: &mut History, op: &str) {
    history.execute(world, GenerateOperation::new(world, op).expect("generate"));
    assert_eq!(status(world, op), OpStatus::Ok, "{op} generates");
}

fn create(world: &World, history: &mut History, op: &str, tool_name: &str, params: OpParams) {
    let cmd = CreateOperation::new(world, op, tool_name, SrcRef::Entity("part".into()), params).expect("create");
    history.execute(world, cmd);
    generate(world, history, op);
}

fn set_orientation(world: &World, history: &mut History, tool_name: &str, q: u8) {
    let e = model::find_by_name(world, tool_name).expect("tool");
    let mut t = model::tool_of(world, &e).expect("a tool");
    t.orientation = Some(q);
    history.execute(world, ChangeTool::new(world, tool_name, t).expect("a sane orientation"));
}

fn cached(world: &World, op: &str) -> Toolpath {
    let e = model::find_by_name(world, op).expect("op");
    model::toolpath_of(world, &e).expect("cache").path.clone()
}

/// The feed travel of `path` toward the free end (+Z) and toward the chuck.
fn travel(path: &Toolpath) -> (f64, f64) {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).fold((0.0, 0.0), |(up, down), m| {
        let dz = m.to.z - m.from.z;
        (up + dz.max(0.0), down + (-dz).max(0.0))
    })
}

#[test]
fn the_default_insert_roughs_toward_the_chuck_from_in_front_of_the_free_end() {
    let (world, mut history) = lathe_world(TN, &PART);
    create(&world, &mut history, "R1", TN, rough());
    let path = cached(&world, "R1");
    let (up, down) = travel(&path);
    assert!(up <= EPS, "orientation 2 feeds {up:.3} mm toward the free end");
    assert!(down > 100.0, "the passes ride toward the chuck: {down:.3} mm");
    let first = path.moves.first().expect("moves");
    assert_eq!(first.kind, MoveKind::Rapid);
    assert!(first.to.z > 2.0, "the first rapid ends at Z {:.3}, not in front of the bar's free end", first.to.z);
    posting::stream_records(&world).expect("orientation 2 posts a ride toward the chuck");
}

#[test]
fn orientation_1_roughs_away_from_the_chuck_and_the_flip_marks_the_ride_stale() {
    let (world, mut history) = lathe_world(TN, &PART);
    create(&world, &mut history, "R1", TN, rough());
    // 6 presents both Z sides: the way stays, the path stays.
    set_orientation(&world, &mut history, TN, 6);
    assert_eq!(status(&world, "R1"), OpStatus::Ok, "an edit that keeps the way never stales the ride");
    set_orientation(&world, &mut history, TN, 1);
    assert_ne!(status(&world, "R1"), OpStatus::Ok, "an edit that flips the way stales the ride");
    generate(&world, &mut history, "R1");
    let (up, down) = travel(&cached(&world, "R1"));
    assert!(down <= EPS, "orientation 1 feeds {down:.3} mm toward the chuck");
    assert!(up > 100.0, "the passes ride away from the chuck: {up:.3} mm");
    posting::stream_records(&world).expect("orientation 1 posts a ride away from the chuck");
}

#[test]
fn a_ride_toward_the_free_end_with_orientation_2_is_refused_by_name() {
    let (world, mut history) = lathe_world(TN, &PART);
    set_orientation(&world, &mut history, TN, 1);
    create(&world, &mut history, "R1", TN, rough());
    let away = cached(&world, "R1");
    let mut q2 = tool(TN);
    q2.orientation = Some(2);
    let e = posting::nose::posted_path(&rough(), TN, &q2, &away, [0.0; 3]).expect_err("a +Z ride with a -Z insert");
    assert!(e.contains("away from the chuck") && e.contains("+Z") && e.contains("is orientation 2"), "{e}");
    assert!(e.contains("orientation [1, 4, 5, 6, 8]"), "the refusal lists the orientations that fit: {e}");
    // The ride toward the chuck posts with 2 and is refused with 1.
    let (world, mut history) = lathe_world(TN, &PART);
    create(&world, &mut history, "R1", TN, rough());
    let toward = cached(&world, "R1");
    posting::nose::posted_path(&rough(), TN, &q2, &toward, [0.0; 3]).expect("2 leads with -Z");
    let mut q1 = tool(TN);
    q1.orientation = Some(1);
    let e = posting::nose::posted_path(&rough(), TN, &q1, &toward, [0.0; 3]).expect_err("a -Z ride with a +Z insert");
    assert!(e.contains("toward the chuck") && e.contains("-Z") && e.contains("is orientation 1"), "{e}");
    // A feed that lifts off the material toward +Z leads with no Z side,
    // nor does one along +Z in the air the rapids ride in (a pick's air
    // feed); one along its radius toward +Z on the material does.
    let end = toward.moves.last().copied().expect("moves");
    let air = toward.moves.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.x.hypot(m.to.y)).fold(0.0, f64::max);
    let with = |from: Point3, dr: f64| {
        let mut t = toward.clone();
        t.moves.push(camcraft_app::cl::Move {
            kind: MoveKind::Feed,
            from,
            to: {
                let k = 1.0 + dr / from.x.hypot(from.y); // dr outward along the radius
                Point3::new(from.x * k, from.y * k, from.z + 3.0)
            },
            feed: Some(300.0),
            ..end
        });
        t
    };
    let on = toward.moves.iter().rev().find(|m| m.kind == MoveKind::Feed && m.to.x.hypot(m.to.y) < air - 0.01).expect("a cut").to;
    let k = air / on.x.hypot(on.y);
    let aloft = Point3::new(on.x * k, on.y * k, on.z);
    posting::nose::posted_path(&rough(), TN, &q2, &with(on, 1.0), [0.0; 3]).expect("a lift-off leads with no Z side");
    posting::nose::posted_path(&rough(), TN, &q2, &with(aloft, 0.0), [0.0; 3]).expect("an air feed leads with no Z side");
    posting::nose::posted_path(&rough(), TN, &q2, &with(on, 0.0), [0.0; 3]).expect_err("a cut along its radius toward +Z leads with +Z");
    // With the Ø44 bar's radius stated, air starts at r 22 plus the nose (0.8): a +Z feed whose nose
    // still reaches the bar leads with +Z, one wholly past it leads with no Z side.
    let at = |r: f64| Point3::new(on.x * r / on.x.hypot(on.y), on.y * r / on.x.hypot(on.y), on.z);
    let posted = |t: &Toolpath| posting::nose::posted_path_in(&rough(), TN, &q2, t, [0.0; 3], Some(22.0)).map(|_| ());
    posted(&with(on, 0.0)).expect_err("a cut toward +Z with the stock stated");
    posted(&with(at(22.5), 0.0)).expect_err("a +Z feed whose nose reaches the bar leads with +Z");
    posted(&with(at(22.85), 0.0)).expect("a +Z feed past the bar by the nose is air");
}

#[test]
fn an_exit_pick_above_the_bar_but_under_the_rapids_posts_both_ways() {
    // #8351 pre-review SF1: the feed to an exit pick runs in air over the Ø44 bar (r 22) but under the
    // rapids' radius. It leads with no Z side - the stock's radius plus the nose, not the rapids', says
    // where the air starts - so it posts as on main: the default insert's exit at (Z 5, r 25) and
    // orientation 1's at (Z -41, r 24).
    for (q, (z, r)) in [(None, (5.0, 25.0)), (Some(1), (-41.0, 24.0))] {
        let (world, mut history) = lathe_world(TN, &PART);
        if let Some(q) = q {
            set_orientation(&world, &mut history, TN, q);
        }
        let mut params = rough();
        if let OpParams::ProfileRough { picks, .. } = &mut params {
            picks.exit.push(PathPick { xy: Point2::new(r, 0.0), z: Some(z) });
        }
        create(&world, &mut history, "R1", TN, params);
        let path = cached(&world, "R1");
        let rapids = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.x.hypot(m.to.y)).fold(0.0, f64::max);
        assert!(rapids > r + 1.0, "orientation {q:?}: the probe stands under the rapids' radius {rapids:.3}");
        let pick = path.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a feed");
        assert!((pick.to.z - z).abs() < EPS && (pick.to.x.hypot(pick.to.y) - r).abs() < EPS, "orientation {q:?}: the last feed ends at the pick: {pick:?}");
        posting::stream_records(&world).unwrap_or_else(|e| panic!("orientation {q:?}: an exit pick in air is refused: {e}"));
    }
}

#[test]
fn a_boring_bar_bores_the_way_its_orientation_leads() {
    let (world, mut history) = lathe_world(BR, &SLEEVE);
    create(&world, &mut history, "B1", BR, boring());
    let toward = cached(&world, "B1");
    let (up, down) = travel(&toward);
    assert!(up <= EPS && down > 25.0, "orientation 3 bores toward the chuck: up {up:.3}, down {down:.3}");
    posting::stream_records(&world).expect("orientation 3 posts a bore toward the chuck");
    set_orientation(&world, &mut history, BR, 4);
    assert_ne!(status(&world, "B1"), OpStatus::Ok, "an edit that flips the way stales the bore");
    generate(&world, &mut history, "B1");
    let away = cached(&world, "B1");
    let (up, down) = travel(&away);
    assert!(down <= EPS && up > 25.0, "orientation 4 bores away from the chuck: up {up:.3}, down {down:.3}");
    posting::stream_records(&world).expect("orientation 4 posts a bore away from the chuck");
    let mut q3 = tool(BR);
    q3.orientation = Some(3);
    let e = posting::nose::posted_path(&boring(), BR, &q3, &away, [0.0; 3]).expect_err("a +Z bore with a -Z bar");
    assert!(e.contains("away from the chuck") && e.contains("is orientation 3"), "{e}");
}

/// A part with a flange as wide as the Ø44 bar: the rapids' radius is the part's (the outer rung's
/// reach), inside the bar.
const FLANGE: [(f64, f64); 6] = [(0.0, -40.0), (22.0, -40.0), (22.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)];

/// Profile Rough over the neck (Z -10 .. 0), from the opening rapid at Z 25.
fn neck_rough(start: Option<(f64, f64)>, exit: Option<(f64, f64)>) -> OpParams {
    let mut params = rough();
    if let OpParams::ProfileRough { bottom_z, picks, .. } = &mut params {
        *bottom_z = Height::fixed(-10.0);
        picks.start.extend(start.map(|(z, r)| PathPick { xy: Point2::new(r, 0.0), z: Some(z) }));
        picks.exit.extend(exit.map(|(z, r)| PathPick { xy: Point2::new(r, 0.0), z: Some(z) }));
    }
    params
}

/// [`lathe_world`] on `meridian`, the bar ending at Z `top`, posted by Fanuc Lathe.
fn bar_to(meridian: &[(f64, f64)], top: f64) -> (World, History) {
    let (world, mut history) = lathe_world(TN, meridian);
    let at = Location { pos: Point3::new(0.0, 0.0, -42.0), ..Location::default() };
    let cmd = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 44.0, height: 42.0 + top }, at);
    history.execute(&world, cmd.expect("bar stock"));
    let post = camcraft_app::commands::SelectPost::new(&world, camcraft_app::schema::PostRef::Named("Fanuc Lathe".into()));
    history.execute(&world, post.expect("lathe post"));
    (world, history)
}

/// One Profile Finish ride from Z -40 up to `top`.
fn finish(top: f64, picks: camcraft_app::path_picks::PathPicks) -> OpParams {
    OpParams::ProfileFinish {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(-40.0),
        feed: 200.0,
        plunge_feed: 80.0,
        picks,
    }
}

/// The cached warnings of `op` made with `params`, and the post's verdict.
fn verdict(world: &World, history: &mut History, op: &str, params: OpParams) -> (Vec<camcraft_app::verify::Warning>, Result<(), String>) {
    let cmd = CreateOperation::new(world, op, TN, SrcRef::Entity("part".into()), params).expect("create");
    history.execute(world, cmd);
    history.execute(world, GenerateOperation::new(world, op).expect("generate"));
    let e = model::find_by_name(world, op).expect("op");
    let warns = model::toolpath_of(world, &e).expect("cache").warnings.clone();
    let out = std::env::temp_dir().join(format!("camcraft-8351-{op}-{}-{:?}.nc", std::process::id(), std::thread::current().id()));
    let posted = posting::post_setup(world, &out).map(|_| ());
    let _ = std::fs::remove_file(&out);
    (warns, posted)
}

#[test]
fn the_first_approach_through_a_bar_the_parts_size_is_refused_both_ways() {
    // #8351: away from the chuck the opening rapid runs down the rapids' radius (r 21.6, inside the r 22
    // bar) from Z 25 to the window's bottom at Z -10, through the raw bar: rapid move 0 in stock, and the
    // post refuses (the old walk; main's verdict). Toward the chuck the program stops that rapid in front of the bar, and the rapid law
    // judges the other way's approach in its place, so the default insert refuses in the same words.
    for q in [None, Some(1)] {
        let (world, mut history) = bar_to(&FLANGE, 0.0);
        if let Some(q) = q {
            set_orientation(&world, &mut history, TN, q);
        }
        let (warns, posted) = verdict(&world, &mut history, "R1", neck_rough(None, None));
        assert!(warns.contains(&camcraft_app::verify::Warning::RapidInStock { at: 0 }), "orientation {q:?}: {warns:?}");
        let e = posted.expect_err("a rapid through the bar posted");
        assert!(e.contains("post blocked") && e.contains(if q.is_some() { "R1: rapid move 0" } else { "R1: Held for safety: rapid move 0 holds the post, because the same ride cut away from the chuck rapids through stock: its opening rapid, move 0 (Z 25.000 r 21.600 -> Z -10.000 r 21.600, mm) travels through stock. Move 0 is this path's rapid nearest it; none of this path's own rapids is in stock. Set a start or exit pick in air, or clear that stock with an earlier operation" }), "orientation {q:?}: {e}");
    }
}

#[test]
fn a_start_pick_replaces_the_first_approach_both_ways() {
    // #8351: a start pick in air (Z 5, r 30) replaces the opening rapid on both ways (#3331).
    for q in [None, Some(1)] {
        let (world, mut history) = bar_to(&FLANGE, 0.0);
        if let Some(q) = q {
            set_orientation(&world, &mut history, TN, q);
        }
        let (warns, _) = verdict(&world, &mut history, "R1", neck_rough(Some((5.0, 30.0)), None));
        let named = warns.iter().any(|w| matches!(w, camcraft_app::verify::Warning::RapidInStock { .. }));
        assert!(!named, "orientation {q:?}: {warns:?}");
    }
}

#[test]
fn an_exit_pick_replaces_the_exit_over_the_raw_bar_both_ways() {
    // #8351: one Profile Finish ride over the issue's part in the raw bar, the bar ending at Z 0. Away
    // from the chuck the feed to the exit pick (Z 10, r 30) replaces the radial rapid at Z 0 out through
    // the bar (#3331), so no rapid is in stock. Toward the chuck the law that judges that lost exit skips
    // the last rung when an exit pick is set, and the verdict is the same.
    for q in [None, Some(1)] {
        let (world, mut history) = bar_to(&PART, 0.0);
        if let Some(q) = q {
            set_orientation(&world, &mut history, TN, q);
        }
        let exit = PathPick { xy: Point2::new(30.0, 0.0), z: Some(10.0) };
        let picks = camcraft_app::path_picks::PathPicks { exit: vec![exit], ..Default::default() };
        let (warns, _) = verdict(&world, &mut history, "F1", finish(0.0, picks));
        let named = warns.iter().any(|w| matches!(w, camcraft_app::verify::Warning::RapidInStock { .. }));
        assert!(!named, "orientation {q:?}: {warns:?}");
    }
}

#[test]
fn the_exit_where_the_part_runs_past_the_bar_end_is_refused_both_ways() {
    // #8351: one Profile Finish ride over the Ø40 body (Z -40 .. -20) in a raw bar that ends at Z -20,
    // where the part's neck runs on. Away from the chuck the ride leaves at Z -20 by a radial rapid out
    // through the uncut skin of the bar's end (r 21.6 .. 22): a rapid in stock. Toward the chuck the ride
    // leads in there at feed, and the rapid law judges the exit without that lead's cut, as main does.
    for q in [None, Some(1)] {
        let (world, mut history) = bar_to(&PART, -20.0);
        if let Some(q) = q {
            set_orientation(&world, &mut history, TN, q);
        }
        let (warns, posted) = verdict(&world, &mut history, "F1", finish(-20.0, Default::default()));
        let named = warns.iter().any(|w| matches!(w, camcraft_app::verify::Warning::RapidInStock { .. }));
        assert!(named, "orientation {q:?}: {warns:?}");
        let e = posted.expect_err("a rapid through the bar's end posted");
        assert!(e.contains("post blocked") && e.contains(if q.is_some() { "F1: rapid move" } else { "F1: Held for safety: rapid move 0 holds" }) && (q.is_some() || e.contains("8 (Z -20.000 r 20.800 -> Z -20.000 r 23.800, mm)")), "orientation {q:?}: {e}");
    }
}
