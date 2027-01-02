//! #8418: `shaped_rest::judge` skips the solid's flat bottom face at its
//! lowest Z instead of returning `RestUnjudged` for every flat or bull-nose
//! Waterline finish with default `bottom_z`. Downward faces above the
//! lowest Z (real overhangs/undercuts) still return `RestUnjudged`.
//! Provenance: our own closed synthetic boxes.

use super::probe::Cutter;
use super::shaped_rest;
use super::types::{Mode, ToolGeom, VerifyContext, Warning};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Region;
use crate::geometry::{cube, Point3, Triangle};

fn cutter_and_tool(corner_r: f64) -> (Cutter, ToolGeom) {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 17.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 10.0, holder_len: 25.0 };
    let cutter = Cutter {
        radius: 3.0,
        corner_r,
        tip_angle: 0.0,
        flute_len: 17.0,
        shank_radius: 3.0,
        shank_len: 10.0,
        holder_radius: 10.0,
        holder_len: 25.0,
        body: None,
        neck: None,
        undercut: None,
        pilot: None,
        outline: None,
    };
    (cutter, tool)
}

fn perimeter_path(z: f64) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(-3.0, 0.0, z));
    for (x, y) in [(23.0, -3.0), (23.0, 17.0), (-3.0, 17.0), (-3.0, -3.0)] {
        b.push(MoveKind::Feed, Point3::new(x, y, z), Some(1500.0));
    }
    b.finish()
}

fn plate() -> Vec<Triangle> {
    // Closed 20 x 14 x 3 mm plate with a 4 x 3 mm step on top (bottom at Z 0).
    let mut tris = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 14.0, 3.0)).facets.to_vec();
    tris.extend(cube(Point3::new(0.0, 5.0, 3.0), Point3::new(20.0, 9.0, 6.0)).facets.iter().copied());
    tris
}

#[test]
fn flat_and_bull_nose_at_solid_bottom_are_not_unjudged() {
    let model = plate();
    let region = Region::empty();
    let path = perimeter_path(0.0);
    for corner_r in [0.0, 0.5] {
        let (cutter, tool) = cutter_and_tool(corner_r);
        let cx = VerifyContext {
            region: &region,
            model: Some(&model),
            tool: &tool,
            cutter: Some(cutter),
            mode: Mode::Envelope,
            stock_top_z: 6.0,
            clearance_z: 10.0,
            gouge_tol: 0.05,
            z_tol: 1e-6,
            finish_tol: Some(0.05),
            ..Default::default()
        };
        let warns = shaped_rest::judge(&path, &cx, cutter, 0.05, 0.5, 0);
        assert!(
            !warns.iter().any(|w| matches!(w, Warning::RestUnjudged { .. })),
            "corner_r {corner_r}: bottom face must not trigger RestUnjudged: {warns:?}"
        );
    }
}

#[test]
fn downward_overhang_above_bottom_still_returns_unjudged() {
    // Closed base at Z 0..1 plus a raised block with a downward face at Z 2.
    let mut model = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 14.0, 1.0)).facets.to_vec();
    model.extend(cube(Point3::new(5.0, 4.0, 2.0), Point3::new(15.0, 10.0, 4.0)).facets.iter().copied());
    let region = Region::empty();
    let path = perimeter_path(0.0);
    let (cutter, tool) = cutter_and_tool(0.0);
    let cx = VerifyContext {
        region: &region,
        model: Some(&model),
        tool: &tool,
        cutter: Some(cutter),
        mode: Mode::Envelope,
        stock_top_z: 4.0,
        clearance_z: 10.0,
        gouge_tol: 0.05,
        z_tol: 1e-6,
        finish_tol: Some(0.05),
        ..Default::default()
    };
    let warns = shaped_rest::judge(&path, &cx, cutter, 0.05, 2.5, 0);
    assert!(
        warns.iter().any(|w| matches!(w, Warning::RestUnjudged { .. })),
        "overhang above model bottom must still return RestUnjudged: {warns:?}"
    );
}

fn two_level_offset_path(offset: f64) -> Toolpath {
    let lo_x = -3.0 - offset;
    let hi_x = 23.0 + offset;
    let lo_y = -3.0 - offset;
    let hi_y = 17.0 + offset;
    let mut b = PathBuilder::new(Point3::new(lo_x, lo_y, 0.5));
    for z in [0.5, 0.0] {
        b.push(MoveKind::Rapid, Point3::new(lo_x, lo_y, z), None);
        for (x, y) in [(hi_x, lo_y), (hi_x, hi_y), (lo_x, hi_y), (lo_x, lo_y)] {
            b.push(MoveKind::Feed, Point3::new(x, y, z), Some(1500.0));
        }
    }
    b.finish()
}

#[test]
fn wall_rest_is_measured_when_bottom_is_skipped() {
    let model = plate();
    let region = Region::empty();
    let path = two_level_offset_path(1.2);
    for corner_r in [0.0, 0.5] {
        let (cutter, tool) = cutter_and_tool(corner_r);
        let cx = VerifyContext {
            region: &region,
            model: Some(&model),
            tool: &tool,
            cutter: Some(cutter),
            mode: Mode::Envelope,
            stock_top_z: 6.0,
            clearance_z: 10.0,
            gouge_tol: 0.05,
            z_tol: 1e-6,
            finish_tol: Some(0.05),
            ..Default::default()
        };
        let warns = shaped_rest::judge(&path, &cx, cutter, 0.05, 0.5, 0);
        assert!(
            warns.iter().any(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 1.0) && w.blocks_post()),
            "corner_r {corner_r}: 1.2 mm wall rest must emit blocking Envelope warning: {warns:?}"
        );
    }
}
