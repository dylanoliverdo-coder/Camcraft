//! #9850 review, BLOCKER 1's pins: `round_stock` stands in the operation's
//! own generation frame. The WCS yaw turns the round stock's centre with the
//! stock facets inside `WcsYaw::enter`, and a carried stock
//! (`StockSource::FromPrevious`) is composed with the setup carry transform,
//! so the credit and the exact proofs judge the cylinder where the rapid
//! actually travels - never the origin setup's raw coordinates.
//!
//! Each frame carries the review's two reproductions: a drill in pure air
//! must generate (the false refusal of the untransformed round is gone), and
//! a drill on the true rim must stay refused (the bypass is closed: the
//! round's own place is proved, never another frame's). The air rows pin the
//! post as well: with the WCS turned, these single-place rows post with the
//! gate open (review 6564841833 measured 37, 90, -120 and 180 degrees);
//! only a pattern folder is held under a turned WCS (#315).
//!
//! The delta review (6567953595, BLOCKER 1) adds the off-axis rows: with
//! the WcsOrigin's XY off the axis, a point carry added the origin's shift
//! to the folder's offsets and judged the places at the wrong spot. The
//! last tests pin the displacement carry and the review's P1/P2 probes.
//!
//! Provenance: the review's reproductions; our own synthetic fixtures (a
//! 100 x 30 round); no vendor material.
//!
//! Gate map (#9850): covers app::operation (job, wcs_yaw, drill_reach,
//! drill_r_plane, drill_top), app::setup_stock (the carry transform).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreatePatternFolder, CreateSetup, History,
    ImportModel, SetStock, SetWcsOrigin,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3, IDENTITY_Q, quat_from_euler};
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::rim_hole_dive_9337::{add, drill_op, drill_tool, spot, DEEPS, FLOOR, R_PLANE, STOCK_R, STOCK_TOP};

/// The dive's radius: the 6 mm drill of the rim hole fixture.
const DIVE_R: f64 = 3.0;

fn yaw90() -> [f64; 4] {
    quat_from_euler(0.0, 0.0, 90f64.to_radians())
}

/// The round at `at` in the one setup, the WCS turned 90 deg about Z at the
/// origin, the 5.9 mm pilot and the 6 mm dive at `q`, the dive at its R
/// plane under the stock top. The result: the world after the dive's
/// generation, or the text of the refusal.
fn yaw_row(at: Point3, q: Point2) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP },
            Location { pos: at, rot: IDENTITY_Q },
        )
        .expect("stock"),
    );
    h.execute(
        &world,
        SetWcsOrigin::new(&world, Location { pos: Point3::new(0.0, 0.0, STOCK_TOP), rot: yaw90() }).expect("wcs"),
    );
    pilot_and_dive(&world, &mut h, q)?;
    Ok(world)
}

/// Setup1 holds the round at `at`; Setup2 links it at [0, 0, 180] and takes
/// its stock from Setup1 (`FromPrevious` - the datum link sets the source by
/// itself, a second set is refused as redundant), so the carried round stands
/// at the mirrored place in Setup2's frame. The part stands at the origin -
/// the link turns about the part's bounds centre, so the round at (80, 0)
/// mirrors to (-80, 0) - and the part never reaches the drills' places. The
/// pilot and the dive stand at `q` in Setup2. The result: the world after
/// the dive's generation, or the text of the refusal.
fn carried_row(at: Point3, q: Point2) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0))),
    );
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP },
            Location { pos: at, rot: IDENTITY_Q },
        )
        .expect("stock"),
    );
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 180.0]).expect("link"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    pilot_and_dive(&world, &mut h, q)?;
    Ok(world)
}

/// The pilot and the dive of both fixtures: the 5.9 mm hole from the stock
/// top down at `q`, then the 6 mm dive at `q` from its R plane to the floor.
fn pilot_and_dive(world: &World, h: &mut History, q: Point2) -> Result<(), String> {
    h.execute(world, AddTool::new(world, "First", drill_tool(5.9)).expect("first tool"));
    add(world, h, "Hole1", "First", drill_op(q, 5.9 / 2.0, STOCK_TOP, 0.0, STOCK_TOP + 2.0))
        .map_err(|e| format!("Hole1: {e}"))?;
    h.execute(world, AddTool::new(world, "Dive", drill_tool(2.0 * DIVE_R)).expect("dive tool"));
    let dive =
        CreateOperation::new(world, "Dive1", "Dive", SrcRef::Stock, drill_op(q, DIVE_R, R_PLANE, FLOOR, R_PLANE))
            .map_err(|e| format!("create Dive1: {e:?}"))?;
    h.execute(world, dive);
    super::generate(world, h, "Dive1")
}

/// The WCS yaw turns the round's centre with the stock facets: the drill at
/// (0, 80) in Setup S stands at (80, 0) in the generation frame, 113 mm from
/// the round's turned centre at (0, -80) - pure air. The untransformed round
/// at (80, 0) met the disc and refused it (the review's first reproduction).
#[test]
fn a_pure_air_drill_under_a_turned_wcs_generates() {
    let world = yaw_row(Point3::new(80.0, 0.0, 0.0), Point2::new(0.0, 80.0))
        .expect("the drill stands in pure air: the round's centre turns with the stock facets");
    assert!(
        posting::post_setup_unwritten(&world).is_ok(),
        "the air row posts with an open gate under a turned WCS: only a pattern folder is held (#315)"
    );
}

/// The rim refusal survives the turn: the dive's disc straddles the turned
/// rim by 0.05 mm, the round's own place is proved against the turned centre,
/// and the refusal stands (the review's bypass reproduced the false pass).
#[test]
fn a_rim_drill_under_a_turned_wcs_stays_refused() {
    let p = spot(DEEPS[0]);
    let e = yaw_row(Point3::new(50.0, 0.0, 0.0), Point2::new(50.0 + p.x, p.y))
        .expect_err("the disc straddles the turned rim: the refusal must stand");
    assert!(e.contains("R plane Z"), "the refusal is the R plane law's: {e}");
}

/// The carried stock is composed with the setup carry transform: Setup2's
/// round stands at (-80, 0), and the drill at (80, 0) is 110 mm outside it -
/// pure air. The untransformed round at (80, 0) refused it (the review's
/// carried reproduction).
#[test]
fn a_pure_air_drill_on_a_carried_round_generates() {
    let world = carried_row(Point3::new(80.0, 0.0, 0.0), Point2::new(80.0, 0.0))
        .expect("the drill stands in pure air 110 mm outside the carried round");
    assert!(
        posting::post_setup_unwritten(&world).is_ok(),
        "the air row posts with an open gate on a carried round: only a pattern folder is held"
    );
}

/// The carried rim refusal: the 180 deg link mirrors (80, 0) to (-80, 0), and
/// the dive's disc straddles that round's true rim at (-74.810, 52.695) by
/// 0.05 mm, so the refusal stands.
#[test]
fn a_rim_drill_on_a_carried_round_stays_refused() {
    let p = spot(DEEPS[0]);
    let e = carried_row(Point3::new(80.0, 0.0, 0.0), Point2::new(-80.0 + p.x, p.y))
        .expect_err("the disc straddles the carried round's true rim: the refusal must stand");
    assert!(e.contains("R plane Z"), "the refusal is the R plane law's: {e}");
}

/// The fixture of review 6567953595 BLOCKER 1 (#9850 rework): a round at
/// (0,0), the WCS turned 90 deg about Z at the origin `origin` - off the
/// axis, so a point transform and a displacement transform differ - and a
/// 2-place folder on a 6 mm cycle at R Z12, with or without the 6 mm hole
/// at (0,0). The folder's places stand where the setup frame puts them:
/// the per-place offsets turn as displacements (the linear part alone),
/// never with the origin's shift the point transform added.
fn yaw_folder_row(origin: Point3, at: Point2, spacing: f64, dir: [f64; 3], hole: bool) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP },
            Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q },
        )
        .expect("stock"),
    );
    h.execute(
        &world,
        SetWcsOrigin::new(&world, Location { pos: origin, rot: yaw90() }).expect("wcs"),
    );
    if hole {
        h.execute(&world, AddTool::new(&world, "First", drill_tool(6.0)).expect("first tool"));
        add(
            &world,
            &mut h,
            "Hole1",
            "First",
            drill_op(Point2::new(0.0, 0.0), 3.0, STOCK_TOP, 0.0, STOCK_TOP + 2.0),
        )
        .map_err(|e| format!("Hole1: {e}"))?;
    }
    h.execute(&world, AddTool::new(&world, "SecondBit", drill_tool(6.0)).expect("second tool"));
    let op = CreateOperation::new(
        &world,
        "Second",
        "SecondBit",
        SrcRef::Stock,
        drill_op(at, 3.0, R_PLANE, FLOOR, R_PLANE),
    )
    .map_err(|e| format!("create Second: {e:?}"))?;
    h.execute(&world, op);
    h.execute(
        &world,
        CreatePatternFolder::new(
            &world,
            &PatternKind::Linear { dir, count: 2, spacing },
            Default::default(),
            &["Second".to_owned()],
        )
        .expect("folder"),
    );
    super::generate(&world, &mut h, "Second")?;
    Ok(world)
}

/// The review's P1a: the WCS off the axis at (100, 100, 30), the 6 mm hole
/// at (0,0), and a 2-place folder at (200,0) and (210,0) - both places 150
/// mm and more outside the round in the setup frame. The point carry put
/// the first place on the round's centre and refused the row ("R plane Z
/// 12.000 stands over place 1"); the displacement carry turns the offsets
/// alone, so both places stand in pure air and the row generates.
#[test]
fn a_folder_far_in_air_generates_under_an_off_axis_wcs() {
    yaw_folder_row(Point3::new(100.0, 100.0, STOCK_TOP), Point2::new(200.0, 0.0), 10.0, [1.0, 0.0, 0.0], true)
        .expect("both places stand in pure air: the offsets turn as displacements, not about the origin");
}

/// The P1b control: the same folder with the WCS on the axis at (0, 0, 30).
/// The origin's shift is zero there, so the row generated before the fix
/// and must generate after it.
#[test]
fn the_same_folder_generates_with_the_wcs_on_the_axis() {
    yaw_folder_row(Point3::new(0.0, 0.0, STOCK_TOP), Point2::new(200.0, 0.0), 10.0, [1.0, 0.0, 0.0], true)
        .expect("the on-axis control generates as before");
}

/// The P1c control: the same off-axis row without the hole ahead. The
/// folder's places ask their own question beside the copies; the hole or
/// its absence changes nothing where both places stand in air.
#[test]
fn the_folder_generates_without_the_hole_ahead() {
    yaw_folder_row(Point3::new(100.0, 100.0, STOCK_TOP), Point2::new(200.0, 0.0), 10.0, [1.0, 0.0, 0.0], false)
        .expect("the air places generate with or without the hole");
}

/// The review's P2a: the same off-axis WCS, and a 2-place folder whose
/// first place (60,0) stands in air and whose second (30,0) stands inside
/// the round on uncut metal at Z30 under R Z12. The point carry shifted
/// both places out of the round and generated the row; the displacement
/// carry judges each place where it stands, so the second place refuses
/// the row by name.
#[test]
fn a_folder_place_on_uncut_metal_refuses_under_an_off_axis_wcs() {
    let e = yaw_folder_row(Point3::new(100.0, 100.0, STOCK_TOP), Point2::new(60.0, 0.0), 30.0, [-1.0, 0.0, 0.0], true)
        .expect_err("place 2 stands on uncut metal at Z30 under R Z12: the refusal must stand");
    assert!(e.contains("R plane Z") && e.contains("place 2"), "the refusal names place 2: {e}");
}

/// The review's P2b: the same row with the second place at (52.95,0) - its
/// disc straddles the round's rim by 0.05 mm. The rim sliver refuses as
/// well; the carry fix must not open the rim.
#[test]
fn a_folder_place_on_the_rim_sliver_refuses_under_an_off_axis_wcs() {
    let e =
        yaw_folder_row(Point3::new(100.0, 100.0, STOCK_TOP), Point2::new(60.0, 0.0), 7.05, [-1.0, 0.0, 0.0], true)
            .expect_err("place 2's disc straddles the rim: the refusal must stand");
    assert!(e.contains("R plane Z") && e.contains("place 2"), "the refusal names place 2: {e}");
}

/// The P2 control: the same interior folder with the WCS on the axis. It
/// refused at generation before the fix ("R plane Z 12.000 stands over
/// place 2") and must refuse after it.
#[test]
fn an_on_axis_wcs_refuses_the_interior_place_too() {
    let e = yaw_folder_row(Point3::new(0.0, 0.0, STOCK_TOP), Point2::new(60.0, 0.0), 30.0, [-1.0, 0.0, 0.0], true)
        .expect_err("place 2 stands on uncut metal: the refusal must stand");
    assert!(e.contains("R plane Z") && e.contains("place 2"), "the refusal names place 2: {e}");
}
