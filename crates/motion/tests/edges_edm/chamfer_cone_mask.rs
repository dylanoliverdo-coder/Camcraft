//! #5371 motion pin: where the chamfer cone stands on its ride.
//!
//! Gate map (#5371): covers motion::machining2d::chamfer.
//!
//! The app's "Do not touch" law for a 2D Chamfer sweeps a point cone from
//! the CL tip of each move. This pins that the tip is where that cone
//! lies on the chamfer face: the tip rides `(tip offset + width) *
//! tan(angle)` under the top plane, and there the cone is `tip offset +
//! width` wide, so its footprint in the top plane is the chamfer band -
//! from `width` inside the wall to `2 * tip offset + width` outside it -
//! and nothing else. The shape mask (#1768) compares that swept disc with
//! the band.
//! Provenance: original rectangle and numbers; plane geometry of a cone.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{ChamferParams, chamfer};

use crate::common::shape_mask::{CutDepth, MaskSpec, ShapeMask};

const TOP_Z: f64 = 10.0;
const WIDTH: f64 = 1.0;
const CELL: f64 = 0.05;

/// The plate of the app pins: x -30..30, y -20..20.
fn plate() -> Region {
    let pts = [(-30.0, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0)];
    let ring = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("plate loop");
    Region::new(vec![ring]).expect("plate region")
}

fn params(angle_deg: f64, tip_offset: f64) -> ChamferParams {
    ChamferParams {
        width: WIDTH,
        angle_deg,
        minimum_cone_radius: tip_offset,
        clearance_z: 50.0,
        retract_z: None,
        top_z: TOP_Z,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        inside: false,
    }
}

/// The mask of the ride's disc of `diameter` at the tip depth against
/// the chamfer band of the plate, and the directory a failure draws in.
fn band_mask(angle_deg: f64, tip_offset: f64, diameter: f64) -> (ShapeMask, PathBuf) {
    let p = params(angle_deg, tip_offset);
    let path = chamfer(&plate(), &p).expect("chamfer ride");
    let band = plate()
        .offset(2.0 * tip_offset + WIDTH)
        .and_then(|outer| outer.difference(&plate().offset(-WIDTH)?))
        .expect("chamfer band");
    // By hand: the tip stands (tip offset + width) * tan(angle) under the top plane.
    let tip_z = TOP_Z - (tip_offset + WIDTH) * angle_deg.to_radians().tan();
    let dir = crate::common::png::default_diff_dir();
    let spec = MaskSpec {
        name: "chamfer_cone_band",
        expected: &band,
        path: &path,
        tool_diameter: diameter,
        cell: CELL,
        depth: CutDepth::NearZ { z: tip_z, tol: 1e-9 },
        diff_dir: Some(&dir),
    };
    let Ok(mask) = ShapeMask::evaluate(&spec) else { panic!("evaluate the chamfer band") };
    (mask, dir)
}

#[test]
fn the_cone_footprint_in_the_top_plane_is_the_chamfer_band() {
    for (angle_deg, tip_offset) in [(45.0, 0.0), (30.0, 0.0), (45.0, 1.5), (60.0, 0.5)] {
        let (mask, dir) = band_mask(angle_deg, tip_offset, 2.0 * (tip_offset + WIDTH));
        mask.assert_no_overcut();
        // The band's rim cells alone: under 1 mm2 of a band of 400 mm2 or more.
        mask.assert_bounded_leftover(1.0, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_wider_or_a_narrower_cone_does_not_fit_the_band() {
    // The cylinder around a D6 cone (3 mm at the tip) cuts far past the band.
    let (wide, dir) = band_mask(45.0, 0.0, 6.0);
    assert!(catch_unwind(AssertUnwindSafe(|| wide.assert_no_overcut())).is_err());
    let _ = std::fs::remove_dir_all(&dir);
    // A cone 0.5 mm narrower at the top plane leaves a strip of the band.
    let (narrow, dir) = band_mask(45.0, 0.0, 2.0 * WIDTH - 1.0);
    assert!(catch_unwind(AssertUnwindSafe(|| narrow.assert_bounded_leftover(1.0, None))).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
