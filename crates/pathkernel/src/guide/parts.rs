//! The full-width marks of a ring set as independent work items (#4444):
//! the marks of one ring index read only the finished rings, the air beyond
//! the stock edge and the tool radius, never the marks of another index. A
//! caller can therefore run the indices in any order, or at the same time,
//! through a [`PartRunner`]; the kernel folds the results back in index
//! order, so the marks are the same as those of the serial loop.
//! Provenance: our own design record
//! (`docs/decisions/4444-kernel-parts.md`); the full-width law itself is
//! #3788 in `rings.rs`. The kernel gets no thread, pool or global state.

use camcraft_geometry::geo2d::RingClip;

use super::cover::{Raw, geo, loop_walks};
use super::mark::{Mark, MarkKind};
use super::rings::length;
use crate::frame::PlanePoint;
use crate::region::PlanarRegion;
use crate::verdict::{Refusal, Stage};
use crate::{Point2, Region};

/// Refusal reason: a part runner gave back a result list that does not hold
/// one result per work item in input order.
pub const PARTS_OUT_OF_ORDER: &str = "the independent guide work came back incomplete or out of order";

/// The finished result of one work item: the full-width marks of one ring
/// index, with the positions of their rings. Opaque to the caller, which
/// only gives the results back in input order.
#[derive(Debug)]
pub struct WidthPart {
    item: usize,
    marks: Vec<(usize, Mark)>,
}

/// One independent work item: `item` is in `0..n` of [`PartRunner::run`].
pub type WidthWork<'a> = dyn Fn(usize) -> Result<WidthPart, Refusal> + Sync + 'a;

/// A caller-supplied way to run the independent work items of a guide
/// (#4444). The scheduling (threads, limits, memory) stays with the
/// caller; the kernel gives pure work only.
pub trait PartRunner: Sync {
    /// Runs `part(i)` for each `i` in `0..n`, in any order or at the same
    /// time, and gives back the results in ascending `i`. On a refusal it
    /// gives back the refusal of the lowest failing `i`, as the serial loop
    /// does. The kernel refuses a list that is not one result per item in
    /// input order ([`PARTS_OUT_OF_ORDER`]).
    fn run(&self, n: usize, part: &WidthWork<'_>) -> Result<Vec<WidthPart>, Refusal>;

    /// The caller's check inside a long work item (for example a cancel
    /// flag), called before each ring of the item. A refusal stops the
    /// item. The default never refuses.
    fn check(&self) -> Result<(), Refusal> {
        Ok(())
    }
}

/// The serial runner: each item in input order on the caller's thread; the
/// first refusal stops the run. This is the default of every guide.
#[derive(Clone, Copy, Debug, Default)]
pub struct SerialParts;

impl PartRunner for SerialParts {
    fn run(&self, n: usize, part: &WidthWork<'_>) -> Result<Vec<WidthPart>, Refusal> {
        (0..n).map(part).collect()
    }
}

/// Names each full-width stretch: a stretch of a curve of index `k` whose
/// tool disc overlaps no disc of a curve of index `k + 1` (the next deeper
/// curves; a deeper curve is farther, behind them) and no air beyond the
/// stock edge. When the deeper curves are cut first, the tool cuts there
/// at full width (#3788: the strands of a ring through the neck between two
/// lobes). A crumb of `tol` or less where the test is tangent is no stretch.
/// Each ring index is one work item of `parts`; the marks are added in
/// index order.
pub(super) fn full_width(p: &PlanarRegion, raws: &[Raw], marks: &mut Vec<(usize, Mark)>, rad: f64, (margin, tol): (f64, f64), parts: &dyn PartRunner) -> Result<(), Refusal> {
    let air = if p.stock_edge().is_empty() { Region::empty() } else { geo(Region::sweep(&loop_walks(p.stock_edge()), rad))? };
    let Some(top) = raws.iter().map(|r| r.k).max() else {
        return Ok(());
    };
    let lost = || Refusal::new(Stage::Guide, PARTS_OUT_OF_ORDER);
    let n = usize::try_from(top).ok().and_then(|t| t.checked_add(1)).ok_or_else(lost)?;
    let work = |item: usize| -> Result<WidthPart, Refusal> {
        let k = u32::try_from(item).map_err(|_| lost())?;
        ring_marks(raws, &air, k, rad, (margin, tol), parts).map(|marks| WidthPart { item, marks })
    };
    let done = parts.run(n, &work)?;
    if done.len() != n || done.iter().enumerate().any(|(i, d)| d.item != i) {
        return Err(lost());
    }
    marks.extend(done.into_iter().flat_map(|d| d.marks));
    Ok(())
}

/// The full-width marks of the curves of index `k`, in curve order.
fn ring_marks(raws: &[Raw], air: &Region, k: u32, rad: f64, (margin, tol): (f64, f64), parts: &dyn PartRunner) -> Result<Vec<(usize, Mark)>, Refusal> {
    let mut marks = Vec::new();
    let deeper: Vec<Vec<Point2>> = raws.iter().filter(|r| r.k == k.saturating_add(1)).map(Raw::walk).collect();
    let near = if deeper.is_empty() { Region::empty() } else { geo(Region::sweep(&deeper, 2.0 * rad + margin))? };
    let reach = if air.is_empty() { near } else { geo(near.union(air))? };
    for (i, raw) in raws.iter().enumerate().filter(|(_, r)| r.k == k) {
        parts.check()?;
        let stretches = if raw.closed {
            match geo(reach.clip_ring(&raw.pts, false))? {
                RingClip::Whole => {
                    marks.push((i, Mark::whole(0, MarkKind::FullWidth)));
                    continue;
                }
                RingClip::Pieces(ps) => ps,
            }
        } else {
            geo(reach.clip_polyline(&raw.pts, false))?
        };
        for s in stretches.into_iter().filter(|s| length(s) > tol) {
            let pts: Result<Vec<PlanePoint>, Refusal> = s.into_iter().map(PlanePoint::flat).collect();
            marks.push((i, Mark::part(0, MarkKind::FullWidth, pts?)?));
        }
    }
    Ok(marks)
}
