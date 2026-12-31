//! The parity suite's sampled ball-and-flute law. Provenance: the
//! suite's own fixtures and independent tool geometry.

use std::collections::HashMap;
use std::ops::Range;

use camcraft_app::cl::{angles_to_axis, axis_to_angles, Move, MoveKind};
use camcraft_app::geometry::Point3;

use super::common::rotary_bar::{BAR_R, CELL, R};

/// The law's sample spacing along the centre curve, mm: its union of
/// balls scallops by `H²/(8R)` - 4.2e-6, under the verdict class.
pub(super) const H: f64 = 0.01;
/// The flute above the ball the law sweeps: past the bar's skin the
/// engines agree on air, so the stock's own reach is enough.
const FLUTE: f64 = 2.0 * BAR_R;
/// The march's convergence: the exit bracketed to within this.
const MARCH_EPS: f64 = 1e-7;
/// The march's least step inside the sweep: sphere tracing alone
/// stalls beside a grazing side wall (the distance to ANY boundary
/// vanishes while the ray runs on inside), so a step never shrinks
/// under this - a steel sliver thinner than it is no column's top
/// anyway (`Floor::Sliver`).
const MARCH_MIN: f64 = 1e-3;
/// Steps a march may take before it is called unreadable.
const MARCH_STEPS: usize = 4096;

/// The radial law's samples: (ball centre, pose) along every cutting
/// move at spacing `H`, the pose the letters hold at each.
fn centers(moves: &[Move]) -> Vec<Sample> {
    let mut out = Vec::new();
    let mut held = moves.first().and_then(|m| m.axis).unwrap_or([0.0, 0.0, 1.0]);
    for m in moves {
        let to = m.axis.unwrap_or(held);
        let (la, lb) = (axis_to_angles(held), axis_to_angles(to));
        if m.kind != MoveKind::Rapid {
            let len = ((m.to.x - m.from.x).powi(2) + (m.to.y - m.from.y).powi(2) + (m.to.z - m.from.z).powi(2)).sqrt();
            let dth = ((la[0] - lb[0]).abs() + (la[1] - lb[1]).abs()).to_radians();
            let n = ((len.max(dth * (BAR_R + 2.0 * R)) / H).ceil() as usize).clamp(1, 40_000);
            for k in 0..=n {
                let s = k as f64 / n as f64;
                let l = [la[0] + (lb[0] - la[0]) * s, la[1] + (lb[1] - la[1]) * s, la[2] + (lb[2] - la[2]) * s];
                let a = angles_to_axis(l).unwrap_or([0.0, 0.0, 1.0]);
                let t = Point3::new(m.from.x + (m.to.x - m.from.x) * s, m.from.y + (m.to.y - m.from.y) * s, m.from.z + (m.to.z - m.from.z) * s);
                out.push((Point3::new(t.x + R * a[0], t.y + R * a[1], t.z + R * a[2]), a));
            }
        }
        held = to;
    }
    out
}

type Sample = (Point3, [f64; 3]);

const GRID_CELL: f64 = 2.0;
const GRID_CLEARANCE: f64 = 0.5;

fn grid_cell(coordinate: f64) -> i32 {
    (coordinate / GRID_CELL).floor() as i32
}

/// Each bucket keeps the original sample order, including ties. Runs of
/// consecutive indices keep densely sampled moves compact.
pub(super) struct RadialLaw {
    samples: Vec<Sample>,
    buckets: HashMap<[i32; 3], Vec<Range<usize>>>,
}

impl RadialLaw {
    pub(super) fn new(moves: &[Move]) -> Self {
        Self::from_samples(centers(moves))
    }

    fn from_samples(samples: Vec<Sample>) -> Self {
        let mut buckets = HashMap::<_, Vec<Range<usize>>>::new();
        // Allow rounding in the projected flute extents at a grid plane.
        let padding = GRID_CLEARANCE + 1e-9;
        for (index, (center, axis)) in samples.iter().enumerate() {
            let center = [center.x, center.y, center.z];
            let (mut lo, mut hi) = ([0; 3], [0; 3]);
            for dimension in 0..3 {
                // The flute ends at FLUTE along its axis. Its radius
                // projects by the norm of the other two axis components.
                // This keeps the projection when `direction` rounds to ±1.
                let direction = axis[dimension];
                let end = FLUTE * direction;
                let radius = R * axis[(dimension + 1) % 3].hypot(axis[(dimension + 2) % 3]);
                lo[dimension] = grid_cell(center[dimension] + (-R).min(end.min(0.0) - radius) - padding);
                hi[dimension] = grid_cell(center[dimension] + R.max(end.max(0.0) + radius) + padding);
            }
            for z in lo[2]..=hi[2] {
                for y in lo[1]..=hi[1] {
                    for x in lo[0]..=hi[0] {
                        let runs = buckets.entry([x, y, z]).or_default();
                        match runs.last_mut() {
                            Some(run) if run.end == index => run.end += 1,
                            _ => runs.push(index..index + 1),
                        }
                    }
                }
            }
        }
        Self { samples, buckets }
    }

    pub(super) fn cut(&self, p: Point3) -> (f64, bool) {
        let key = [p.x, p.y, p.z].map(grid_cell);
        if let Some(runs) = self.buckets.get(&key) {
            let nearest = law_cut(runs.iter().flat_map(|run| &self.samples[run.clone()]), p);
            // A sample within this signed distance has to be in the
            // padded box. Farther queries still need the linear oracle
            // for exact standing clearance and the original cutoff.
            if nearest.0 <= GRID_CLEARANCE {
                return nearest;
            }
        }
        law_cut(&self.samples, p)
    }
}

/// Signed distance to the swept tool (ball and flute at every sample),
/// negative where cut, and whether a sphere (not a flute) is nearest.
fn law_cut<'a>(cs: impl IntoIterator<Item = &'a Sample>, p: Point3) -> (f64, bool) {
    let (mut best, mut sphere) = (f64::INFINITY, false);
    for (c, a) in cs {
        let w = [p.x - c.x, p.y - c.y, p.z - c.z];
        let ww = w[0] * w[0] + w[1] * w[1] + w[2] * w[2];
        if ww > (FLUTE + R + 1.0).powi(2) {
            continue;
        }
        let ds = ww.sqrt() - R;
        if ds < best {
            (best, sphere) = (ds, true);
        }
        let t = w[0] * a[0] + w[1] * a[1] + w[2] * a[2];
        let rho = (ww - t * t).max(0.0).sqrt();
        let (dr, dt) = (rho - R, (-t).max(t - FLUTE));
        let d = if dr > 0.0 || dt > 0.0 { dr.max(0.0).hypot(dt.max(0.0)) } else { dr.max(dt) };
        if d < best {
            (best, sphere) = (d, false);
        }
    }
    (best, sphere)
}

/// What the law reads over a column, marched down from its uncut skin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Floor {
    /// The sweep never reaches the skin: the column stands uncut from
    /// above, with this clearance to the nearest sweep.
    Standing(f64),
    /// The top of the steel the sweep leaves, and whether a sphere set it.
    Cut(f64, bool),
    /// The steel under the exit is thinner than a cell: the field's
    /// own `top` climbs to a material cell CENTRE first, so a sliver
    /// holding none is no column's top on either side - not asserted.
    Sliver,
    /// The march ran out of steps: a grazing flank, no verdict.
    Unreadable,
}

/// The law's column top, read the way the field reads its own: down
/// from the skin through the swept union - sphere-traced (inside a
/// union, the deepest member's depth never exceeds the distance to the
/// union's skin, so a step of that depth stays inside), never under
/// `MARCH_MIN` (a grazing side wall stalls the trace while the ray runs
/// on inside: measured 2026-11-06 on Contour at (-3.25, -3.75), the
/// trace halting 0.015 under the cap where the exit stands 0.47 under
/// it) - to the first probe outside, then the exit bisected.
pub(super) fn law_floor(law: &RadialLaw, x: f64, y: f64, skin: f64) -> Floor {
    let at = |z: f64| law.cut(Point3::new(x, y, z));
    let (d0, _) = at(skin);
    if d0 >= 0.0 {
        return Floor::Standing(d0);
    }
    let (mut z_in, mut d_in) = (skin, d0);
    let mut exit = None;
    for _ in 0..MARCH_STEPS {
        let z = z_in + d_in.min(-MARCH_MIN);
        let (d, _) = at(z);
        if d >= 0.0 {
            exit = Some(z);
            break;
        }
        (z_in, d_in) = (z, d);
    }
    let Some(mut z_out) = exit else { return Floor::Unreadable };
    while z_in - z_out > MARCH_EPS {
        let zm = 0.5 * (z_in + z_out);
        if at(zm).0 >= 0.0 {
            z_out = zm;
        } else {
            z_in = zm;
        }
    }
    if at(z_out - 0.5 * CELL).0 <= 0.0 || at(z_out - CELL).0 <= 0.0 {
        return Floor::Sliver;
    }
    Floor::Cut(z_out, at(z_out).1)
}

#[test]
fn indexed_law_cut_matches_the_linear_scan() {
    let mut samples = vec![
        (Point3::new(0.0, 0.0, 0.0), [0.0, 0.0, 1.0]),
        (Point3::new(R, 0.0, 1.0 + R), [0.0, 0.0, 1.0]),
        (Point3::new(-5.75, -1.25, -3.0), [-0.6, 0.0, 0.8]),
        (Point3::new(-5.5, -1.0, -2.75), [-0.8, 0.0, 0.6]),
    ];
    let law = RadialLaw::from_samples(samples.clone());
    for z in -12..=16 {
        for y in -10..=10 {
            for x in -12..=12 {
                let p = Point3::new(f64::from(x), f64::from(y) - 0.25, f64::from(z) + 0.5);
                assert_eq!(law.cut(p), law_cut(&samples, p), "at {p:?}");
            }
        }
    }

    // A flute and a sphere both reach zero, in either sample order.
    let tie = Point3::new(R, 0.0, 1.0);
    assert_eq!(law.cut(tie), (0.0, false));
    samples.swap(0, 1);
    assert_eq!(RadialLaw::from_samples(samples).cut(tie), (0.0, true));

    // Outside the indexed boxes, the original cutoff can still return
    // finite clearance or leave the result at infinity.
    assert_eq!(law.cut(Point3::new(R + 5.0, 0.0, 1.0 + R)), (2.0, true));
    assert_eq!(law.cut(Point3::new(64.0, 64.0, 64.0)), (f64::INFINITY, false));

    // The first flute's padded bound crosses a grid plane only with its projection.
    // The second sample can return at the clearance bound without a linear scan.
    let near_axis_samples = vec![
        (Point3::new(1.09999999, 0.0, 0.0), [1.0, -1e-8, 0.0]),
        (Point3::new(17.5, 2.9, 0.0), [1.0, 0.0, 0.0]),
    ];
    let p = Point3::new(14.0, 2.9, 0.0);
    let expected = law_cut(&near_axis_samples, p);
    assert!(expected.0 < GRID_CLEARANCE);
    assert_eq!(RadialLaw::from_samples(near_axis_samples).cut(p), expected);
}
