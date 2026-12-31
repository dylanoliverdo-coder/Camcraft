//! #8351 review 1 BLOCKER: the stroke is judged on the control point the
//! post writes, whatever way the ride leads. The issue's part (Ø40 / Ø30
//! in a Ø44 bar) roughed to Z -40 with the default insert (orientation 2)
//! puts the control point at Z -40.8. An exit pick above the bar but
//! under the rapids is air to the post's lead check (it reads the bar's
//! radius); it must not turn the stroke check back to the nose centre.
//! The lead is the post's check alone: the slides' reading converts even
//! a ride the lead check refuses.
//!
//! Gate map (M4.4): covers app::machine (lathe_stroke) and app::posting
//! (the nose module: control_point_path, posted_path_in).
//! Lane shape: seconds.

use super::*;
use camcraft_app::cl::Toolpath;

/// The issue's part: Ø40 over Z -40 .. -20, Ø30 over Z -20 .. 0.
const ISSUE_PART: [(f64, f64); 6] = [(0.0, -40.0), (20.0, -40.0), (20.0, -20.0), (15.0, -20.0), (15.0, 0.0), (0.0, 0.0)];

/// The built-in Lathe with its Z floor at `z_min`, Fanuc Lathe, a Ø44
/// bar from Z -42 to Z +2, the insert in orientation `q` (None: the
/// catalog's 2), and Profile Rough of the issue's part to Z -40 with an
/// exit pick at (Z, r) when one is given.
fn issue_rough(z_min: f64, exit: Option<(f64, f64)>, q: Option<u8>) -> World {
    let text = posting::builtin_machine_text("Lathe").expect("built-in Lathe");
    let edited = text.replacen("\"min\": -615.0, \"max\": 615.0", &format!("\"min\": {z_min:?}, \"max\": 615.0"), 1);
    assert_ne!(edited, text, "fixture: the Z band was rewritten");
    let m = machine::parse_mch(&edited).expect("the edited lathe parses");
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(0.0, 0.0, -42.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 44.0, height: 44.0 }, at).expect("bar stock"));
    h.execute(&world, LoadMachine::new(&world, "lathe-z.mch".into(), Some(m)).expect("edited lathe"));
    let post = camcraft_app::schema::PostRef::Named("Fanuc Lathe".into());
    h.execute(&world, camcraft_app::commands::SelectPost::new(&world, post).expect("lathe post"));
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    tool.orientation = q.or(tool.orientation);
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", revolve(&ISSUE_PART)));
    let mut picks = camcraft_app::path_picks::PathPicks::default();
    picks.exit.extend(exit.map(|(z, r)| camcraft_app::path_picks::PathPick { xy: camcraft_app::geo2d::Point2::new(r, 0.0), z: Some(z) }));
    let rough = OpParams::ProfileRough {
        tolerance: 0.05,
        clearance_z: Height::fixed(25.0),
        top_z: Height::fixed(0.0),
        bottom_z: Height::fixed(-40.0),
        stepdown: 0.5,
        stock_to_leave: 0.25,
        feed: 300.0,
        plunge_feed: 80.0,
        picks,
    };
    generate(&world, &mut h, "R1", rough);
    world
}

fn issue_post(world: &World) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("camcraft_lathe_issue_{}_{:?}.nc", std::process::id(), std::thread::current().id()));
    let posted = posting::post_setup(world, &path);
    let _ = std::fs::remove_file(&path);
    posted.map(|_| ())
}

#[test]
fn a_z_overtravel_is_refused_by_name_with_or_without_an_exit_pick_between_the_bar_and_the_rapids() {
    let reach = "reaches -40.800 in Z, the stroke is -40.400..615.000";
    for exit in [None, Some((5.0, 25.0))] {
        let world = issue_rough(-40.4, exit, None);
        let m = machine::of(&world).1.expect("mounted");
        let c = check_document(&world, &m).expect("checks");
        assert!(c.problems.iter().any(|p| p.starts_with("R1: move ") && p.contains(reach)), "exit {exit:?}: {:?}", c.problems);
        let e = issue_post(&world).expect_err("a Z over-travel never posts");
        assert!(e.contains(reach), "exit {exit:?}: the post names the stroke: {e}");
    }
}

#[test]
fn the_exit_pick_between_the_bar_and_the_rapids_posts_inside_the_stroke() {
    // The pair's premise: with the floor at -40.8 the same pick is
    // clean to the stroke check and to the post's lead check.
    let world = issue_rough(-40.8, Some((5.0, 25.0)), None);
    let m = machine::of(&world).1.expect("mounted");
    let c = check_document(&world, &m).expect("checks");
    assert!(c.is_ok(), "{:?}", c.problems);
    issue_post(&world).unwrap_or_else(|e| panic!("an exit pick in air inside the stroke posts: {e}"));
}

#[test]
fn the_slides_read_the_control_point_of_a_ride_the_lead_check_refuses() {
    // Orientation 1 rides away from the chuck; posted with an insert in
    // orientation 2 the lead check refuses it, and the conversion the
    // stroke reads still gives the control point (Z one nose radius
    // under the nose centre), never the nose centre.
    let world = issue_rough(-600.0, None, Some(1));
    let e = model::find_by_name(&world, "R1").expect("op");
    let away = model::toolpath_of(&world, &e).expect("cache").path;
    let params = model::operation_of(&world, &e).expect("the op").params;
    let mut q2 = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    q2.orientation = Some(2);
    posting::nose::posted_path(&params, TOOL, &q2, &away, [0.0; 3]).expect_err("the post refuses the lead");
    let (slides, q) = posting::nose::control_point_path(&params, TOOL, &q2, &away, [0.0; 3]).expect("the lead never fails the conversion");
    assert_eq!(q, Some(2));
    let low = |p: &Toolpath| p.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min);
    assert!((low(&slides) - (low(&away) - q2.nose_radius)).abs() < 1e-9, "the control point, not the nose centre");
}
