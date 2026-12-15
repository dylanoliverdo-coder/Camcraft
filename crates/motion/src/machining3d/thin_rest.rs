//! The rest stock that the mask's residue law drops, named (#5624).
//!
//! `rest::mask_center` opens the standing area by one lattice cell
//! (#1749): a strip under two cells wide is how a column lattice reads
//! a wall, and rings for it would cut air along each wall. But a true
//! sliver of that width reads the same, and the tool reaches it. The
//! lattice cannot tell the two apart, so the cut is not planned - and
//! this module says so on the path: the levels, the width under which
//! stock is not chased, and the tallest read with its place.
//!
//! What is named is what an opening by [`NOISE`] of a cell still keeps
//! and the residue law drops, in pieces of [`MIN_CELLS`] or more. The
//! standing area is already cut to the level's own exact outline
//! (`center` grown by the radius), so a cell that only straddles that
//! outline shows a strip under half a cell wide there (a wall along the
//! lattice) or a tooth no disc of 0.3 of a cell fits in (a wall across
//! it: the half cell under a diagonal has an inscribed radius of 0.29).
//! Both stay unnamed: the note is not said for a clean wall. Nor is it
//! said for the short tip in which a wide band ends. A true strip of
//! 1.1 cells or more shows 0.6 of a cell or more, and is named.
//!
//! Provenance: our own design - morphological opening (erosion then
//! dilation, standard mathematical morphology) at two radii over the
//! #1749 mask; no vendor material consulted.

use crate::cl::PathBuilder;
use crate::geo2d::{Point2, Region};
use crate::machining2d::GenError;
use crate::stock_sim::Columns;

/// The first words of the note that names the dropped thin rest stock.
pub const THIN_REST: &str = "3D Pocket planned no pass for thin rest stock";

/// The opening radius, in cells, under which standing area is the
/// lattice's reading of the level's outline and is not named.
const NOISE: f64 = 0.3;

/// The least area, in cells, of one dropped piece that is named. A band
/// wider than two cells ends in a taper where it meets a wall, and the
/// residue law drops that tip: a few cells of area, no sliver. A sliver
/// along a wall or a pin is long for its width.
const MIN_CELLS: f64 = 8.0;

/// The most columns read for one level's tallest place: a wider area
/// is read on a coarser stride, never with more reads.
const MAX_SAMPLES: usize = 4096;

/// The most levels the note lists by name.
const MAX_NAMED: usize = 8;

/// The tallest dropped read: its height over the level, the level, the place.
struct Tall {
    h: f64,
    z: f64,
    at: Point2,
}

/// The levels where the residue law dropped stock that a disc reaches,
/// kept for one note.
#[derive(Default)]
pub(super) struct Thin {
    zs: Vec<f64>,
    cell: f64,
    worst: Option<Tall>,
}

impl Thin {
    /// Read one level: `s` is the standing area in the discs' reach,
    /// `standing` what the residue law kept of it.
    pub(super) fn read(&mut self, s: &Region, standing: &Region, mask: &Columns<'_>, z: f64) -> Result<(), GenError> {
        let cell = mask.cell();
        let f = NOISE * cell;
        if !(f.is_finite() && f > 0.0) || s.is_empty() {
            return Ok(());
        }
        let seen = s.offset_sharp(-f)?.offset_sharp(f)?;
        let dropped = if standing.is_empty() { seen } else { seen.difference(standing)? };
        // The difference leaves rims thinner than the noise: open again.
        let thin = dropped.offset_sharp(-f)?.offset_sharp(f)?;
        // Only a piece of some length is a sliver: see [`MIN_CELLS`].
        let long: Vec<_> = thin.loops().iter().filter(|l| l.area() >= MIN_CELLS * cell * cell).cloned().collect();
        if long.is_empty() {
            return Ok(());
        }
        let thin = thin.intersect(&Region::new(long)?)?;
        self.zs.push(z);
        self.cell = self.cell.max(cell);
        if let Some(t) = tallest(&thin, mask, z)
            && self.worst.as_ref().is_none_or(|w| t.h > w.h)
        {
            self.worst = Some(t);
        }
        Ok(())
    }

    /// The note, or None where nothing was dropped.
    pub(super) fn text(&self) -> Option<String> {
        if self.zs.is_empty() {
            return None;
        }
        let mut list: Vec<String> = self.zs.iter().take(MAX_NAMED).map(|&z| format!("Z{}", mm(z))).collect();
        if self.zs.len() > MAX_NAMED {
            list.push(format!("and {} more", self.zs.len() - MAX_NAMED));
        }
        let tall = self.worst.as_ref().map_or_else(String::new, |t| {
            format!(" The tallest read stands {} mm over Z{} near X{} Y{}.", mm(t.h), mm(t.z), mm(t.at.x), mm(t.at.y))
        });
        Some(format!(
            "{THIN_REST}: stock under {} mm wide (two {} mm cells of the stock lattice) reads like the lattice's \
             sampling of a wall, so it is not cut. Stock can stay at these levels: {}.{tall} Check the stock report.",
            mm(2.0 * self.cell),
            mm(self.cell),
            list.join(", "),
        ))
    }

    /// Say the note on the path. Not a held warning: no move is unsafe,
    /// but stock that stays must never read as a clean result.
    pub(super) fn say(&self, b: &mut PathBuilder) {
        if let Some(t) = self.text() {
            b.note(t);
        }
    }
}

/// The tallest column of `mask` whose centre is in `thin`, over `z`.
fn tallest(thin: &Region, mask: &Columns<'_>, z: f64) -> Option<Tall> {
    let (lo, hi) = thin.bounds()?;
    let (cell, o) = (mask.cell(), mask.origin());
    // A clamped column index: a non-finite or negative read is column 0.
    let idx = |v: f64, n: usize| -> usize {
        let i = (v / cell).floor();
        if i.is_finite() && i > 0.0 { (i as usize).min(n.saturating_sub(1)) } else { 0 }
    };
    let (x0, x1) = (idx(lo.x - o.x, mask.nx()), idx(hi.x - o.x, mask.nx()));
    let (y0, y1) = (idx(lo.y - o.y, mask.ny()), idx(hi.y - o.y, mask.ny()));
    let count = (x1 - x0 + 1).saturating_mul(y1 - y0 + 1);
    let mut stride = 1usize;
    while count / stride.saturating_mul(stride).max(1) > MAX_SAMPLES {
        stride = stride.saturating_add(1);
    }
    let mut best: Option<Tall> = None;
    for iy in (y0..=y1).step_by(stride) {
        for ix in (x0..=x1).step_by(stride) {
            let at = mask.center(ix, iy);
            if !thin.contains(at) {
                continue;
            }
            let h = mask.top_at(ix, iy) - z;
            if h.is_finite() && h > 0.0 && best.as_ref().is_none_or(|b| h > b.h) {
                best = Some(Tall { h, z, at });
            }
        }
    }
    best
}

/// A length to the micron, with no trailing zeros (and no minus zero).
fn mm(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    format!("{}", if r == 0.0 { 0.0 } else { r })
}
