//! #6021 pinning test: every posed swarf cut on a twisted blade has its
//! flute column in air to the plan's tolerance at the end of its move, and
//! the call refuses the blade for no other reason than #6232's swept
//! flank between move ends. The blade (a 24 x 6 mm rectangle at Z10 and the same rectangle
//! turned 150 deg about Z at Z22, four bilinear sides and a flat cap,
//! facets of about 1.5 mm) is twisted, not developable, yet the field
//! analysis reads some of its facets as ruled: the ruled pose there must
//! be proved like every other pose, never stated as "surface truth".
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (stamp_pose's
//! ruled pose, stamp_link's flank proof, stamp_flank).
//! Lane shape (M4.4): all tests here run in seconds.
//!
//! Provenance: our own fixture and sweep (issue #6021); no vendor
//! material consulted.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::finishing3d::{Finish3DParams, FinishPattern};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{swarf5d, AxisControl};

use super::ruling::STACK;
use super::swarf_refused::posted_or_refused;

const R: f64 = 3.0;
const TOL: f64 = 0.05;
/// The fine sweep step of the column (mm).
const FINE: f64 = 0.05;

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn lerp(a: V, b: V, t: f64) -> V {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn v(p: Point3) -> V {
    [p.x, p.y, p.z]
}
fn p(a: V) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

/// The twisted blade of the issue: 640 side facets and 128 cap facets.
fn blade() -> Vec<Triangle> {
    twisted_blade(150.0)
}

/// The same blade with its top turned `twist` deg about Z (#6232 reads
/// the 170 deg blade of the #6052 review probe).
pub(crate) fn twisted_blade(twist: f64) -> Vec<Triangle> {
    let (c, s) = (twist.to_radians().cos(), twist.to_radians().sin());
    let b: [V; 4] = [[-12.0, -3.0, 10.0], [12.0, -3.0, 10.0], [12.0, 3.0, 10.0], [-12.0, 3.0, 10.0]];
    let t: Vec<V> = b.iter().map(|q| [c * q[0] - s * q[1], s * q[0] + c * q[1], 22.0]).collect();
    let mut f = Vec::new();
    let mut quad = |g: &dyn Fn(f64, f64) -> V, nu: usize, nv: usize| {
        for i in 0..nu {
            for j in 0..nv {
                let at = |a: usize, b: usize| p(g(a as f64 / nu as f64, b as f64 / nv as f64));
                let (q0, q1, q2, q3) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                f.push(Triangle::new(q0, q1, q2));
                f.push(Triangle::new(q0, q2, q3));
            }
        }
    };
    for k in 0..4 {
        let (b0, b1, t0, t1) = (b[k], b[(k + 1) % 4], t[k], t[(k + 1) % 4]);
        let nu = if k % 2 == 0 { 16 } else { 4 };
        quad(&|u, w| lerp(lerp(b0, b1, u), lerp(t0, t1, u), w), nu, 8);
    }
    quad(&|u, w| lerp(lerp(t[0], t[1], u), lerp(t[3], t[2], u), w), 16, 4);
    f
}

pub(crate) fn params() -> Finish3DParams {
    Finish3DParams {
        gap_link: camcraft_motion::finishing3d::GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: 30.0,
        retract_z: None,
        top_z: 22.0,
        bottom_z: 10.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// The distance from `q` to triangle `t` (closest point by regions).
fn tri_dist(q: V, t: &Triangle) -> f64 {
    let (a, b, c) = (v(t.a), v(t.b), v(t.c));
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(q, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let near = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(q, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        let cp = sub(q, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            lerp(a, b, d1 / (d1 - d3))
        } else if d6 >= 0.0 && d5 <= d6 {
            c
        } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            lerp(a, c, d2 / (d2 - d6))
        } else if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
            lerp(b, c, (d4 - d3) / ((d4 - d3) + (d5 - d6)))
        } else {
            let den = 1.0 / (va + vb + vc);
            let (sv, sw) = (vb * den, vc * den);
            [a[0] + ab[0] * sv + ac[0] * sw, a[1] + ab[1] * sv + ac[1] * sw, a[2] + ab[2] * sv + ac[2] * sw]
        }
    };
    dot(sub(q, near), sub(q, near)).sqrt()
}

pub(crate) fn mesh_dist(q: V, facets: &[Triangle]) -> f64 {
    facets.iter().map(|t| tri_dist(q, t)).fold(f64::INFINITY, f64::min)
}

/// The deepest point of the flute column from ball centre `c` along
/// `a` (until 40 mm up, well past the blade): the smallest distance
/// to the mesh and the height where it stands. Coarse samples every
/// 0.5 mm; a half interval is swept every [`FINE`] unless its coarse
/// sample alone proves it (1-Lipschitz distance, 0.25 mm reach).
fn column_low(c: V, a: V, facets: &[Triangle]) -> (f64, f64) {
    let floor = R - TOL;
    // The blade's box (|x|, |y| <= 12.37, z in 10..22): a point farther
    // from it than the floor needs no facet test (the gap is a lower
    // bound of the distance).
    let at = |s: f64| {
        let q = [c[0] + a[0] * s, c[1] + a[1] * s, c[2] + a[2] * s];
        let g = |x: f64, lo: f64, hi: f64| (lo - x).max(0.0).max(x - hi);
        let (gx, gy, gz) = (g(q[0], -12.5, 12.5), g(q[1], -12.5, 12.5), g(q[2], 10.0, 22.0));
        let gap = (gx * gx + gy * gy + gz * gz).sqrt();
        if gap >= floor + 1.0 {
            gap
        } else {
            mesh_dist(q, facets)
        }
    };
    let mut low = (f64::INFINITY, 0.0);
    for k in 0..=80 {
        let s0 = k as f64 * 0.5;
        let d0 = at(s0);
        low = if d0 < low.0 { (d0, s0) } else { low };
        if d0 >= floor + 0.25 + 1e-9 {
            continue;
        }
        for j in -5i32..=5 {
            let s = s0 + j as f64 * FINE;
            if s >= 0.0 && j != 0 {
                let d = at(s);
                low = if d < low.0 { (d, s) } else { low };
            }
        }
    }
    low
}

#[test]
fn every_posed_swarf_cut_on_a_twisted_blade_is_clear() {
    let facets = blade();
    assert_eq!(facets.len(), 768);
    // This blade posted a path at #6021 (3646 posed cuts). #6232's swept
    // flank guard refuses it by name: its plunges onto the twisted flank
    // under a lying pose stand the flute up to 2.5 mm in the part between
    // their two proved ends. The move-end law is read on the path it
    // refused (the refusal's ghost); any other refusal fails here.
    let path = posted_or_refused(swarf5d(&facets, &params(), &AxisControl::default(), &STACK));
    let mut bad = Vec::new();
    let mut worst = (f64::INFINITY, 0usize, 0.0);
    let mut posed = 0usize;
    for (i, m) in path.moves.iter().enumerate() {
        let Some(a) = m.axis.filter(|_| m.kind != MoveKind::Rapid) else { continue };
        posed += 1;
        let tip = v(m.to);
        let c = [tip[0] + a[0] * R, tip[1] + a[1] * R, tip[2] + a[2] * R];
        let (d, s) = column_low(c, a, &facets);
        if d < worst.0 {
            worst = (d, i, s);
        }
        if d < R - TOL - 1e-6 {
            bad.push((i, m.kind, a, R - d, s));
        }
    }
    eprintln!(
        "#6021 reading: {} moves, {posed} posed cuts, {} over the tolerance, worst {:.4} mm in at move {} ({:.2} mm up), notes {:?}",
        path.moves.len(),
        bad.len(),
        R - worst.0,
        worst.1,
        worst.2,
        path.notes
    );
    // A lower bound, so that a change that drops most poses does not pass.
    assert!(posed >= 1000, "only {posed} posed swarf cuts on the blade (3646 at #6021)");
    assert!(bad.is_empty(), "posed swarf cuts with the flank in the part past {TOL} mm: {:?}", &bad[..bad.len().min(10)]);
}
