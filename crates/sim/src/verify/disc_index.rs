//! Law (c)'s discs, indexed once per path (#5625) - the same uniform-grid cells as [`super::sample_grid`], inverted so one plane of samples can ask them and then be dropped.
//!
//! Each disc is stored once (the #5808 review: copying a disc into every
//! cell of its box cost about 2.2 KB per path point, with no bound). The
//! answer is the same set, in the same order, as that copy:
//!
//! - a disc's box is the cell range a [`super::sample_grid`] range query
//!   reads for it (same `query_margin`, same `SPAN_LIMIT`);
//! - a disc whose box is `w` cells wide goes to the width class
//!   `s = max(w, 1)`, in the one coarse cell (`s` x `s` fine cells) that
//!   holds its box's low corner;
//! - a sample in fine cell `ix` lies in a box only if `ix - s <= x0 <= ix`,
//!   so the box's corner sits in the sample's coarse cell or the one
//!   below it: a query reads 2 x 2 coarse cells per class and keeps the
//!   discs whose box holds the sample's fine cell;
//! - a disc the grid cannot bound is asked of every sample, and a sample
//!   the grid cannot place is asked of every disc, as before.
//!
//! Memory is one stored `usize` id per disc (plus at most one map slot per
//! disc) and O(number of discs) total space, the owned `Vec<Disc>` and
//! reserved bucket/map capacity included, plus one bit per fine cell of
//! the boxes' bounding rectangle (#7104, at most [`MARK_LIMIT`] bits).
//!
//! #7104: each disc's box is computed once, and a sample whose fine
//! cell no box holds is answered from that bit map without reading a
//! bucket. A bucket read keeps only boxes that hold the sample's cell,
//! so for such a sample it keeps none: the answer is the same set.

use std::collections::HashMap;

use super::laws::dist2_seg;
use super::rest::Cut;
use super::sample_grid::{SPAN_LIMIT, cell_index, query_margin};
use crate::geo2d::Point2;

/// One band disc along a move. The spatial index stores its index, not a copy.
pub(super) struct Disc {
    pub pc: Point2,
    pub rad: f64,
    pub r2: f64,
    pub tip: Point2,
    pub kerf2: f64,
    pub h0: f64,
    pub mov: usize,
    pub group: usize,
    pub slot: usize,
    pub upto: usize,
    pub partial: Option<[Cut; 2]>,
}

/// One width class: the coarse cell width in fine cells, and its buckets.
struct Class {
    span: i64,
    buckets: HashMap<(i64, i64), Bucket>,
}

/// The ids of a bucket, and beside them what the reach test of each reads
/// (#9327): a query walks one short run of memory, not a whole `Disc` per id.
#[derive(Default)]
struct Bucket {
    ids: Vec<usize>,
    rings: Vec<Ring>,
}

/// The ring in which a disc reads a sample: inside the band, outside the kerf.
#[derive(Clone, Copy)]
struct Ring {
    pc: Point2,
    r2: f64,
    tip: Point2,
    kerf2: f64,
}

impl Ring {
    fn of(d: &Disc) -> Self {
        Self { pc: d.pc, r2: d.r2, tip: d.tip, kerf2: d.kerf2 }
    }

    fn holds(&self, q: Point2) -> bool {
        !(dist2_seg(q, self.pc, self.pc) > self.r2 || dist2_seg(q, self.tip, self.tip) <= self.kerf2)
    }
}

/// Discs, each stored once, answering which of them a sample-grid range
/// query would have read a sample for. A disc the grid cannot bound is
/// asked of every sample. A sample the grid cannot place is asked of
/// every disc.
pub(super) struct DiscIndex {
    cell: f64,
    discs: Vec<Disc>,
    /// Ordered by `span`; at most `SPAN_LIMIT` classes.
    classes: Vec<Class>,
    always: Vec<usize>,
    /// Each disc's box, for the reference answer of the tests ([`Self::cover`]).
    #[cfg(test)]
    boxes: Vec<Option<[i64; 4]>>,
    /// The fine cells some box holds, or `None` (no bounded disc, or the
    /// rectangle is over [`MARK_LIMIT`] cells: every sample reads buckets).
    marks: Option<Marks>,
}

/// The most fine cells the bit map spans (8 MiB of bits).
const MARK_LIMIT: i64 = 1 << 26;

/// One bit per fine cell of the rectangle `[x0, y0]` + `w` x `h` cells.
struct Marks {
    x0: i64,
    y0: i64,
    w: i64,
    h: i64,
    bits: Vec<u64>,
}

impl Marks {
    fn new(boxes: &[Option<[i64; 4]>]) -> Option<Self> {
        let all = boxes.iter().flatten();
        let x0 = all.clone().map(|b| b[0]).min()?;
        let y0 = all.clone().map(|b| b[1]).min()?;
        let x1 = all.clone().map(|b| b[2]).max()?;
        let y1 = all.clone().map(|b| b[3]).max()?;
        let (w, h) = (x1.checked_sub(x0)?.checked_add(1)?, y1.checked_sub(y0)?.checked_add(1)?);
        if w > MARK_LIMIT || h > MARK_LIMIT || w.checked_mul(h)? > MARK_LIMIT {
            return None;
        }
        let mut m = Self { x0, y0, w, h, bits: vec![0; usize::try_from((w * h + 63) / 64).ok()?] };
        for b in all {
            for iy in b[1]..=b[3] {
                for ix in b[0]..=b[2] {
                    if let Some(k) = m.bit(ix, iy)
                        && let Some(word) = m.bits.get_mut(k / 64)
                    {
                        *word |= 1u64 << (k % 64);
                    }
                }
            }
        }
        Some(m)
    }

    fn bit(&self, ix: i64, iy: i64) -> Option<usize> {
        let (dx, dy) = (ix.checked_sub(self.x0)?, iy.checked_sub(self.y0)?);
        if dx < 0 || dy < 0 || dx >= self.w || dy >= self.h {
            return None;
        }
        usize::try_from(dy * self.w + dx).ok()
    }

    /// Whether some box holds fine cell `(ix, iy)`.
    fn held(&self, ix: i64, iy: i64) -> bool {
        self.bit(ix, iy)
            .is_some_and(|k| self.bits.get(k / 64).is_some_and(|w| w >> (k % 64) & 1 == 1))
    }
}

/// The fine-cell box `[x0, y0, x1, y1]` a range query reads for `d`, or
/// `None` where the grid cannot bound it (the query scans everything).
fn disc_box(d: &Disc, cell: f64) -> Option<[i64; 4]> {
    let m = query_margin(d.rad, d.pc.x, d.pc.y);
    let x0 = cell_index(d.pc.x - m, cell)?;
    let y0 = cell_index(d.pc.y - m, cell)?;
    let x1 = cell_index(d.pc.x + m, cell)?;
    let y1 = cell_index(d.pc.y + m, cell)?;
    if x1.saturating_sub(x0) > SPAN_LIMIT || y1.saturating_sub(y0) > SPAN_LIMIT {
        return None;
    }
    Some([x0, y0, x1, y1])
}

impl DiscIndex {
    pub(super) fn new(discs: Vec<Disc>, cell: f64) -> Self {
        let cell = if cell.is_finite() && cell > 0.0 { cell } else { f64::NAN };
        let mut classes: Vec<Class> = Vec::new();
        let mut always = Vec::new();
        let boxes: Vec<Option<[i64; 4]>> = discs.iter().map(|d| disc_box(d, cell)).collect();
        for (id, b) in boxes.iter().enumerate() {
            let Some([x0, y0, x1, y1]) = *b else {
                always.push(id);
                continue;
            };
            // 1..=SPAN_LIMIT: an empty box (never matched) still sits in class 1.
            let span = x1.saturating_sub(x0).max(y1.saturating_sub(y0)).clamp(1, SPAN_LIMIT);
            let k = match classes.binary_search_by_key(&span, |c| c.span) {
                Ok(k) => k,
                Err(k) => {
                    classes.insert(k, Class { span, buckets: HashMap::new() });
                    k
                }
            };
            if let Some(c) = classes.get_mut(k) {
                let b = c.buckets.entry((x0.div_euclid(span), y0.div_euclid(span))).or_default();
                if let Some(d) = discs.get(id) {
                    b.ids.push(id);
                    b.rings.push(Ring::of(d));
                }
            }
        }
        let marks = Marks::new(&boxes);
        Self {
            cell,
            discs,
            classes,
            always,
            #[cfg(test)]
            boxes,
            marks,
        }
    }

    /// The disc of id `k` (an id [`Self::cover`] gave).
    pub(super) fn disc(&self, k: usize) -> Option<&Disc> {
        self.discs.get(k)
    }

    /// Whether a cover of `q` reads the buckets: some box can hold it.
    pub(super) fn reads_buckets(&self, q: Point2) -> bool {
        match (cell_index(q.x, self.cell), cell_index(q.y, self.cell)) {
            (Some(ix), Some(iy)) => self.marks.as_ref().is_none_or(|m| m.held(ix, iy)),
            _ => false,
        }
    }

    /// Whether some disc box holds `q`: what [`Self::reads_buckets`] claims.
    #[cfg(test)]
    pub(super) fn in_box(&self, q: Point2) -> bool {
        let mut near = Vec::new();
        self.cover(q, &mut near) && near.len() > self.always.len()
    }

    /// Ids of the discs whose box holds `q`, ascending, then the discs
    /// the grid cannot bound. Cleared into `out`. True when it read the
    /// buckets; false when the answer needed none (#7104: the work bound
    /// the tests count).
    #[cfg(test)]
    pub(super) fn cover(&self, q: Point2, out: &mut Vec<usize>) -> bool {
        out.clear();
        let (Some(ix), Some(iy)) = (cell_index(q.x, self.cell), cell_index(q.y, self.cell)) else {
            out.extend(0..self.discs.len());
            return false;
        };
        if self.marks.as_ref().is_some_and(|m| !m.held(ix, iy)) {
            out.extend(self.always.iter().copied());
            return false;
        }
        for c in &self.classes {
            let (cx, cy) = (ix.div_euclid(c.span), iy.div_euclid(c.span));
            for bx in [cx.saturating_sub(1), cx] {
                for by in [cy.saturating_sub(1), cy] {
                    let Some(ids) = c.buckets.get(&(bx, by)) else { continue };
                    out.extend(ids.ids.iter().copied().filter(|&k| {
                        self.boxes
                            .get(k)
                            .copied()
                            .flatten()
                            .is_some_and(|[x0, y0, x1, y1]| x0 <= ix && ix <= x1 && y0 <= iy && iy <= y1)
                    }));
                }
            }
        }
        out.sort_unstable();
        out.extend(self.always.iter().copied());
        true
    }

    /// The discs of [`Self::cover`] whose ring holds `q`, in the same order,
    /// and how many rings were tested. A ring that holds `q` lies in a box
    /// that does, so the box is not read (#9327).
    pub(super) fn reach(&self, q: Point2, out: &mut Vec<usize>) -> usize {
        out.clear();
        let ring = |k: &usize| self.discs.get(*k).is_some_and(|d| Ring::of(d).holds(q));
        let (Some(ix), Some(iy)) = (cell_index(q.x, self.cell), cell_index(q.y, self.cell)) else {
            out.extend((0..self.discs.len()).filter(ring));
            return self.discs.len();
        };
        let mut read = 0usize;
        if self.marks.as_ref().is_none_or(|m| m.held(ix, iy)) {
            for c in &self.classes {
                let (cx, cy) = (ix.div_euclid(c.span), iy.div_euclid(c.span));
                for bx in [cx.saturating_sub(1), cx] {
                    for by in [cy.saturating_sub(1), cy] {
                        let Some(b) = c.buckets.get(&(bx, by)) else { continue };
                        read += b.ids.len();
                        out.extend(b.ids.iter().zip(&b.rings).filter(|(_, r)| r.holds(q)).map(|(k, _)| *k));
                    }
                }
            }
            out.sort_unstable();
        }
        out.extend(self.always.iter().copied().filter(ring));
        read + self.always.len()
    }

    /// The discs, in id order.
    pub(super) fn discs(&self) -> &[Disc] {
        &self.discs
    }

    /// Keep only the discs `keep` names, in their order, and index them
    /// again (#7104). A cover then answers the kept discs of the old
    /// answer, in the same order: boxes and classes are per disc.
    pub(super) fn retain(&mut self, keep: impl Fn(&Disc) -> bool) {
        let (cell, discs) = (self.cell, std::mem::take(&mut self.discs));
        *self = Self::new(discs.into_iter().filter(|d| keep(d)).collect(), cell);
    }

    /// Ids the index holds: each disc once, in a bucket or in `always`.
    #[cfg(test)]
    pub(super) fn stored_entries(&self) -> usize {
        self.classes.iter().flat_map(|c| c.buckets.values()).map(|b| b.ids.len()).sum::<usize>() + self.always.len()
    }
}
