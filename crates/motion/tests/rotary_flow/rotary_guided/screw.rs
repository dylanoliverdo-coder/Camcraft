//! The cusp on a steep screw (#6461): the twisted hexagonal bar of
//! the #6462 suite (corner radius 6, 0.24 rad/mm of twist, a lead of
//! about 26 mm), finished at the scallop law's default stepover. The
//! flats twist into saddles that fold concavely across the passes
//! (about 2.4 mm across at mid-flat), so two passes a stepover apart
//! in their ball centres left far more than the cusp on the part
//! between them. Read on the part itself - each point of the model's
//! faces against every walked ball centre, never the kernel's own
//! measure - the rest stays within the cusp the tolerance states.
//!
//! Provenance: our own fixture (an elementary ruled twist, built here
//! after the #6462 suite's `twisted_bar`, finer across each flat);
//! plain point-to-polyline distance. Nothing of vendor binaries.

use camcraft_motion::geometry::{Point3, Triangle};

use super::parts::*;

/// The twist rate, rad/mm: the #6462 suite's screw.
pub(super) const K: f64 = 0.24;
/// The hexagon's corner radius.
pub(super) const CORNER: f64 = 6.0;
/// Half the bar's length.
pub(super) const HALF: f64 = 6.0;

/// The twisted hexagonal bar about world Z: rows every 0.25 mm, each
/// flat cut into 8 strips (a coarser mesh folds each warped quad
/// along its diagonal, a crease no ball spacing can follow).
pub(super) fn twisted_hex() -> Vec<Triangle> {
    let (n, w) = (48usize, 8usize);
    let s_of = |i: usize| -HALF + 2.0 * HALF * i as f64 / n as f64;
    let p = |i: usize, j: usize| {
        let (k, u, s) = ((j / w) % 6, (j % w) as f64 / w as f64, s_of(i));
        let th = K * s + TAU * k as f64 / 6.0;
        let (a, b) = (gp(CORNER, th, s), gp(CORNER, th + TAU / 6.0, s));
        p3(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u, s)
    };
    let mut f = Vec::new();
    for i in 0..n {
        for j in 0..6 * w {
            let (a, b, c, d) = (p(i, j), p(i, j + 1), p(i + 1, j + 1), p(i + 1, j));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    let (lo, hi) = (p3(0.0, 0.0, -HALF), p3(0.0, 0.0, HALF));
    for j in 0..6 * w {
        f.push(Triangle::new(lo, p(0, j + 1), p(0, j)));
        f.push(Triangle::new(hi, p(n, j), p(n, j + 1)));
    }
    f
}

/// Points of the side faces wholly within stations `lo..hi`: a
/// barycentric lattice of each facet, so every point is on the model.
pub(super) fn skin(facets: &[Triangle], lo: f64, hi: f64) -> Vec<Point3> {
    let m = 4;
    let mut out = Vec::new();
    let side = |t: &&Triangle| [t.a, t.b, t.c].iter().all(|q| q.z >= lo && q.z <= hi && q.x.hypot(q.y) > 1.0);
    for t in facets.iter().filter(side) {
        for i in 0..=m {
            for j in 0..=m - i {
                let (u, v) = (i as f64 / m as f64, j as f64 / m as f64);
                let w = 1.0 - u - v;
                out.push(p3(
                    t.a.x * w + t.b.x * u + t.c.x * v,
                    t.a.y * w + t.b.y * u + t.c.y * v,
                    t.a.z * w + t.b.z * u + t.c.z * v,
                ));
            }
        }
    }
    out
}

#[test]
fn the_steep_screw_keeps_the_cusp_on_its_twisted_flanks() {
    let facets = twisted_hex();
    // A 4 mm ball: the saddles' fold across the passes (about 2.4 mm
    // at mid-flat) takes it, so every point of the flanks can be
    // finished. The stepover is the scallop law's default for the
    // 0.05 mm tolerance (0.894 mm).
    let (tool, r, tol) = (ball(4.0), 2.0, 0.05);
    // The guide is corner 0's helix, on the model.
    let guide = curve(CORNER, |v| K * v, -HALF, HALF, 200);
    let path = plan(&[guide], &facets, &params(&tool, None)).expect("the screw plans");
    no_swept_gouge(&path, &facets, r);
    // The fold takes this ball: no fold is named.
    assert!(!says(&path, "folds concavely"), "{:?}", path.notes);
    // The middle stations (screw-symmetric, so any window reads every
    // flank): at the bar's ends the balls hang off the end planes.
    let (lo, hi) = (-1.5, 1.5);
    let near: Vec<Vec<Point3>> = runs(&path, r)
        .iter()
        .map(|run| run.iter().copied().filter(|c| c.z > lo - 2.0 * r && c.z < hi + 2.0 * r).collect())
        .collect();
    let pts = skin(&facets, lo, hi);
    assert!(pts.len() > 3000, "the pin read only {} points", pts.len());
    let (mut worst, mut at) = (0.0f64, Point3::ZERO);
    for &q in &pts {
        let d = near.iter().filter(|run| run.len() > 1).map(|run| nearest(q, run)).fold(f64::INFINITY, f64::min) - r;
        if d > worst {
            (worst, at) = (d, q);
        }
    }
    // The cusp, plus the tolerance for what stands between the grid
    // stations the spacing is read at (the chord walk, the push-out's
    // margin): read 0.250 mm before #6461's ridge read, 0.082 after.
    assert!(worst <= tol + tol, "the part stands {worst:.3} mm outside every ball at {at:?} ({} passes)", near.len());
}

/// The radius the fold note names as the largest ball that fits.
fn fits(note: &str) -> f64 {
    let at = note.find("radius at most ").expect("the note names the ball that fits") + "radius at most ".len();
    note[at..].split(' ').next().and_then(|w| w.parse().ok()).expect("a number")
}

#[test]
fn a_ball_wider_than_the_screws_fold_is_named_in_the_notes() {
    // The 6 mm ball (the #6462 suite's BN-0600) is wider than the
    // saddles' fold: it rests on both sides of it at any spacing, and
    // the floor between stays. The program still plans (it is proved;
    // the rest is the post's verify to refuse), and the notes say why:
    // where, the fold's radius, the rest, and the ball that fits.
    let facets = twisted_hex();
    let tool = ball(6.0);
    let guide = curve(CORNER, |v| K * v, -HALF, HALF, 200);
    let path = plan(&[guide], &facets, &params(&tool, None)).expect("the screw plans");
    let note = path.notes.iter().find(|n| n.contains("folds concavely")).cloned();
    let note = note.unwrap_or_else(|| panic!("no fold named: {:?}", path.notes));
    assert!(note.contains("tighter than the 3.000 mm ball radius"), "{note}");
    // The saddle's fold across the passes is about 2.4 mm at mid-flat.
    let r = fits(&note);
    assert!((1.5..3.0).contains(&r), "{note}");
    assert!(note.contains("of rest stays on the fold's floor"), "{note}");
}
