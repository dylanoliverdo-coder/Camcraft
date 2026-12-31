//! The buried-station laws (#6600): on a TWISTED part the guides'
//! blend can carry a radius that stands deep inside the solid - the
//! two end profiles agree at an azimuth that a lobe turns across in
//! between. The unsigned facet distance read such a buried centre as
//! clear when it stood more than a ball radius inside; the next
//! station a hair along was pushed out through the lobe, and the
//! chord between the two cut the whole lobe - refused at the depth
//! cap as "use a smaller ball". What "right" means here:
//!
//! - the band machines with the ball the user picked;
//! - every cut station's ball keeps its radius off the part (the sim's
//!   own exact distance law, `no_gouge`), and every move's swept ball
//!   does too (`no_swept_gouge`);
//! - no cut station is buried: each stands at or above the radial
//!   drop's own touch at its azimuth and axial station - the drop is
//!   the outermost touch on the radial, so a centre below it is inside
//!   the solid or under a lobe.
//!
//! Provenance: our own fixture (a three-lobed bar turned a third of a
//! turn along its length) and the sim's own exact distance law; nothing
//! of vendor binaries.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::radial_drop::RadialDrop;
use camcraft_motion::multiaxis::{rotary_flow, AxisControl};

use crate::fixture::*;

/// The bar's length along the stated axis (world Z).
const LEN: f64 = 40.0;

/// A three-lobed bar along world Z, twisted a third of a turn over its
/// length: the section `rho = 10 + 2 cos 3(theta - phi(z))` turned by
/// `phi = (TAU / 3) z / LEN`, so its two end profiles stand in phase.
/// A closed solid: the side wall's facets face out, and a fan closes
/// each end. Returns the facets and the two end profiles (closed loops
/// of mesh vertices on the model) - the guides.
pub(crate) fn twisted_lobes() -> (Vec<Triangle>, Vec<Point3>, Vec<Point3>) {
    const NT: usize = 60;
    const NZ: usize = 20;
    let at = |i: usize, j: usize| -> Point3 {
        let z = LEN * j as f64 / NZ as f64;
        let th = TAU * i as f64 / NT as f64;
        let phi = (TAU / 3.0) * z / LEN;
        gp(10.0 + 2.0 * (3.0 * (th - phi)).cos(), th, z)
    };
    let mut f = Vec::new();
    for j in 0..NZ {
        for i in 0..NT {
            let (a, b) = (at(i, j), at((i + 1) % NT, j));
            let (c, d) = (at((i + 1) % NT, j + 1), at(i, j + 1));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    for i in 0..NT {
        f.push(Triangle::new(p3(0.0, 0.0, 0.0), at((i + 1) % NT, 0), at(i, 0)));
        f.push(Triangle::new(p3(0.0, 0.0, LEN), at(i, NZ), at((i + 1) % NT, NZ)));
    }
    let ring = |j: usize| (0..=NT).map(|i| at(i % NT, j)).collect::<Vec<_>>();
    (f, ring(0), ring(NZ))
}

#[test]
fn a_blend_buried_in_a_twisted_lobe_is_pushed_out_not_refused() {
    // Red on main 035dd9b73: "a flow chord sweeps the ball 0.0000 mm
    // off the part ... use a smaller ball".
    let (facets, a, b) = twisted_lobes();
    let tool = ball(3.0);
    let r = 1.5;
    let mut q = params(&tool, None);
    q.clearance = 20.0;
    let path = rotary_flow(&[a, b], &facets, &stated_axis(), &q, &AxisControl::default())
        .unwrap_or_else(|e| panic!("the twisted band machines with a 3 mm ball: {e}"));
    no_gouge(&path, &facets, r);
    no_swept_gouge(&path, &facets, r);
    let drop = RadialDrop::new(&facets, &stated_axis(), r).unwrap();
    let mut cut = 0;
    for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let c = center_of(m, r).expect("a cut station poses");
        let (_, rad) = cyl(c);
        if rad > q.clearance - 2.0 {
            continue; // a hop cylinder, not a cut
        }
        let az = c.dot(drop.radial(0.5 * std::f64::consts::PI)).atan2(c.dot(drop.radial(0.0)));
        if let Some(touch) = drop.centre_radius(c.z, az) {
            assert!(rad >= touch - 1e-6, "a centre at {c:?} is buried below the {touch} mm touch");
        }
        cut += 1;
    }
    assert!(cut > 100, "only {cut} cut stations");
}
