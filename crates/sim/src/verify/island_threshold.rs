//! The height at which the part ends over one column, as a place in the z-sorted cut list (split from `rest.rs`, #9327) - binary search and the galloping search of Bentley & Yao 1976 ("An almost optimal algorithm for unbounded searching") on our own rest model.

use super::column_top::{ColumnTops, Over};
use super::rest::Rest;
use super::types::Mode;
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use std::cell::{Cell, OnceCell};

/// What the search keeps for one path.
#[derive(Default)]
pub(super) struct Threshold {
    tops: OnceCell<Option<ColumnTops>>,
    /// Sections asked by [`Rest::island_threshold`], counted always - one
    /// integer add - and read only by the tests (#9327).
    probes: Cell<usize>,
}

#[cfg(test)]
impl Threshold {
    /// The search before #9327: each threshold halves the whole list.
    pub(super) fn halving() -> Self {
        Self { tops: OnceCell::from(None), ..Self::default() }
    }
}

impl Rest<'_, '_> {
    /// The first chord at or above q's island threshold. The island
    /// clause is a monotone threshold in z, not a scan (M2.5 E): `q`
    /// sits inside the plane-z island exactly while z < h(q) - the
    /// slice IS the part above z - so below the threshold every chord
    /// fails the island test whatever its reach or move index, and above
    /// it every chord clears iff it reaches. Binary-searched over log
    /// probed planes, no clones (`island_holds`).
    ///
    /// #9327: over one plain block of material the search starts at the top
    /// of the block, so it reads two or three sections and not one for each
    /// halving. The sections still decide: the start moves the cost only.
    /// Under an overhang they are not one step in z, and the answer would
    /// depend on the start, so there (and wherever [`ColumnTops`] is not
    /// sure, and on each mesh that is not one closed shell) the whole list is
    /// halved as before. So it is in the modes that do not read each plane
    /// anyway ([`reads_each_plane`]).
    pub(super) fn island_threshold(&self, q: Point2) -> usize {
        let Some(f) = self.cx().model else { return 0 };
        match self.threshold_start(f, q) {
            Some(start) => threshold_from(start, self.cut().len(), &|k| self.probe(f, q, k)),
            None => self.threshold_halved(f, q),
        }
    }

    /// Whether the section at the plane of cut `k` holds `q`.
    fn probe(&self, f: &[Triangle], q: Point2, k: usize) -> bool {
        self.threshold.probes.set(self.threshold.probes.get().saturating_add(1));
        self.cut().get(k).is_some_and(|c| self.island_holds(f, c.2, q, c.3))
    }

    fn threshold_halved(&self, f: &[Triangle], q: Point2) -> usize {
        halved(0, self.cut().len(), &|k| self.probe(f, q, k))
    }

    /// The first cut at or above the top of the part over `q`, where the part
    /// there is one block that starts at or below the deepest cut.
    fn threshold_start(&self, f: &[Triangle], q: Point2) -> Option<usize> {
        if !reads_each_plane(self.cx().mode) {
            return None;
        }
        let deepest = self.cut().first()?.2;
        match self.threshold.tops.get_or_init(|| ColumnTops::new(f)).as_ref()?.over(q) {
            Over::Nothing => Some(0),
            Over::Block { bottom, top } if bottom <= deepest => Some(self.cut().partition_point(|c| c.2 < top)),
            _ => None,
        }
    }
}

/// The modes in which law (c) reads the section at each cut plane
/// ([`super::sample_batch`]), so a plane that can not be read is named whatever
/// this search reads. In each other mode fewer reads could take that refusal
/// away. A new mode is not in the list until somebody proves it.
fn reads_each_plane(mode: Mode) -> bool {
    matches!(mode, Mode::Area | Mode::Boundary | Mode::Cone | Mode::Envelope)
}

/// The least `k` of `0..=len` that `holds` refuses, for a `holds` that is true
/// up to one step and false after it: from `start` the range doubles until it
/// has the step, and is then halved.
fn threshold_from(start: usize, len: usize, holds: &impl Fn(usize) -> bool) -> usize {
    let start = start.min(len);
    let (mut lo, mut hi) = (0usize, len);
    let mut stride = 1usize;
    if start < len && holds(start) {
        lo = start + 1;
        while lo < len {
            let k = lo.saturating_add(stride - 1).min(len - 1);
            if !holds(k) {
                hi = k;
                break;
            }
            lo = k + 1;
            stride = stride.saturating_mul(2);
        }
    } else {
        hi = start;
        while hi > 0 {
            let k = hi.saturating_sub(stride);
            if holds(k) {
                lo = k + 1;
                break;
            }
            hi = k;
            stride = stride.saturating_mul(2);
        }
    }
    halved(lo, hi, holds)
}

/// The step of [`threshold_from`] in `lo..=hi`, by halving.
fn halved(mut lo: usize, mut hi: usize, holds: &impl Fn(usize) -> bool) -> usize {
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if holds(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[cfg(test)]
#[path = "island_threshold_tests.rs"]
mod tests;
