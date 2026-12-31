//! Containment for Rotary Guided (#6466, part of #6460): two optional
//! limits on the pass family, both off by default. The guides still
//! only steer; these bound what is cut.
//!
//! - The ANGULAR band keeps the pass offsets `theta_k` from a start to
//!   an end angle measured from the twist curve `phi(v)`. The passes
//!   are translates of `phi`, so a band picks one place in the profile
//!   (the root, one flank, the land) along the whole part, and no pass
//!   leaves it. The family runs its stepover search from the band's
//!   start to its end, both ends cut (`rotary_guided_family`).
//! - The RADIAL band keeps only the stretches of each walked pass whose
//!   pushed-out ball-centre radius lies in `[r_lo, r_hi]`. A pass that
//!   leaves the band ends where its chord crosses the band's edge, and
//!   one that re-enters starts there again after a Lift link. The
//!   family, the guards and the walk are those of the unbanded program:
//!   the band trims what is emitted, and every emitted move is still
//!   proved by the swept-ball proof.
//!
//! Provenance: separate root, flank and land finishing of screws and
//! rotors from public machining practice (each zone its own operation,
//! stepover and feed); the edge cut is a bisection on a chord. Our own
//! composition. No vendor material consulted.

use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_flow_unwrap::TAU;
use super::rotary_guided::RotaryGuidedParams;
use super::rotary_guided_family::Field;
use super::rotary_guided_twist::KIND;

/// The offsets one family covers: the whole turn (closed, the last pass
/// neighbours the first one turn on), or an angular band (open, both
/// ends are passes).
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub from: f64,
    pub to: f64,
    pub closed: bool,
}

impl Span {
    /// The whole turn: the #6461 family.
    pub(super) const TURN: Span = Span { from: 0.0, to: TAU, closed: true };

    /// The offset gap after each pass (closed: the last to the first
    /// one turn on; open: none after the last).
    pub(super) fn gaps(&self, offs: &[f64]) -> Vec<f64> {
        let n = offs.len() - usize::from(!self.closed);
        (0..n).map(|k| offs.get(k + 1).copied().unwrap_or(self.from + TAU) - offs[k]).collect()
    }

    /// The even offset step of `n` passes over the span.
    pub(super) fn even(&self, n: usize) -> f64 {
        (self.to - self.from) / (n - usize::from(!self.closed)).max(1) as f64
    }
}

/// What the radial band met over the whole program.
pub(super) struct Tally {
    /// The smallest and largest walked ball-centre radius, band or not.
    lo: f64,
    hi: f64,
    /// Stretches of the walked passes left outside the band.
    above: usize,
    below: usize,
    /// Kept stretches past the first of a walked run (each a Lift link).
    reentries: usize,
    /// Stretches inside the band no longer than the tolerance, dropped.
    brief: usize,
    /// Passes with at least one stretch kept (a pass split by air
    /// counts once).
    passes: usize,
}

impl Tally {
    pub(super) fn new() -> Self {
        Tally { lo: f64::INFINITY, hi: f64::NEG_INFINITY, above: 0, below: 0, reentries: 0, brief: 0, passes: 0 }
    }
}

/// The containment of one program.
pub(super) struct Band {
    pub span: Span,
    /// The angular band as stated, degrees.
    angular: Option<(f64, f64)>,
    /// The radial band, ball-centre radii in mm.
    radial: Option<(f64, f64)>,
}

impl Band {
    /// No containment: the whole turn, no radial limit.
    #[cfg(test)]
    pub(super) const NONE: Band = Band { span: Span::TURN, angular: None, radial: None };

    /// The stated bands, refused by name when one is empty or an
    /// angular band covers a whole turn.
    pub(super) fn read(p: &RotaryGuidedParams<'_>) -> Result<Band, GenError> {
        let mut span = Span::TURN;
        if let Some((a, b)) = p.angular_band {
            if !(a.is_finite() && b.is_finite() && a < b) {
                return Err(GenError::Invalid(format!(
                    "{KIND}: the angular band from {a} to {b} degrees is empty - state its end \
                     angle after its start, both measured from the guides' twist"
                )));
            }
            if b - a >= 360.0 {
                return Err(GenError::Invalid(format!(
                    "{KIND}: the angular band from {a} to {b} degrees covers a whole turn or more - \
                     leave the band unset to finish the whole turn"
                )));
            }
            span = Span { from: a.to_radians(), to: b.to_radians(), closed: false };
        }
        if let Some((lo, hi)) = p.radial_band
            && !(lo.is_finite() && hi.is_finite() && lo >= 0.0 && lo < hi)
        {
            return Err(GenError::Invalid(format!(
                "{KIND}: the radial band from {lo} to {hi} mm is empty - state an inner ball-centre \
                 radius of 0 or more and an outer one above it"
            )));
        }
        Ok(Band { span, angular: p.angular_band, radial: p.radial_band })
    }

    /// Refuses a radial band that starts above `rho_max` plus twice the
    /// chord `margin` (the push-out leaves every centre one margin past
    /// the ball radius): no pass can reach it.
    pub(super) fn refuse_beyond(&self, rho_max: f64, margin: f64) -> Result<(), GenError> {
        match self.radial {
            Some((lo, hi)) if lo > rho_max + 2.0 * margin => Err(GenError::Invalid(format!(
                "{KIND}: the radial band from {lo:.3} to {hi:.3} mm leaves no pass - no ball centre \
                 stands farther out than R {rho_max:.3} mm; state a band that meets the part"
            ))),
            _ => Ok(()),
        }
    }

    /// One pass's walked `runs` kept to the radial band (unchanged when
    /// none is stated), in walk order; the tally reads every centre.
    /// The band is read along each chord, not only at its ends: the
    /// centre radius along a chord is convex, so each chord is split at
    /// its least radius and every band edge is found on the two
    /// monotone halves - a chord that sags below `r_lo` between two
    /// kept ends is cut there too.
    pub(super) fn clip(&self, f: &Field<'_>, runs: Vec<Vec<Point3>>, tol: f64, t: &mut Tally) -> Vec<Vec<Point3>> {
        for &c in runs.iter().flatten() {
            let r = f.rho(c);
            (t.lo, t.hi) = (t.lo.min(r), t.hi.max(r));
        }
        let Some((lo, hi)) = self.radial else {
            return runs;
        };
        let side = |q: Point3| {
            let r = f.rho(q);
            if r < lo { -1i8 } else if r > hi { 1 } else { 0 }
        };
        let mut out = Vec::new();
        for run in &runs {
            let (mut cur, mut kept, mut was) = (Vec::new(), 0usize, None::<i8>);
            let mut flush = |cur: &mut Vec<Point3>, out: &mut Vec<Vec<Point3>>, t: &mut Tally| {
                let piece = std::mem::take(cur);
                let len: f64 = piece.windows(2).map(|w| (w[1] - w[0]).dot(w[1] - w[0]).sqrt()).sum();
                if piece.len() < 2 || len <= tol {
                    t.brief += usize::from(!piece.is_empty());
                    return;
                }
                t.reentries += usize::from(kept > 0);
                kept += 1;
                out.push(piece);
            };
            for w in run.windows(2) {
                let (a, b) = (w[0], w[1]);
                // The chord's own ends stay bit for bit.
                let at = |s: f64| if s == 0.0 { a } else if s == 1.0 { b } else { lerp(a, b, s) };
                let mut ts = vec![0.0, 1.0];
                let m = least(f, a, b);
                for (p0, p1) in [(0.0, m), (m, 1.0)] {
                    for e in [lo, hi] {
                        if p1 > p0 && (f.rho(lerp(a, b, p0)) < e) != (f.rho(lerp(a, b, p1)) < e) {
                            ts.push(edge(f, a, b, e, p0, p1));
                        }
                    }
                }
                ts.sort_by(f64::total_cmp);
                for s in ts.windows(2) {
                    let (t0, t1) = (s[0], s[1]);
                    if t1 <= t0 {
                        continue;
                    }
                    let here = side(lerp(a, b, 0.5 * (t0 + t1)));
                    if here == 0 {
                        if cur.is_empty() {
                            cur.push(at(t0));
                        }
                        cur.push(at(t1));
                    } else {
                        if was != Some(here) {
                            *(if here > 0 { &mut t.above } else { &mut t.below }) += 1;
                        }
                        flush(&mut cur, &mut out, t);
                    }
                    was = Some(here);
                }
            }
            flush(&mut cur, &mut out, t);
        }
        // One pass per call: its air-split runs are not passes.
        t.passes += usize::from(!out.is_empty());
        out
    }

    /// Refuses a chain of centres (an in-cut end link, #6464) that leaves
    /// the radial band anywhere along its chords, read by the clip
    /// itself: a link may not cut what the band leaves uncut. Without a
    /// radial band every chain holds; an angular band needs no read (an
    /// end link blends the offsets of two passes inside it, and the
    /// loop never links the last pass to the first).
    pub(super) fn holds(&self, f: &Field<'_>, cs: &[Point3]) -> Result<(), String> {
        let Some((lo, hi)) = self.radial else { return Ok(()) };
        let mut t = Tally::new();
        let _ = self.clip(f, vec![cs.to_vec()], 0.0, &mut t);
        if t.above + t.below == 0 {
            Ok(())
        } else {
            Err(format!("the link leaves the radial band {lo:.3} to {hi:.3} mm"))
        }
    }

    /// The refusal of a program the bands left without a pass, when a
    /// band did it (`None`: the part itself held no solid station).
    pub(super) fn refuse_none(&self, t: &Tally) -> Option<GenError> {
        if let Some((lo, hi)) = self.radial
            && t.lo <= t.hi
        {
            return Some(GenError::Invalid(format!(
                "{KIND}: the radial band from {lo:.3} to {hi:.3} mm leaves no pass - the passes' \
                 ball centres stand at radii {:.3} to {:.3} mm; state a band that meets them",
                t.lo, t.hi
            )));
        }
        self.angular.map(|(a, b)| {
            GenError::Empty(format!(
                "{KIND}: the angular band from {a:.3} to {b:.3} degrees leaves no pass - every pass \
                 in it stands in air"
            ))
        })
    }

    /// The notes that say what the bands kept and what they left.
    pub(super) fn notes(&self, t: &Tally, tol: f64, passes: usize) -> Vec<String> {
        let mut out = Vec::new();
        if let Some((a, b)) = self.angular {
            out.push(format!(
                "{KIND}: the angular band keeps the pass offsets {a:.3} to {b:.3} degrees from the \
                 guides' twist, both ends cut - the other {:.3} degrees of the turn are left uncut",
                360.0 - (b - a)
            ));
        }
        if let Some((lo, hi)) = self.radial {
            out.push(if t.above + t.below == 0 {
                format!("{KIND}: the radial band {lo:.3} to {hi:.3} mm holds every pass whole")
            } else {
                format!(
                    "{KIND}: the radial band keeps the passes' stretches at ball-centre radii \
                     {lo:.3} to {hi:.3} mm, cutting {} of the {passes} passes - {} stretch(es) \
                     above it and {} below it (centres from {:.3} to {:.3} mm) are left uncut; \
                     finish them with another operation",
                    t.passes, t.above, t.below, t.lo, t.hi
                )
            });
            if t.reentries > 0 {
                out.push(format!(
                    "{KIND}: passes re-enter the radial band {} time(s) - each re-entry takes a Lift link",
                    t.reentries
                ));
            }
            if t.brief > 0 {
                out.push(format!(
                    "{KIND}: {} stretch(es) inside the radial band were no longer than the {:.3} mm \
                     tolerance at its edge and were left uncut",
                    t.brief, tol
                ));
            }
        }
        out
    }
}

/// The point at `s` along the chord from `a` to `b`.
fn lerp(a: Point3, b: Point3, s: f64) -> Point3 {
    let d = b - a;
    Point3::new(a.x + d.x * s, a.y + d.y * s, a.z + d.z * s)
}

/// Where along the chord from `a` to `b`, between `s0` and `s1` (a
/// stretch on which the centre radius is monotone, its ends on
/// opposite sides of `e`), the radius crosses `e`: bisection to float
/// dust.
fn edge(f: &Field<'_>, a: Point3, b: Point3, e: f64, s0: f64, s1: f64) -> f64 {
    let below = f.rho(lerp(a, b, s0)) < e;
    let (mut s0, mut s1) = (s0, s1);
    for _ in 0..60 {
        let m = 0.5 * (s0 + s1);
        if (f.rho(lerp(a, b, m)) < e) == below {
            s0 = m;
        } else {
            s1 = m;
        }
    }
    0.5 * (s0 + s1)
}

/// Where along the chord from `a` to `b` the centre radius is least
/// (it is convex along a chord: golden-section search).
fn least(f: &Field<'_>, a: Point3, b: Point3) -> f64 {
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let (mut s0, mut s1) = (0.0f64, 1.0f64);
    for _ in 0..40 {
        let (x0, x1) = (s1 - g * (s1 - s0), s0 + g * (s1 - s0));
        if f.rho(lerp(a, b, x0)) <= f.rho(lerp(a, b, x1)) {
            s1 = x1;
        } else {
            s0 = x0;
        }
    }
    0.5 * (s0 + s1)
}
