//! #9000: a Slot one tool wide, 20 mm deep in a plain block, with a holder
//! or a shank wider than the slot. The band feeds through solid stock and no
//! wall stands under it, so verify was silent and the program posted. The
//! rows are the table of the issue. The controls post: a holder clear of the
//! block, a stack no wider than the cutter, and the same slot after earlier
//! operations cleared the stock under the holder.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x
//! 30 block over a 6 mm plate); no vendor material.
//!
//! Gate map (#9000): covers sim::verify (wide_reach), app::operation
//! (generate's verify), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

/// (shank diameter, shank length, holder diameter) over an 8 mm flute.
type Stack = (f64, f64, f64);
const HOLDER: Stack = (6.0, 4.0, 20.0);
const SHANK: Stack = (12.0, 30.0, 12.0);
const NARROW: Stack = (6.0, 30.0, 6.0);

fn slot(y: f64, width: f64, bottom: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: Point2::new(-30.0, y),
        b: Point2::new(30.0, y),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(55.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(bottom),
        stepdown: 4.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

/// The block, the plate, the operations `ahead` with a long plain mill,
/// then the slot at `y` with `stack`. The findings of that slot, and what
/// the post says.
fn run(stack: Stack, src: SrcRef, y: f64, ahead: &[OpParams]) -> (Vec<Warning>, Result<(), String>) {
    run_slot(stack, src, ahead, slot(y, 6.0, 10.0))
}

/// [`run`] with the last slot given whole.
fn run_slot(stack: Stack, src: SrcRef, ahead: &[OpParams], last: OpParams) -> (Vec<Warning>, Result<(), String>) {
    let (shank_d, shank_len, holder_d) = stack;
    let world: World = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let mill: Tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let long = Tool { flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, ..mill.clone() };
    let shaped = Tool { flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..mill };
    for (name, tool) in [("Long", long), ("Shaped", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    for (k, params) in ahead.iter().enumerate() {
        add(&format!("Ahead{k}"), "Long", SrcRef::Stock, params.clone());
    }
    add("Slot1", "Shaped", src, last);
    let e = model::find_by_name(&world, "Slot1").expect("op");
    let warns = model::toolpath_of(&world, &e).expect("path").warnings.clone();
    (warns, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

fn part() -> SrcRef {
    SrcRef::Entity("part".into())
}

#[test]
fn a_holder_or_a_wide_shank_through_open_stock_holds_the_post() {
    // The rows of the issue that posted, and those that a wall near the band already refused.
    let rows = [("holder", HOLDER), ("shank", SHANK)];
    for (name, stack) in rows {
        for (from, src) in [("stock", SrcRef::Stock), ("part", part())] {
            for y in [0.0, 10.0, 15.0] {
                let row = format!("{name}, {from}, Y{y}");
                let (warns, posted) = run(stack, src.clone(), y, &[]);
                assert!(warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{row}: {warns:?}");
                let refusal = posted.expect_err(&row);
                assert!(refusal.contains("shank/holder at move"), "{row}: {refusal}");
            }
        }
    }
}

#[test]
fn a_band_clear_of_the_block_and_a_narrow_stack_post() {
    for (row, stack, y) in [("holder off the block", HOLDER, 30.5), ("narrow", NARROW, 0.0)] {
        let (warns, posted) = run(stack, SrcRef::Stock, y, &[]);
        assert!(!warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{row}: {warns:?}");
        assert!(posted.is_ok(), "{row}: {posted:?}");
    }
}

/// `params` on a 3+2 plane that lies on the world's own XY plane, so the
/// heights and the points of the upright rows keep their meaning.
fn on_a_plane(mut params: OpParams) -> OpParams {
    let plane = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] };
    *params.tilt_slot().expect("a slot carries a tilt") = Some(plane);
    params
}

/// The tilted arm of the generator reads the stock beside the channel too.
/// It has no program ahead (docs/decisions/9000-wide-band-open-stock.md), so
/// ground that an earlier operation cleared still reads as stock: refused,
/// not silent.
#[test]
fn on_a_3_plus_2_plane_the_band_is_read_against_the_raw_stock() {
    let named = |warns: &[Warning]| warns.iter().any(|w| matches!(w, Warning::ShankHit { .. }));
    for (name, stack, floor) in [("holder", HOLDER, 20.0), ("shank", SHANK, 16.0)] {
        let (warns, _) = run_slot(stack, SrcRef::Stock, &[], on_a_plane(slot(0.0, 6.0, 10.0)));
        assert!(named(&warns), "{name}, open stock: {warns:?}");
        let ahead = [on_a_plane(slot(0.0, 26.0, floor))];
        let (warns, posted) = run_slot(stack, SrcRef::Stock, &ahead, on_a_plane(slot(0.0, 6.0, 10.0)));
        assert!(named(&warns), "{name}, cleared ahead: {warns:?}");
        assert!(posted.is_err(), "{name}");
    }
    let (warns, _) = run_slot(NARROW, SrcRef::Stock, &[], on_a_plane(slot(0.0, 6.0, 10.0)));
    assert!(!named(&warns), "a stack no wider than the cutter: {warns:?}");
}

/// The band stands over stock that earlier operations cleared: down to Z20
/// for the holder (its bottom ends at Z22), to Z16 for the shank (Z18).
#[test]
fn a_slot_in_ground_that_an_earlier_operation_cleared_posts() {
    for (name, stack, floor) in [("holder", HOLDER, 20.0), ("shank", SHANK, 16.0)] {
        let (warns, posted) = run(stack, SrcRef::Stock, 0.0, &[slot(0.0, 26.0, floor)]);
        assert_eq!(warns, vec![], "{name}");
        assert!(posted.is_ok(), "{name}: {posted:?}");
        // The same clearing 4 mm higher leaves stock under the band.
        let (warns, posted) = run(stack, SrcRef::Stock, 0.0, &[slot(0.0, 26.0, floor + 4.0)]);
        assert!(warns.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "{name}: {warns:?}");
        assert!(posted.is_err(), "{name}");
    }
}

/// A second setup that holds the part turned by `turn` degrees, after the
/// first one cut an opening of 26 mm through the block: the slot runs in the
/// middle of the opening, its 20 mm holder 3 mm clear of the walls.
fn in_a_carried_opening(turn: [f64; 3]) -> Vec<Warning> {
    in_a_carried_opening_to(turn, -1.0)
}

/// [`in_a_carried_opening`] with the opening cut down to `opening_bottom`
/// instead of through the block.
fn in_a_carried_opening_to(turn: [f64; 3], opening_bottom: f64) -> Vec<Warning> {
    in_a_carried_opening_at(turn, opening_bottom, 0.0)
}

/// [`in_a_carried_opening_to`] with the band's slot centred at `band_y`
/// instead of in the middle of the opening.
fn in_a_carried_opening_at(turn: [f64; 3], opening_bottom: f64, band_y: f64) -> Vec<Warning> {
    let world: World = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let mill: Tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let long = Tool { flute_len: 35.0, shank_d: 6.0, shank_len: 30.0, ..mill.clone() };
    let shaped = Tool { flute_len: 8.0, shank_d: HOLDER.0, shank_len: HOLDER.1, holder_d: HOLDER.2, holder_len: 25.0, ..mill };
    for (name, tool) in [("Long", long), ("Shaped", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    // The part is as high as the block, so a turn about its centre keeps the block at Z 0 to 30.
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 30.0))));
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let mut add = |name: &str, tool: &str, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, SrcRef::Stock, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    add("Opening", "Long", slot(0.0, 26.0, opening_bottom));
    let mut turned = History::default();
    turned.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    turned.execute(&world, AlignPartToSetup::angles(&world, "Setup2", turn).expect("turn"));
    add("Slot1", "Shaped", slot(band_y, 6.0, 10.0));
    let e = model::find_by_name(&world, "Slot1").expect("op");
    model::toolpath_of(&world, &e).expect("path").warnings.clone()
}

/// An opening cut through before the part was turned over reads as air on
/// every turn: the column's old underside is not stock (#9075). The program
/// ahead reads one top for each column, and a column the program cut through
/// has no top standing. The pin is the false refusal's family: no shank hit
/// in air, and no flute short buried in the old underside. The fixture's part
/// cube is never cut, so the part-mesh readings of the rows (Gouge,
/// RapidInPart) stand on every row before and after the fix, and are not
/// this issue's.
#[test]
fn an_opening_cut_before_the_part_was_turned_over_reads_as_air() {
    let phantom = |warns: &[Warning]| warns.iter().any(|w| matches!(w, Warning::ShankHit { .. } | Warning::FluteShort { .. }));
    let upright = in_a_carried_opening([0.0, 0.0, 180.0]);
    assert!(!phantom(&upright), "turned about Z the opening is air: {upright:?}");
    let over = in_a_carried_opening([180.0, 0.0, 0.0]);
    assert!(!phantom(&over), "turned over, the opening is air too: {over:?}");
}

/// The same opening cut only in part: a 5 mm floor stands under it, so the
/// turned-over part still reads stock under the band and the holder is still
/// refused (#9075).
#[test]
fn an_opening_cut_only_in_part_still_reads_as_stock_after_the_turn() {
    let named = |warns: &[Warning]| warns.iter().any(|w| matches!(w, Warning::ShankHit { .. }));
    let over = in_a_carried_opening_to([180.0, 0.0, 0.0], 5.0);
    assert!(named(&over), "the 5 mm floor stands under the band: {over:?}");
}

/// The solid wall beside the turned-over opening is still stock, and a
/// holder that really stands in it is still held (#9075; the coordinator's
/// pin #8184170493). The band shifts 4 mm off the opening's centre: its
/// flute stays in the air of the opening, but its 20 mm holder reaches past
/// the opening's wall (y 13) into the solid block (y 13 to 20).
#[test]
fn a_holder_in_the_solid_wall_beside_the_turned_over_opening_is_still_held() {
    let named = |warns: &[Warning]| warns.iter().any(|w| matches!(w, Warning::ShankHit { .. }));
    let over = in_a_carried_opening_at([180.0, 0.0, 0.0], -1.0, 4.0);
    assert!(named(&over), "the solid wall beside the opening still holds the holder: {over:?}");
}

/// An unjudged floor keeps the raw reading (#9075; #8184170493). A side-on
/// turn does not judge the floor (`carry_side` clears it), so the opening's
/// old underside still reads as standing stock and the refusal stands: the
/// conservative side of the fix, pinned so a later loosening cannot pass it.
#[test]
fn a_side_on_turn_without_a_judged_floor_still_reads_the_opening_as_stock() {
    let named = |warns: &[Warning]| warns.iter().any(|w| matches!(w, Warning::ShankHit { .. }));
    let side = in_a_carried_opening([90.0, 0.0, 0.0]);
    assert!(named(&side), "the unjudged floor keeps the raw reading: {side:?}");
}
