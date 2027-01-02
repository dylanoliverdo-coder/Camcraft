//! The own edges of an uncut stock near a piece of steel (#8587, #9489): the facets
//! of its surface, clipped to the box where a jaw or a top meets it. Between two
//! neighbour corners of the clipped facets nothing begins and nothing ends, so one
//! read there stands for the whole length between them. No lattice, so no contact is
//! too narrow to be found.
//! Provenance: our own geometry; the clip is the plain Sutherland-Hodgman method
//! (1974) of `held_stock_uncut`.

use super::uncut_faces::{At, clip, facets};
use super::{Held, Plan, Range};

/// Two corners nearer than this are one, mm.
const SAME: f64 = 1e-6;

/// The surface of the stock in a box of a frame: along it, across it, and in Z.
pub(crate) struct Near {
    parts: Vec<Vec<At>>,
    within: [Range; 3],
}

impl Held {
    /// The surface in the box `within` of the frame `plan`; `None` for a stock whose
    /// surface is not known: an operation cut it, or it is one of more bodies.
    pub(crate) fn near(&self, plan: &Plan, within: [Range; 3]) -> Option<Near> {
        let w = self.kept.whole.as_ref().or(self.kept.one_body.as_ref())?;
        let mut parts = Vec::new();
        facets(w, plan, |t| {
            let beside = |k: usize| t.iter().all(|p| p[k] < within[k].0) || t.iter().all(|p| p[k] > within[k].1);
            if (0..3).any(beside) {
                return;
            }
            let part = (0..3).fold(t.to_vec(), |poly, k| clip(&clip(&poly, k, within[k].0, 1.0), k, within[k].1, -1.0));
            if !part.is_empty() {
                parts.push(part);
            }
        });
        Some(Near { parts, within })
    }
}

impl Near {
    /// The lengths along number `of` between two neighbour corners, the longest first.
    /// `at`: only of the section where number `at.0` is `at.1`.
    pub(crate) fn lengths(&self, of: usize, at: Option<(usize, f64)>) -> Vec<Range> {
        let mut ends = vec![self.within[of].0, self.within[of].1];
        for part in &self.parts {
            match at {
                None => ends.extend(part.iter().map(|p| p[of])),
                Some((k, v)) => ends.extend(clip(&clip(part, k, v - SAME, 1.0), k, v + SAME, -1.0).iter().map(|p| p[of])),
            }
        }
        ends.sort_by(f64::total_cmp);
        let mut out: Vec<Range> = Vec::new();
        let mut from = ends[0];
        for &to in &ends[1..] {
            if to - from > SAME {
                out.push((from, to));
                from = to;
            }
        }
        out.sort_by(|a, b| (b.1 - b.0).total_cmp(&(a.1 - a.0)));
        out
    }

    /// Does the surface itself stand in the section where number `at.0` is `at.1`,
    /// over more than `tall` of height? For a surface with a gap, that has no inside.
    pub(crate) fn stands(&self, at: (usize, f64), tall: f64) -> bool {
        self.parts.iter().any(|part| {
            let cut = clip(&clip(part, at.0, at.1 - SAME, 1.0), at.0, at.1 + SAME, -1.0);
            let z = cut.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, p| (o.0.min(p[2]), o.1.max(p[2])));
            z.1 - z.0 > tall
        })
    }
}
