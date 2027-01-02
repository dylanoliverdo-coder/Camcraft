//! #9337: a 6 mm drill rapids down at the rim of a round stock into a hole
//! that was drilled there before. The first hole's centre stands outside the
//! round, so only a thin part of the hole is in the stock; the second drill's
//! R plane (Top, Z12) is under the stock top (Z30). The hole is open to the
//! width of the tool (6 to 10 mm first hole against the 6 mm drill), so every
//! row posts: the rapid down travels in air the program ahead cut.
//!
//! #9850: every row shows the job posts - no rapid warning, the post gate
//! open, and no false R plane note. The limits of the credit stay refused: a
//! hole narrower than the tool, one that stops over the R plane, a pointed
//! drill whose full width does not reach it, a centre 0.01 mm away, and a
//! pattern folder with one copy without a first hole. The credit is not
//! wider than the job of #9337: it is the round stock's, it reads for the R
//! plane law alone, and the note about the R plane tells the true floor - it
//! fires only when the R plane truly sits on the credited floor.
//!
//! The later review rows of #9850 live in `rim_hole_rows_9850.rs`, on the
//! program harness of `rim_hole_program_9850.rs`.
//!
//! Provenance: the job of the issue; our own synthetic fixture (a 100 x 30
//! round); no vendor material.
//!
//! Gate map (#9337): covers app::operation (drill_reach, drill_top,
//! drill_prior), sim::verify (dive_proof), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, CreatePatternFolder, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole, R_PLANE_ON_HOLE_TOP_NOTE};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::PatternKind;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::catalog_tool;

/// The angle of the rim contact, as the issue names it.
pub(super) const DEG: f64 = 84.375;
/// The round stock: 100 mm across, 30 mm high.
pub(super) const STOCK_R: f64 = 50.0;
pub(super) const STOCK_TOP: f64 = 30.0;
/// The second drill: 6 mm, its R plane at Z12 under the stock top.
const TOOL_R: f64 = 3.0;
pub(super) const R_PLANE: f64 = 12.0;
pub(super) const FLOOR: f64 = 8.0;
/// The first hole's diameters and the depths of the second drill in the
/// true round, as the issue's table.
const HOLES: [f64; 6] = [6.0, 6.5, 7.0, 7.5, 8.0, 10.0];
pub(super) const DEEPS: [f64; 6] = [0.05, 0.1, 0.2, 0.3, 0.5, 0.7];

/// The centre of the holes: `deep` mm of the tool stands in the true round.
pub(super) fn spot(deep: f64) -> Point2 {
    let at = STOCK_R + TOOL_R - deep;
    let (s, c) = DEG.to_radians().sin_cos();
    Point2::new(at * c, at * s)
}

/// A drill whose shank and holder are as thin as its cutter, so its own
/// stack stays clear of the rim (#9289's harness reads the same way).
pub(super) fn drill_tool(dia: f64) -> Tool {
    Tool {
        diameter: dia,
        flute_len: 35.0,
        shank_d: dia,
        shank_len: 30.0,
        holder_d: dia,
        holder_len: 25.0,
        ..catalog_tool("DR-0600")
    }
}

pub(super) fn drill_op(p: Point2, hole_r: f64, entry_z: f64, floor_z: f64, r_plane: f64) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(r_plane)),
        top_z: Height::fixed(r_plane),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![Hole { xy: p, radius: hole_r, entry_z, floor_z, through: false, stepped: false }],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

pub(super) fn add(world: &World, h: &mut History, name: &str, tool: &str, params: OpParams) -> Result<(), String> {
    let op = CreateOperation::new(world, name, tool, SrcRef::Stock, params).map_err(|e| format!("create {name}: {e:?}"))?;
    h.execute(world, op);
    super::generate(world, h, name)
}

/// One fixture: the round stock, the first hole as the row asks (`None`: no
/// first hole; the tuple is the diameter, the floor and a flat 180-degree
/// point), then the 6 mm drill at its R plane `r_plane`, its centre `off` mm
/// from the first hole's centre, in a pattern folder with `places` places
/// when that is above 1. The result: the world after the second drill's
/// generation, or the text of the refusal.
fn build(hole1: Option<(f64, f64, bool)>, deep: f64, off: Point2, r_plane: f64, places: u32) -> Result<World, String> {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: STOCK_TOP }, Default::default()).expect("stock"),
    );
    let p = spot(deep);
    if let Some((d1, floor, flat)) = hole1 {
        let mut first = drill_tool(d1);
        if flat {
            first.tip_angle = 180.0;
        }
        h.execute(&world, AddTool::new(&world, "First", first).expect("first tool"));
        // The first hole: from the stock top down, over the rim sliver.
        add(&world, &mut h, "Hole1", "First", drill_op(p, d1 / 2.0, STOCK_TOP, floor, STOCK_TOP + 2.0))
            .map_err(|e| format!("Hole1 ({d1} mm): {e}"))?;
    }
    h.execute(&world, AddTool::new(&world, "Dive", drill_tool(2.0 * TOOL_R)).expect("dive tool"));
    let q = Point2::new(p.x + off.x, p.y + off.y);
    // The second drill: same place, R plane `r_plane` under the stock top Z30.
    let dive = CreateOperation::new(&world, "Dive1", "Dive", SrcRef::Stock, drill_op(q, TOOL_R, r_plane, FLOOR, r_plane))
        .map_err(|e| format!("create Dive1: {e:?}"))?;
    h.execute(&world, dive);
    if places > 1 {
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: places, spacing: 10.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["Dive1".to_owned()]).expect("folder"));
    }
    super::generate(&world, &mut h, "Dive1")?;
    Ok(world)
}

/// One row of the issue's table: the round, the first hole of `d1` at the
/// rim, then the 6 mm drill down to its R plane in the open hole. The result
/// of the second drill: the world it posted in, or its refusal's text.
fn row(d1: f64, deep: f64) -> Result<World, String> {
    build(Some((d1, 0.0, false)), deep, Point2::new(0.0, 0.0), R_PLANE, 1)
}

/// Every row of the issue's table: the hole is open to the width of the
/// tool, so the dive posts. (#9337's Done means.) Each row shows the post
/// (#9850's first point): no rapid warning, the post gate open, and no false
/// R plane note - the note reads the true floor, which stands under the R
/// plane here, so it does not fire.
#[test]
fn a_dive_into_a_hole_open_to_the_tool_width_posts() {
    let mut refused = Vec::new();
    for &d1 in &HOLES {
        for &deep in &DEEPS {
            match row(d1, deep) {
                Ok(world) => {
                    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Dive1").expect("op")).expect("path");
                    let rapid = tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
                    let note = tp.path.notes.iter().any(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE));
                    let gate = posting::post_setup_unwritten(&world);
                    println!(
                        "row {d1} mm hole, {deep} mm deep: posts (rapid warning: {rapid}, R plane note: {note}, post gate: {})",
                        if gate.is_ok() { "open" } else { "closed" }
                    );
                    if rapid || note || gate.is_err() {
                        refused.push((d1, deep, format!("rapid warning: {rapid}, R plane note: {note}, post gate: {}", gate.err().unwrap_or_default())));
                    }
                }
                Err(e) => {
                    println!("row {d1} mm hole, {deep} mm deep: REFUSED - {e}");
                    refused.push((d1, deep, e));
                }
            }
        }
    }
    assert!(
        refused.is_empty(),
        "{} of {} rows of the table do not post, but the hole is open to the width of the tool:\n{}",
        refused.len(),
        HOLES.len() * DEEPS.len(),
        refused.iter().map(|(d1, deep, e)| format!("  {d1} mm hole, {deep} mm: {e}")).collect::<Vec<_>>().join("\n")
    );
}

/// The limits of the credit (#9850's third point): the credit is not wider
/// than the job of #9337. Every row stays refused, and by name - the R plane
/// law says the rapid would cross uncut stock. The credit is the round
/// stock's; a box or model stock keeps the grid's read (the law of the
/// fixture above).
#[test]
fn the_limits_of_the_credit_stay_refused() {
    let zero = Point2::new(0.0, 0.0);
    let away = Point2::new(0.01, 0.0);
    let cases: [(&str, Result<World, String>); 6] = [
        // A hole narrower than the tool: the disc does not stand in the hole.
        ("a hole narrower than the tool", build(Some((5.9, 0.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // The first hole stops over the R plane: nothing is open at Z12.
        ("the first hole stops over the R plane", build(Some((10.0, 15.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // A pointed drill whose full width does not reach the R plane: at
        // Z12 the hole is 1.66 mm wide, the disc 6 mm.
        ("a pointed drill whose full width does not reach it", build(Some((10.0, 11.0, false)), DEEPS[0], zero, R_PLANE, 1)),
        // A centre 0.01 mm away: not the same hole, and the disc overhangs.
        ("a centre 0.01 mm away", build(Some((6.0, 0.0, false)), DEEPS[0], away, R_PLANE, 1)),
        // A pattern folder with one copy without a first hole: the second
        // place stands in virgin stock (grid reads Z30 there).
        ("a pattern folder copy without a first hole", build(Some((10.0, 0.0, false)), DEEPS[0], zero, R_PLANE, 2)),
        // A rim sliver only (#9850 review): the 5.9 mm hole at 1 mm deep
        // leaves the disc's centre outside the round but the disc straddles
        // the wall, and the uncut ring over it keeps metal over R. The row
        // fails when the "whole disc outside" reading of the outside proof
        // is loosened to the centre alone.
        ("a rim sliver with uncut material over the disc", build(Some((5.9, 0.0, false)), 1.0, zero, R_PLANE, 1)),
    ];
    let mut wrong = Vec::new();
    for (name, res) in cases {
        match res {
            // The refusal is the R plane law's, by name: the rapid would
            // cross uncut stock.
            Err(e) if e.contains("R plane Z") => println!("limit {name}: refused - {e}"),
            Ok(_) => wrong.push(format!("{name}: posted, but the credit must not reach it")),
            Err(e) => wrong.push(format!("{name}: refused by another law, not the R plane's - {e}")),
        }
    }
    assert!(wrong.is_empty(), "the limits of the credit must stay refused:\n{}", wrong.join("\n"));
}

/// The note about the R plane tells the true floor (#9850's fourth point):
/// a flat-bottom first hole to Z10 ends its full width at its tip, so the
/// floor the credit reads is Z10 - and the dive's R plane stands at Z10.
/// The R plane truly sits on the floor, so the note fires, and it names
/// that floor (Z10.000) - not the stock's top (Z30.000), and not the R
/// plane value alone.
#[test]
fn the_r_plane_note_tells_the_true_floor() {
    let world = build(Some((10.0, 10.0, true)), DEEPS[0], Point2::new(0.0, 0.0), 10.0, 1)
        .expect("the dive posts: the R plane sits on the floor the credit reads");
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Dive1").expect("op")).expect("path");
    let note = tp
        .path
        .notes
        .iter()
        .find(|n| n.starts_with(R_PLANE_ON_HOLE_TOP_NOTE))
        .expect("the R plane sits on the hole top: the note fires");
    assert!(
        note.contains("top Z 10.000"),
        "the note must tell the true floor (Z10.000), not the stock's top (Z30.000): {note}"
    );
}
