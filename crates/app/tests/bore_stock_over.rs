//! #9019: a rings bore under stock that stands over its mouth. The bore
//! keeps its plain plan unless a rapid of that plan ends in stock. Then
//! only that hole starts above the stock over it. A hole that an operation
//! ahead cleared keeps the short rapid, for each cutter, also beside a
//! hole that is raised. The cut levels never move. Where the raised entry
//! is refused, the plain plan stays, says why, and the rapid law blocks
//! the post.
//!
//! Provenance: our own fixtures, specced from the Prime Directive and the
//! shop rule "never rapid into uncut stock"; no vendor material.
//!
//! Gate map (#9019): covers app::operation (the Bore arm, top_stock,
//! level_stock, bore_carry), motion::machining2d (bore), sim::verify
//! (rapids, prior), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{CARRIED_STOCK_NOTE, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// The top of the 60 x 60 x 20 block (X and Y -30 to 30).
const TOP: f64 = 20.0;
/// The default plunge height.
const PLUNGE: f64 = 2.0;

fn hole(x: f64, radius: f64, mouth: f64) -> Hole {
    Hole { xy: Point2::new(x, 15.0), radius, entry_z: mouth, floor_z: 4.0, through: false, stepped: false }
}

fn bore(holes: Vec<Hole>) -> OpParams {
    OpParams::Bore {
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        pass_start: camcraft_app::machining2d::PassStart::Auto,
        break_through: None,
        strategy: Default::default(),
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes,
        picks: Default::default(),
    }
}

/// The rings bore of `holes` with cutter `tool` ("CC" cuts at its centre,
/// "NC" does not), behind a bore of `ahead` from the top of the block: its
/// path, its rapids into stock, and the verdict of the post.
fn run(tool: &str, ahead: Option<Hole>, holes: Vec<Hole>) -> (Toolpath, Vec<Warning>, Result<(), String>) {
    run_op(tool, ahead, bore(holes))
}

fn run_op(tool: &str, ahead: Option<Hole>, op: OpParams) -> (Toolpath, Vec<Warning>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, "CC", t.clone()).expect("tool"));
    h.execute(&world, AddTool::new(&world, "NC", Tool { center_cutting: false, ..t }).expect("tool"));
    if let Some(first) = ahead {
        h.execute(&world, CreateOperation::new(&world, "Op1", "CC", SrcRef::Stock, bore(vec![first])).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate the bore ahead"));
    }
    h.execute(&world, CreateOperation::new(&world, "Op2", tool, SrcRef::Stock, op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op2").expect("generate"));
    let e = model::find_by_name(&world, "Op2").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("a path");
    let rapids = cache.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).cloned().collect();
    (cache.path.clone(), rapids, posting::post_setup_unwritten(&world).map(|_| ()))
}

/// Where the first vertical rapid down in the hole at `x` ends.
fn first_stop(path: &Toolpath, x: f64) -> f64 {
    path.moves
        .iter()
        .find(|m| m.kind == MoveKind::Rapid && (m.to.x - x).abs() < 9.0 && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .expect("an entry rapid")
}

/// The heights of the level cuts in the hole at `x`, from the top down.
fn levels(path: &Toolpath, x: f64) -> Vec<f64> {
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed&& (m.to.x - x).abs() < 9.0 && (m.from.z - m.to.z).abs() < 1e-9)
        .map(|m| m.to.z)
        .collect();
    zs.dedup();
    zs
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_hole_cleared_ahead_keeps_the_short_rapid_and_posts() {
    // The bore ahead opened the same hole to its floor. No stock stands in
    // it, but the block stands to Z 20 all round its rim.
    for tool in ["CC", "NC"] {
        let (path, rapids, posted) = run(tool, Some(hole(15.0, 5.0, TOP)), vec![hole(15.0, 5.0, 10.0)]);
        let z = first_stop(&path, 15.0);
        assert!(near(z, 10.0 + PLUNGE), "{tool}: the rapid stops at Z {z}, and the tool feeds through air");
        assert!(rapids.is_empty(), "{tool}: {rapids:?}");
        assert!(posted.is_ok(), "{tool}: {posted:?}");
        assert_eq!(levels(&path, 15.0), [10.0, 8.0, 6.0, 4.0], "{tool}");
    }
}

#[test]
fn an_uncut_hole_starts_above_the_block_with_the_same_levels() {
    let (path, rapids, posted) = run("CC", None, vec![hole(15.0, 5.0, 10.0)]);
    let z = first_stop(&path, 15.0);
    assert!(near(z, TOP + PLUNGE), "the rapid stops at Z {z}");
    assert!(rapids.is_empty(), "{rapids:?}");
    assert!(posted.is_ok(), "{posted:?}");
    assert_eq!(levels(&path, 15.0), [10.0, 8.0, 6.0, 4.0]);
    assert!(
        path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE) && n.contains("Z20.000 over the mouth")),
        "{:?}",
        path.notes
    );
}

#[test]
fn only_the_hole_under_stock_is_raised() {
    // One operation, two holes: X 15 is cleared, X -12 is not. The order
    // of the holes does not matter.
    let (cleared, uncut) = (hole(15.0, 5.0, 10.0), hole(-12.0, 8.0, 15.0));
    for (tool, holes) in [("CC", vec![cleared, uncut]), ("CC", vec![uncut, cleared]), ("NC", vec![cleared, uncut])] {
        let (path, rapids, posted) = run(tool, Some(hole(15.0, 5.0, TOP)), holes);
        let (low, high) = (first_stop(&path, 15.0), first_stop(&path, -12.0));
        assert!(near(low, 10.0 + PLUNGE), "{tool}: the cleared hole starts at Z {low}");
        assert!(near(high, TOP + PLUNGE), "{tool}: the uncut hole starts at Z {high}");
        assert!(rapids.is_empty(), "{tool}: {rapids:?}");
        assert!(posted.is_ok(), "{tool}: {posted:?}");
    }
}

#[test]
fn a_refused_raise_keeps_the_plain_plan_says_why_and_blocks_the_post() {
    // The hole is too narrow for a ramp of a cutter that does not cut at
    // its centre, so it cannot start above the block.
    let (path, rapids, posted) = run("NC", None, vec![hole(15.0, 5.0, 10.0)]);
    let z = first_stop(&path, 15.0);
    assert!(near(z, 10.0 + PLUNGE), "the plain plan stays, not Z {z}");
    assert!(!rapids.is_empty(), "the rapid into the block went unnamed");
    assert!(
        path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE) && n.contains("cannot start above it") && n.contains("Z20.000")),
        "{:?}",
        path.notes
    );
    match posted {
        Ok(()) => panic!("a program with a rapid into the block posted"),
        Err(e) => assert!(e.contains("post blocked") && e.contains("rapid move"), "{e}"),
    }
}

/// #9161 cause 1: mouth Z19, block to Z20, stepdown 6, level link Clearance or
/// Retract. The first rapid of the plain plan stops at Z21 (over the block),
/// and each later rapid stops over stock this bore already cut. The plain plan
/// must stay, with no Carried stock note.
#[test]
fn clearance_and_retract_level_links_keep_plain_plan_over_own_cuts() {
    use camcraft_app::links::{Link, Links};
    for (link, retract) in [(Link::Clearance, None), (Link::Retract, Some(Height::fixed(25.0)))] {
        let mut op = bore(vec![hole(15.0, 5.0, 19.0)]);
        if let OpParams::Bore { links, retract_z, stepdown, .. } = &mut op {
            *links = Links { level: link, ..Links::PLANAR };
            *retract_z = retract;
            *stepdown = 6.0;
        }
        let (path, rapids, posted) = run_op("CC", None, op);
        let z = first_stop(&path, 15.0);
        assert!(near(z, 19.0 + PLUNGE), "{link:?}: the first rapid was raised to Z {z}");
        assert!(rapids.is_empty(), "{link:?}: {rapids:?}");
        assert!(posted.is_ok(), "{link:?}: {posted:?}");
        assert!(
            !path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE)),
            "{link:?}: false carried-stock note: {:?}",
            path.notes
        );
    }
}

/// #9161 cause 2: level link Keep down with two coaxial holes in one operation.
/// The first hole cuts from Z20 down to Z12; the second hole starts at Z12 on
/// the same axis, so its plain rapid to Z14 stops in air opened by the first
/// hole. It must not be raised to Z22 or carry a false Carried stock note.
#[test]
fn coaxial_second_hole_with_keep_down_keeps_plain_plan_over_earlier_hole() {
    use camcraft_app::links::{Link, Links};
    for (upper_r, expect_post) in [(5.0, true), (8.0, false)] {
        let upper = Hole { xy: Point2::new(15.0, 15.0), radius: upper_r, entry_z: TOP, floor_z: 12.0, through: false, stepped: false };
        let lower = Hole { xy: Point2::new(15.0, 15.0), radius: 5.0, entry_z: 12.0, floor_z: 4.0, through: false, stepped: false };
        let mut op = bore(vec![upper, lower]);
        if let OpParams::Bore { links, .. } = &mut op {
            *links = Links { level: Link::KeepDown, ..Links::PLANAR };
        }
        let (path, rapids, posted) = run_op("CC", None, op);
        let stops: Vec<f64> = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Rapid && (m.to.x - 15.0).abs() < 9.0 && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
            .map(|m| m.to.z)
            .collect();
        assert_eq!(stops.len(), 2, "r={upper_r}: expected one entry rapid per hole, got {stops:?}");
        assert!(near(stops[0], TOP + PLUNGE), "r={upper_r}: upper hole starts at Z {}", stops[0]);
        assert!(near(stops[1], 12.0 + PLUNGE), "r={upper_r}: lower hole was raised to Z {}", stops[1]);
        assert!(rapids.is_empty(), "r={upper_r}: {rapids:?}");
        if expect_post {
            assert!(posted.is_ok(), "r={upper_r}: {posted:?}");
        }
        assert!(
            !path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE)),
            "r={upper_r}: false carried-stock note: {:?}",
            path.notes
        );
    }
}

/// Safety pin for #9161 cause 2: if an earlier coaxial hole stops above the
/// second hole's rapid (uncut stock remains between them), or if the deeper
/// hole is bored first, the rapid into uncut stock is still raised and posts
/// with zero RapidInStock.
#[test]
fn coaxial_hole_still_raises_when_earlier_hole_did_not_clear_the_rapid() {
    use camcraft_app::links::{Link, Links};
    // Case A: upper hole stops at Z16, lower hole mouth is Z12 (plain rapid Z14 < Z16).
    let shallow = Hole { xy: Point2::new(15.0, 15.0), radius: 5.0, entry_z: TOP, floor_z: 16.0, through: false, stepped: false };
    let deep = Hole { xy: Point2::new(15.0, 15.0), radius: 5.0, entry_z: 12.0, floor_z: 4.0, through: false, stepped: false };
    let mut op = bore(vec![shallow, deep]);
    if let OpParams::Bore { links, .. } = &mut op {
        *links = Links { level: Link::KeepDown, ..Links::PLANAR };
    }
    let (path, rapids, posted) = run_op("CC", None, op);
    let stops: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.to.x - 15.0).abs() < 9.0 && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .collect();
    assert_eq!(stops.len(), 2, "expected one entry rapid per hole, got {stops:?}");
    assert!(stops[1] >= 16.0 - 1e-6, "lower hole rapid dove into uncut stock at Z {}", stops[1]);
    assert!(rapids.is_empty(), "{rapids:?}");
    assert!(posted.is_ok(), "{posted:?}");

    // Case B: deeper hole first, upper hole second (nothing cut before the deeper hole).
    let upper = Hole { xy: Point2::new(15.0, 15.0), radius: 5.0, entry_z: TOP, floor_z: 12.0, through: false, stepped: false };
    let mut rev = bore(vec![deep, upper]);
    if let OpParams::Bore { links, .. } = &mut rev {
        *links = Links { level: Link::KeepDown, ..Links::PLANAR };
    }
    let (path, rapids, posted) = run_op("CC", None, rev);
    let z0 = first_stop(&path, 15.0);
    assert!(near(z0, TOP + PLUNGE), "deeper hole first must raise to Z22, got Z {z0}");
    assert!(rapids.is_empty(), "{rapids:?}");
    assert!(posted.is_ok(), "{posted:?}");
}

/// #9161 review blocker: Op1 clears a D12 hole with a 4 mm end mill from Z20
/// to Z12; Op2 follows with an 8 mm end mill on the same axis from Z12 to Z4
/// using Clearance level links. Where the post gate's sure prior grid does not
/// acquit Op2's first rapid, bore_carry must raise it above the block so Op2
/// posts cleanly.
#[test]
fn smaller_prior_cutter_bore_raises_when_sure_grid_does_not_acquit_first_rapid() {
    use camcraft_app::links::{Link, Links};
    let world = new_world();
    let mut h = History::default();
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let t4 = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("EM-0400-2FL");
    let t8 = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("EM-0800-4FL");
    h.execute(&world, AddTool::new(&world, "T4", t4).expect("tool"));
    h.execute(&world, AddTool::new(&world, "T8", t8).expect("tool"));

    let mut op1 = bore(vec![Hole { xy: Point2::new(0.0, 0.0), radius: 6.0, entry_z: TOP, floor_z: 12.0, through: false, stepped: false }]);
    if let OpParams::Bore { stepdown, .. } = &mut op1 {
        *stepdown = 4.0;
    }
    h.execute(&world, CreateOperation::new(&world, "Op1", "T4", SrcRef::Stock, op1).expect("create Op1"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate Op1"));

    let mut op2 = bore(vec![Hole { xy: Point2::new(0.0, 0.0), radius: 6.0, entry_z: 12.0, floor_z: 4.0, through: false, stepped: false }]);
    if let OpParams::Bore { links, stepdown, .. } = &mut op2 {
        *links = Links { level: Link::Clearance, ..Links::PLANAR };
        *stepdown = 2.0;
    }
    h.execute(&world, CreateOperation::new(&world, "Op2", "T8", SrcRef::Stock, op2).expect("create Op2"));
    h.execute(&world, GenerateOperation::new(&world, "Op2").expect("generate Op2"));

    let e = model::find_by_name(&world, "Op2").expect("Op2");
    let cache = model::toolpath_of(&world, &e).expect("Op2 path");
    let rapids: Vec<_> = cache.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    assert!(rapids.is_empty(), "Op2 rapid warnings: {rapids:?}");
    let posted = posting::post_setup_unwritten(&world);
    assert!(posted.is_ok(), "Op2 must post cleanly: {posted:?}");
}

/// #9161 safety pin for `foot_r` in `over_mouth`: an earlier hole clears the
/// centre of a later offset hole's rapid down, but the tool footprint rim
/// still extends into uncut stock. `over_mouth` must raise the second hole so
/// it produces zero `RapidInStock` (mutating `foot_r = 0.0` leaves the rapid
/// at Z14 inside stock).
#[test]
fn offset_second_hole_with_centre_cleared_but_rim_in_stock_raises() {
    use camcraft_app::links::{Link, Links};
    let h1 = Hole { xy: Point2::new(0.0, 0.0), radius: 5.0, entry_z: TOP, floor_z: 12.0, through: false, stepped: false };
    // Centre (3.0, 0.0) lies inside h1 (radius 5.0), so the rapid centre is
    // cleared to Z12, while the 4 mm tool rim reaches X 7+ into uncut Z20 stock.
    let h2 = Hole { xy: Point2::new(3.0, 0.0), radius: 5.0, entry_z: 12.0, floor_z: 4.0, through: false, stepped: false };
    let mut op = bore(vec![h1, h2]);
    if let OpParams::Bore { links, .. } = &mut op {
        *links = Links { level: Link::KeepDown, ..Links::PLANAR };
    }
    let (path, rapids, _) = run_op("CC", None, op);
    let stops: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .collect();
    assert_eq!(stops.len(), 2, "expected one entry rapid per hole, got {stops:?}");
    assert!(near(stops[1], TOP + PLUNGE), "second hole rim is in stock and must raise to Z22, got Z {}", stops[1]);
    assert!(rapids.is_empty(), "{rapids:?}");
}
