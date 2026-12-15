//! The fold read of Rotary Guided (#6461): ground that folds concavely
//! across the passes tighter than the ball, named in the notes.
//!
//! The ridge read (`rotary_guided_ridge`) closes the passes up where
//! the ground folds concavely across them. Where the fold is tighter
//! than the ball (a 6 mm ball on the steep screw's 2.4 mm saddles) no
//! spacing finishes it: the ball rests on both sides of the fold and
//! the floor between stays. So after the family is planned, each
//! neighbouring pair is read on the part at every grid station: the
//! part between the two balls' contacts is sampled (the part point
//! nearest each point of the contacts' chord), and the rest the nearer
//! ball leaves there is measured. Where it stands past what the
//! stepover promises on flat ground plus the tolerance, and the part
//! through the two contacts and the deepest sample bends on a circle
//! narrower than the ball, the fold is named: where, its radius, the
//! rest, and the largest ball that fits.
//!
//! A note, not a refusal: the program is proved (no gouge), and rest
//! is the finish verdict's to judge (the post's verify refuses a rest
//! past the tolerance) and rest machining's to remove. The note says
//! why, so the refusal at the post is never unexplained.
//!
//! Provenance: two-sphere scallop geometry and a circle through three
//! points, both elementary; our own composition. No vendor material
//! consulted.

use crate::geometry::Point3;

use super::rotary_flow_frame::cyl_of;
use super::rotary_guided_family::{Family, Field};
use super::rotary_guided_ridge::{foot, lerp, nearest};
use super::rotary_guided_twist::KIND;

/// The samples across the part between two contacts.
const SAMPLES: usize = 8;

/// What the fold read found: the stations and azimuths it spans (mm,
/// radians), its smallest radius, and its largest rest.
struct Fold {
    v: (f64, f64),
    th: (f64, f64),
    radius: f64,
    rest: f64,
}

/// The radius of the circle through `a`, `b` and `c` (infinite when
/// they stand in a line).
fn circle(a: Point3, b: Point3, c: Point3) -> f64 {
    let (u, w, x) = (b - a, c - b, a - c);
    let (lu, lw, lx) = (u.dot(u).sqrt(), w.dot(w).sqrt(), x.dot(x).sqrt());
    let cr = Point3::new(u.y * x.z - u.z * x.y, u.z * x.x - u.x * x.z, u.x * x.y - u.y * x.x);
    let area2 = cr.dot(cr).sqrt();
    if area2 <= 1e-12 * lu * lx { f64::INFINITY } else { lu * lw * lx / (2.0 * area2) }
}

/// The note naming the fold the family cannot finish, if any. `step`
/// is the stepover, `tol` the tolerance. `closed`: the family closes
/// round the turn, so the last pass neighbours the first; an angular
/// band's (#6466) last and first passes stand across the uncut sector
/// and are not read as a pair.
pub(super) fn fold_note(f: &Field<'_>, fam: &Family, step: f64, tol: f64, closed: bool) -> Option<String> {
    let level = f.r + f.margin;
    // What the stepover leaves on flat ground, past the ball.
    let promise = (level * level + 0.25 * step * step).sqrt() - f.r + tol;
    let n = fam.rows.len();
    let pairs = if closed { n } else { n.saturating_sub(1) };
    let mut out: Option<Fold> = None;
    for k in 0..pairs {
        let (a, b) = (&fam.rows[k], &fam.rows[(k + 1) % n]);
        for (j, c) in a.iter().enumerate() {
            let Some(c) = *c else { continue };
            let Some(o) = foot(f, b, j, c) else { continue };
            let (Some(tc), Some(to)) = (nearest(f, c), nearest(f, o)) else { continue };
            let (mut deep, mut worst) = (0.0f64, None);
            for i in 1..SAMPLES {
                let Some(s) = nearest(f, lerp(tc, to, i as f64 / SAMPLES as f64)) else { continue };
                let rest = (s - c).dot(s - c).min((s - o).dot(s - o)).sqrt() - f.r;
                if rest > deep {
                    (deep, worst) = (rest, Some(s));
                }
            }
            let Some(s) = worst else { continue };
            // A concave fold: the deepest sample stands on the far side
            // of the contacts' chord from the balls.
            let mid = lerp(tc, to, 0.5);
            let up = lerp(c, o, 0.5) - mid;
            if deep <= promise || (s - mid).dot(up) >= 0.0 {
                continue;
            }
            let radius = circle(tc, s, to);
            if radius >= f.r {
                continue;
            }
            let (v, th, _) = cyl_of(f.ax, f.basis, s);
            out = Some(match out {
                None => Fold { v: (v, v), th: (th, th), radius, rest: deep },
                Some(g) => Fold {
                    v: (g.v.0.min(v), g.v.1.max(v)),
                    th: (g.th.0.min(th), g.th.1.max(th)),
                    radius: g.radius.min(radius),
                    rest: g.rest.max(deep),
                },
            });
        }
    }
    let g = out?;
    Some(format!(
        "{KIND}: the ground folds concavely across the passes tighter than the {:.3} mm ball \
         radius between axial stations {:.3} and {:.3} mm (azimuth {:.1} to {:.1} degrees) - \
         its tightest fold has a {:.3} mm radius, and no spacing finishes it: up to {:.3} mm of \
         rest stays on the fold's floor; use a ball of radius at most {:.3} mm there, or leave \
         the floor to rest machining",
        f.r,
        g.v.0,
        g.v.1,
        g.th.0.to_degrees(),
        g.th.1.to_degrees(),
        g.radius,
        g.rest,
        g.radius
    ))
}
