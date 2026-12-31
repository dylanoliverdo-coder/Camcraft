//! #8584 review regressions:
//! - A later straight plunge below a skipped short open run near its remaining
//!   stock refuses by name instead of plunging through the uncut stock.
//! - Blend keeps its raster passes when every ring run in the window is skipped.
//! - Small nonzero ramp angles never format as `0.0 deg`.
//!
//! Gate map: covers camcraft_motion::finishing3d (rings, rings_ramp).
//! Provenance: synthetic stepped prism and drafted block matching PR #8641 review.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::finishing3d::{
    Finish3DParams, FinishPattern, blend, center_cut_guard_shaped, morph, waterline,
};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::plunge_law::Solid;

use crate::ramp_outer_wall_entry::{prism, ramp_params};

fn drafted_block(deg: f64, w: f64, h: f64) -> Vec<Triangle> {
    let draft = h * deg.to_radians().tan();
    let bot = w * 0.5;
    let top = bot + draft;
    let p3 = Point3::new;
    let v = [
        p3(-bot, -bot, 0.0), p3(bot, -bot, 0.0), p3(bot, bot, 0.0), p3(-bot, bot, 0.0),
        p3(-top, -top, h), p3(top, -top, h), p3(top, top, h), p3(-top, top, h),
    ];
    let q = |a: usize, b: usize, c: usize, d: usize| {
        [Triangle::new(v[a], v[b], v[c]), Triangle::new(v[a], v[c], v[d])]
    };
    let mut facets = Vec::new();
    facets.extend(q(0, 3, 2, 1));
    facets.extend(q(4, 5, 6, 7));
    facets.extend(q(0, 1, 5, 4));
    facets.extend(q(1, 2, 6, 5));
    facets.extend(q(2, 3, 7, 6));
    facets.extend(q(3, 0, 4, 7));
    facets
}

fn waterline_params(top: f64, bottom: f64, ramp_angle: f64) -> Finish3DParams {
    let mut p = ramp_params(top, bottom);
    p.pattern = FinishPattern::Waterline;
    p.tool_diameter = 4.0;
    p.tolerance = 0.03;
    p.clearance_z = 20.0;
    p.retract_z = Some(15.0);
    p.ramp_angle = ramp_angle;
    p.stepover = Some(0.5);
    p
}

#[test]
fn stepped_prism_plunge_below_skipped_short_run_is_refused() {
    let facets = prism(
        &[
            (0.0, 0.0),
            (18.0, 0.0),
            (18.0, 1.0),
            (12.0, 1.0),
            (12.01, 7.0),
            (6.0, 7.0),
            (6.0, 10.0),
            (0.0, 10.0),
        ],
        10.0,
    );
    let p = waterline_params(4.0, 0.0, 1.0);
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| waterline(&facets, cfg),
    )
    .expect_err("straight plunge below skipped short run must be refused");
    let msg = err.to_string();
    assert!(
        msg.contains("ramp entry at z") && msg.contains("refused") && msg.contains("skipped short open run"),
        "expected skipped-run plunge refusal, got: {msg}"
    );
}

#[test]
fn blend_keeps_raster_passes_when_every_ring_run_is_skipped() {
    // Drafted block in [5.5, 5.6] at ramp_angle = 1.0 deg has every open ring
    // run skipped (any == false, matching all_skipped_short_runs_refuse_with_lap_cap_reason),
    // while a separate shallow ramp sheet lets Blend's raster pass emit
    // non-rapid moves without introducing any steep ring run.
    let mut facets = drafted_block(0.1, 20.0, 10.0);
    let (a, b, c, d) = (
        Point3::new(30.0, -5.0, 5.50),
        Point3::new(40.0, -5.0, 5.60),
        Point3::new(40.0, 5.0, 5.60),
        Point3::new(30.0, 5.0, 5.50),
    );
    facets.push(Triangle::new(a, b, c));
    facets.push(Triangle::new(a, c, d));
    let mut p = waterline_params(5.6, 5.5, 1.0);
    p.pattern = FinishPattern::Blend;
    let path = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| blend(&facets, cfg),
    )
    .expect("Blend with raster moves must generate when every ring run is skipped");
    assert!(
        path.moves.iter().any(|m| m.kind != MoveKind::Rapid),
        "Blend must keep its non-rapid raster moves"
    );
    assert!(
        path.lost.iter().any(|n| n.contains("short open ring runs skipped")),
        "expected skipped-short lost note; got {:?}",
        path.lost
    );
}

#[test]
fn small_nonzero_ramp_angle_is_not_formatted_as_zero() {
    let facets = drafted_block(0.1, 20.0, 10.0);
    let p = waterline_params(5.6, 5.5, 0.02);
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| waterline(&facets, cfg),
    )
    .expect_err("all-skipped range at 0.02 deg must refuse");
    let msg = err.to_string();
    assert!(
        msg.contains("ramp angle 0.02 deg") && !msg.contains("ramp angle 0.0 deg"),
        "expected 0.02 deg (not 0.0 deg) in refusal: {msg}"
    );
}

#[test]
fn morph_refuses_loft_pass_after_skipped_short_open_ring_run() {
    let facets = prism(
        &[
            (0.0, 0.0),
            (18.0, 0.0),
            (18.0, 1.0),
            (12.0, 1.0),
            (12.01, 7.0),
            (6.0, 7.0),
            (6.0, 10.0),
            (0.0, 10.0),
        ],
        10.0,
    );
    let mut p = waterline_params(10.0, 0.0, 0.5);
    p.pattern = FinishPattern::Morph;
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| morph(&facets, cfg),
    )
    .expect_err("Morph loft pass after a skipped short open ring run must refuse");
    let msg = err.to_string();
    assert!(
        msg.contains("ramp entry at z") && msg.contains("refused") && msg.contains("skipped short open"),
        "expected morph loft/skip refusal, got: {msg}"
    );
}
