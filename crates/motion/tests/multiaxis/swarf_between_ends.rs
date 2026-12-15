//! #6232 pinning test: a posed swarf cut keeps its flute column in air to
//! the plan's tolerance BETWEEN its two move ends, not only at them. The
//! blade is the #6021 blade (`swarf_ruled_flank`) with its top turned
//! 170 deg - the #6052 review probe, where a feed that turned 24 deg stood
//! its flank 0.305 mm in the part at its midpoint (R2, tol 0.05) and
//! 0.260 mm (R3, tol 0.01). Each case posts with every move in the
//! tolerance, or refuses by name; never a silent flank in the part.
//!
//! The read between the ends models the control as the stamp does: the
//! tip moves on the straight line between the two stated tips, and the
//! axis turns on the great circle between the two stated poses at a
//! uniform rate (slerp; its midpoint is the normalized mean of the review
//! probe).
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (stamp_between's
//! sweep proof, stamp's halving of a station).
//! Lane shape (M4.4): all tests here run in seconds in release; the debug
//! run reads every posed move at a few points only.
//!
//! Provenance: our own fixture and sweep (issues #6021, #6232); no vendor
//! material consulted.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::geometry::Triangle;
use camcraft_motion::machining2d::GenError;
use camcraft_motion::multiaxis::{swarf5d, AxisControl};

use super::ruling::STACK;
use super::swarf_refused::{posted_or_refused, BETWEEN};
use super::swarf_ruled_flank::{mesh_dist, params, twisted_blade};

type V = [f64; 3];

fn slerp(a: V, b: V, t: f64) -> V {
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    let th = d.acos();
    if th < 1e-9 {
        return a;
    }
    let (wa, wb) = (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin());
    [wa * a[0] + wb * b[0], wa * a[1] + wb * b[1], wa * a[2] + wb * b[2]]
}

fn vertical(a: V) -> bool {
    a[0].abs() < 1e-9 && a[1].abs() < 1e-9 && a[2] > 0.0
}

/// The deepest point of the flute column from ball centre `c` along `a`
/// (until 40 mm up): coarse every 0.5 mm, swept every 0.05 mm where the
/// coarse read comes within a quarter millimetre of the floor
/// (1-Lipschitz distance).
fn column_low(c: V, a: V, floor: f64, facets: &[Triangle]) -> f64 {
    let at = |s: f64| {
        let q = [c[0] + a[0] * s, c[1] + a[1] * s, c[2] + a[2] * s];
        let g = |x: f64, lo: f64, hi: f64| (lo - x).max(0.0).max(x - hi);
        let (gx, gy, gz) = (g(q[0], -12.5, 12.5), g(q[1], -12.5, 12.5), g(q[2], 10.0, 22.0));
        let gap = (gx * gx + gy * gy + gz * gz).sqrt();
        if gap >= floor + 1.0 { gap } else { mesh_dist(q, facets) }
    };
    let mut low = f64::INFINITY;
    for k in 0..=80 {
        let s0 = k as f64 * 0.5;
        let d0 = at(s0);
        low = low.min(d0);
        if d0 >= floor + 0.25 + 1e-9 {
            continue;
        }
        for j in -5i32..=5 {
            let s = s0 + j as f64 * 0.05;
            if s >= 0.0 && j != 0 {
                low = low.min(at(s));
            }
        }
    }
    low
}

/// One case: the blade at `twist`, ball radius `r`, tolerance `tol`.
/// Returns the refusal text (None when the path posts) and the read of
/// the posted path - or of the refused one, from the refusal's ghost:
/// the count of reads between move ends, the worst depth past the
/// tolerance (zero when every read is in it) and where it stands.
fn between_ends(twist: f64, r: f64, tol: f64) -> (Option<String>, usize, f64, String) {
    let facets = twisted_blade(twist);
    let mut p = params();
    p.tool_diameter = 2.0 * r;
    p.tolerance = tol;
    let got = swarf5d(&facets, &p, &AxisControl::default(), &STACK);
    let said = match &got {
        Ok(_) => None,
        Err(GenError::Invalid(m) | GenError::Ghosted { msg: m, .. }) => Some(m.clone()),
        Err(e) => panic!("the refusal is a named Invalid, got {e:?}"),
    };
    let path = match (got, &said) {
        (Err(GenError::Invalid(_)), Some(m)) => panic!("refused with no path to read: {m}"),
        (got, _) => posted_or_refused(got),
    };
    let floor = r - tol;
    let mut held: V = [0.0, 0.0, 1.0];
    let (mut read, mut worst, mut at) = (0usize, 0.0f64, String::new());
    for (i, m) in path.moves.iter().enumerate() {
        let a1 = m.axis.unwrap_or(held);
        let a0 = held;
        held = a1;
        if m.kind == MoveKind::Rapid || (vertical(a0) && vertical(a1)) {
            continue;
        }
        let turn = (a0[0] * a1[0] + a0[1] * a1[1] + a0[2] * a1[2]).clamp(-1.0, 1.0).acos().to_degrees();
        // Interior reads: three at least, one for each 2 deg of turn.
        let n = 4usize.max((turn / 2.0).ceil() as usize + 1);
        for j in 1..n {
            let t = j as f64 / n as f64;
            let a = slerp(a0, a1, t);
            let tip = [
                m.from.x + (m.to.x - m.from.x) * t,
                m.from.y + (m.to.y - m.from.y) * t,
                m.from.z + (m.to.z - m.from.z) * t,
            ];
            let c = [tip[0] + a[0] * r, tip[1] + a[1] * r, tip[2] + a[2] * r];
            let d = column_low(c, a, floor, &facets);
            read += 1;
            if floor - d > worst {
                worst = floor - d;
                at = format!(
                    "move {i} ({:?}, {:.3} {:.3} {:.3} to {:.3} {:.3} {:.3}, turn {turn:.1} deg, t {t:.2}): {:.4} mm in",
                    m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z, r - d
                );
            }
        }
    }
    (said, read, worst, at)
}

fn check(twist: f64, r: f64, tol: f64) {
    let (said, read, worst, at) = between_ends(twist, r, tol);
    eprintln!(
        "#6232 reading: twist {twist}, R{r}, tol {tol}: {}; {read} reads between move ends, worst past tol {worst:.4} mm {at}",
        said.as_deref().unwrap_or("posted")
    );
    assert!(read >= 1000, "only {read} reads between move ends - the path lost its posed cuts");
    match said {
        // A posted path: every read between move ends holds the
        // tolerance. The test's own read samples the column every 0.05
        // mm, so it can only miss depth, never invent it; half a micron
        // of slack for float dust.
        None => assert!(worst <= 5e-4, "twist {twist}, R{r}, tol {tol}: the flank stands past the tolerance between two move ends: {at}"),
        // A refused path: the refusal names the swept flank proof, and
        // the path it refused does stand its flank past the tolerance
        // between two move ends (the review probe's 0.3 mm) - the
        // refusal is the truth, not an over-refusal.
        Some(m) => {
            assert!(m.contains(BETWEEN), "a refusal names the between-ends sweep proof, got: {m}");
            assert!(worst > 0.05, "refused, yet the refused path reads only {worst:.4} mm past the tolerance: {m}");
        }
    }
}

#[test]
fn the_170_deg_blade_keeps_the_flank_in_tolerance_between_move_ends_r2() {
    check(170.0, 2.0, 0.05);
}

#[test]
fn the_170_deg_blade_keeps_the_flank_in_tolerance_between_move_ends_r3_fine() {
    check(170.0, 3.0, 0.01);
}
