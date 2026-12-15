//! #4739: the 3-D ladder's level fit by the tool's true tip, and the
//! note that names each level the ladder skips. Provenance: the
//! profile of a ball or a bull-nose tip (a quarter circle of the corner
//! radius about a point `r - c` off the axis, `c` over the tip) is
//! plain solid geometry; the sampled band bound below is our own
//! construction over the islands law of `rest`. No vendor material
//! consulted.
//!
//! ## The law
//!
//! The flat law erodes the level's target (the open area at the tip
//! plane `z`, read at `z - a` for the axial leave `a`) by `r + s`, the
//! tool radius and the radial leave. That is exact for a square end:
//! its full radius stands at the tip. A ball or a bull nose is
//! narrower there. With the corner radius `c`, the tool offset by the
//! leave `s` has, at the height `t` over the tip, the guard radius
//!
//! ```text
//! g(t) = (r - c) + sqrt((c + s)^2 - (c - t)^2)   for -s <= t <= c
//! g(t) = r + s                                    for t >= c
//! ```
//!
//! The islands only grow as the plane falls (`rest::level_target`), so
//! on a band `[t_k, t_k+1]` of tip heights the material is inside the
//! islands at `z + t_k`, and the guard is at most `g(t_k+1)`. The centre
//! area is then the intersection of the targets at `z + t_k`, each
//! eroded by `g(t_k+1)`, over bands from `t_0 = -a` up to `t_n = c`.
//! Above `c` the tool is a cylinder of radius `r + s`, inside the last
//! term. Every point of that area keeps the whole guard clear of the
//! islands: the bound can only refuse room, never invent it. The bands
//! are equal steps of the guard radius (at most [`FIT_STEP`]), so the
//! area comes within one step of the true one at every height.
//!
//! The area at a plane is also legal at every plane above it (each
//! target only grows as the plane rises): the superset law that the
//! entry arms read holds as it does for the flat law.
//!
//! ## A flute shorter than the corner (#4976)
//!
//! The arc is the tool only inside the flute. With a flute length
//! `f < c` the body stands from the height `f`, and its bottom edge,
//! offset by the leave, reaches down to `f - s`. A band whose top is
//! over `f - s` takes the full guard `r + s`: the body is never wider
//! than that in this law, so the bound again only refuses room.
//!
//! The flat law stays the answer wherever it leaves room. Only a level
//! that the flat law finds empty is read again by the tip, so every
//! level that cut before keeps its moves.

use super::params::Pocket3DParams;
use super::rest::level_target;

use crate::cl::PathBuilder;
use crate::geo2d::Region;
use crate::geometry::Triangle;
use crate::machining2d::GenError;

/// The largest step of the guard radius between two tip samples (mm).
/// The centre area comes within this distance of the true one.
pub const FIT_STEP: f64 = 0.05;

/// The most tip samples for one level: a tip of more than 3.2 mm corner
/// radius (plus leave) takes coarser steps, never more slices.
const MAX_SAMPLES: usize = 64;

/// The first words of 3D Pocket's note that names the skipped levels.
pub const SKIPPED_LEVELS: &str = "3D Pocket skipped levels that are too narrow";

/// The words that follow the operation's name in each such note.
pub const SKIPPED_WORDS: &str = "skipped levels that are too narrow";

/// #4967: Multi-Axis Rough and Rotary Offset run 3D Pocket's ladder;
/// their skipped-levels note names them. #6183: Rotary Offset runs the
/// ladder in wrap space where each level is a radius (`R`), not `Z`.
pub(crate) fn name_skips(notes: &mut [String], operation: &str, level_prefix: char) {
    for n in notes {
        if let Some(tail) = n.strip_prefix(SKIPPED_LEVELS) {
            let tail = if level_prefix == 'Z' {
                tail.to_owned()
            } else if let Some((head, levels)) = tail.split_once(": Z") {
                format!("{head}: {level_prefix}{}", levels.replace(", Z", &format!(", {level_prefix}")))
            } else {
                tail.to_owned()
            };
            *n = format!("{operation} {SKIPPED_WORDS}{tail}");
        }
    }
}

/// The cutter-centre area of the level at `z` whose target (read at
/// `z - axial_leave`) is `target`: the flat law, and where it leaves no
/// room and the tool has a corner radius, the law of its true tip.
pub(super) fn center(
    facets: &[Triangle],
    footprint: &Region,
    p: &Pocket3DParams,
    z: f64,
    axial_leave: f64,
    target: &Region,
) -> Result<Region, GenError> {
    let r = p.tool_diameter * 0.5;
    let flat = target.offset(-(r + p.stock_to_leave))?;
    let c = p.links.approach.tool_corner.min(r);
    if !flat.is_empty() || c.is_nan() || c <= 0.0 {
        return Ok(flat);
    }
    // #4976: the arc ends at the flute; over it the guard is full.
    let flute = p.links.approach.tool_flute;
    let full_from = if flute < c { flute - p.stock_to_leave } else { f64::INFINITY };
    let band = Band { facets, footprint, z, r, c, s: p.stock_to_leave, a: axial_leave.max(0.0), full_from };
    band.center(target)
}

/// One level's tip read: the plane, the tool and its leaves.
struct Band<'a> {
    facets: &'a [Triangle],
    footprint: &'a Region,
    z: f64,
    r: f64,
    c: f64,
    s: f64,
    a: f64,
    /// The tip height over which the guard is the full `r + s`.
    full_from: f64,
}

impl Band<'_> {
    fn center(&self, target: &Region) -> Result<Region, GenError> {
        let cs = self.c + self.s;
        // The guard's corner term at the lowest read, `t_0 = -a`.
        let ca = self.c + self.a;
        let u0 = (cs * cs - ca * ca).max(0.0).sqrt();
        let span = cs - u0;
        let steps = (span / FIT_STEP).ceil();
        let n = if steps.is_finite() && steps >= 1.0 { (steps as usize).min(MAX_SAMPLES) } else { 1 };
        let u = |k: usize| u0 + span * k as f64 / n as f64;
        // The tip height of the guard radius `(r - c) + uk`.
        let height = |uk: f64| self.c - (cs * cs - uk * uk).max(0.0).sqrt();
        // The top band first: it holds the full radius, so a level that
        // the flat law refused for walls alone is refused after one read.
        let mut out: Option<Region> = None;
        for k in (0..n).rev() {
            let top = u(k + 1);
            let guard = if height(top) > self.full_from { self.r + self.s } else { (self.r - self.c) + top };
            let read;
            let at = if k == 0 {
                target
            } else {
                read = level_target(self.facets, self.footprint, self.z + height(u(k)))?;
                &read
            };
            let term = at.offset(-guard)?;
            let acc = match out {
                None => term,
                Some(o) => o.intersect(&term)?,
            };
            if acc.is_empty() {
                return Ok(acc);
            }
            out = Some(acc);
        }
        Ok(out.unwrap_or_default())
    }
}

/// The levels a ladder skipped because the tool and its leave do not
/// fit, kept for one note. #6124: also whether a skipped level met the
/// model, and whether a level that meets it was covered - only on a
/// positive event: a pass cut there, the Trochoidal method cut it, or the
/// program ahead had cleared it. A run whose every level beside the model
/// is uncovered and one was skipped says so in a second note
/// ([`NO_LEVEL_ON_MODEL`]), which the caller that knows the stock beside
/// the model refuses on.
#[derive(Default)]
pub(super) struct Skipped {
    zs: Vec<f64>,
    /// The footprint's area: a level whose target is smaller meets the model.
    footprint_area: f64,
    /// The level being read meets the model.
    meets: bool,
    on_model: bool,
    cut_on_model: bool,
}

/// #6124: the first words of the note of a run whose every level that
/// meets the model was too narrow, while only the levels above it cut.
pub const NO_LEVEL_ON_MODEL: &str = "3D Pocket cut no level beside the model";

/// The area (mm²) the model must take out of the footprint to meet it.
const MEETS_EPS: f64 = 1e-6;

impl Skipped {
    pub(super) fn new(footprint: &Region) -> Self {
        Self { footprint_area: footprint.area().abs(), ..Self::default() }
    }

    /// #6124: the next level's target (`full`, the footprint minus the
    /// part material above it), passed through; smaller than the
    /// footprint, the level meets the model.
    pub(super) fn read(&mut self, full: Region) -> Region {
        self.meets = self.footprint_area - full.area().abs() > MEETS_EPS;
        full
    }

    pub(super) fn level(&mut self, z: f64) {
        self.zs.push(z);
        self.on_model |= self.meets;
    }

    /// `covered` (the level was cleared by the program ahead, or the
    /// Trochoidal method cut it), passed through; a level beside the
    /// model it covers.
    pub(super) fn cut_if(&mut self, covered: bool) -> bool {
        self.cut_on_model |= covered && self.meets;
        covered
    }

    /// A pass cut the level at `z`, passed through.
    pub(super) fn cut_at(&mut self, z: f64) -> f64 {
        self.cut_on_model |= self.meets;
        z
    }

    /// Every level beside the model is uncovered, and one was skipped.
    fn uncut(&self) -> bool {
        self.on_model && !self.cut_on_model
    }

    pub(super) fn any(&self) -> bool {
        !self.zs.is_empty()
    }

    /// Name each skipped level and the reason on the path. Not a held
    /// warning: no move is unsafe (decision #4739), but the material
    /// that stays must never read as a clean result.
    pub(super) fn say(&self, b: &mut PathBuilder, p: &Pocket3DParams) {
        let uncut = self.uncut();
        if self.zs.is_empty() {
            return;
        }
        let list: Vec<String> = self.zs.iter().map(|&z| format!("Z{}", mm(z))).collect();
        b.note(format!(
            "{SKIPPED_LEVELS} for the {} mm tool and {} mm stock to leave. Material stays at these levels: {}",
            p.tool_diameter,
            p.stock_to_leave,
            list.join(", "),
        ));
        if uncut {
            b.note(format!(
                "{NO_LEVEL_ON_MODEL}: every level that meets the model is too narrow for the {} mm tool and {} mm stock to leave; only the levels above it cut",
                p.tool_diameter, p.stock_to_leave,
            ));
        }
    }
}

/// A level's Z to the micron, with no trailing zeros.
fn mm(z: f64) -> String {
    let s = format!("{z:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::{Skipped, mm};
    use crate::geo2d::{Loop, Point2, Region};

    fn square(h: f64) -> Region {
        let p = Point2::new;
        let Ok(l) = Loop::new(vec![p(-h, -h), p(h, -h), p(h, h), p(-h, h)]) else { panic!("loop") };
        let Ok(r) = Region::new(vec![l]) else { panic!("region") };
        r
    }

    /// #6124: a level beside the model counts as covered only on a
    /// positive event; a level that was only read (filled, blocked, or
    /// planned no pass) covers nothing.
    #[test]
    fn a_level_beside_the_model_is_covered_only_when_it_cut_or_was_cleared() {
        let fp = square(10.0);
        let run = |event: u8| {
            let mut s = Skipped::new(&fp);
            s.read(fp.clone()); // above the model: cut, covers nothing
            s.cut_at(0.0);
            s.read(square(5.0)); // beside the model
            let _ = match event {
                1 => s.cut_at(-5.0) < 0.0,
                2 => s.cut_if(true),
                3 => s.cut_if(false),
                _ => false,
            };
            s.read(square(5.0)); // beside it, too narrow
            s.level(-10.0);
            s.uncut()
        };
        assert!(run(0), "a level only read covers nothing");
        assert!(!run(1), "a level a pass cut covers");
        assert!(!run(2), "a level cleared ahead or cut by the Trochoidal method covers");
        assert!(run(3), "no event, no cover");
    }

    #[test]
    fn a_level_z_reads_without_trailing_zeros() {
        assert_eq!(mm(15.0), "15");
        assert_eq!(mm(20.0), "20");
        assert_eq!(mm(14.1), "14.1");
        assert_eq!(mm(-2.25), "-2.25");
        assert_eq!(mm(-0.0001), "0");
    }

    #[test]
    fn rotary_offset_skipped_levels_note_writes_radii_not_z() {
        let mut notes = vec![format!(
            "{} for the 6 mm tool and 0.5 mm stock to leave. Material stays at these levels: Z12.5, Z10.5",
            super::SKIPPED_LEVELS
        )];
        super::name_skips(&mut notes, "Rotary Offset", 'R');
        assert_eq!(
            notes[0],
            "Rotary Offset skipped levels that are too narrow for the 6 mm tool and 0.5 mm stock to leave. Material stays at these levels: R12.5, R10.5"
        );

        let mut rough_notes = vec![format!(
            "{} for the 6 mm tool and 0.5 mm stock to leave. Material stays at these levels: Z12.5, Z10.5",
            super::SKIPPED_LEVELS
        )];
        super::name_skips(&mut rough_notes, "Multi-Axis Rough", 'Z');
        assert_eq!(
            rough_notes[0],
            "Multi-Axis Rough skipped levels that are too narrow for the 6 mm tool and 0.5 mm stock to leave. Material stays at these levels: Z12.5, Z10.5"
        );
    }
}
