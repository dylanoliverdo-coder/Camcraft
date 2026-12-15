//! #5681: the stock's whole XY silhouette, which a thin stock feature
//! between two footprint slices cannot miss - the outline an air entry is
//! proved against, and the stock the post gate's thin-stock law reads.
//! Provenance: the projection identity of a closed solid's boundary (its
//! down-facing faces cover its shadow; computational geometry textbook
//! material), on our own `slice::shadow_above`; no vendor source.

use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::slice;
use crate::geometry::Triangle;

/// The stock's silhouette: the shadow of every down-facing face of
/// `facets`, united with the sliced `footprint` (which it holds already
/// on a closed solid). Where the shadow cannot be made, the facets'
/// bounding rectangle stands in: it is never smaller than the stock, so
/// an air proof against it fails safe. `None` for no stock.
pub(super) fn silhouette(facets: Option<&[Triangle]>, footprint: Option<&Region>) -> Option<Region> {
    let f = facets.filter(|f| !f.is_empty())?;
    let zmin = f.iter().map(|t| t.a.z.min(t.b.z).min(t.c.z)).fold(f64::INFINITY, f64::min);
    let shadow = slice::shadow_above(f, zmin - 1.0).ok().filter(|r| !r.is_empty()).or_else(|| bounding_rect(f));
    let whole = match (shadow, footprint) {
        (Some(s), Some(fp)) => s.union(fp).ok().or_else(|| bounding_rect(f)),
        (s, fp) => s.or_else(|| fp.cloned()),
    };
    whole.filter(|r| !r.is_empty())
}

/// What the sliced `footprint` misses of the `whole` silhouette: thin
/// stock between two slices. `None` when it misses nothing (a box, a
/// cylinder, any prism stock) - the thin-stock law then stands down.
pub(super) fn missed(whole: Option<&Region>, footprint: Option<&Region>) -> Option<Region> {
    let w = whole?;
    let d = match footprint {
        Some(fp) => w.difference(fp).ok().unwrap_or_else(|| w.clone()),
        None => w.clone(),
    };
    // A sliver under a micron is the union's float noise, not stock.
    let d = d.offset(-1e-3).and_then(|s| s.offset(1e-3)).unwrap_or(d);
    (!d.is_empty()).then_some(d)
}

// Test seam (#5681, #5989): a test that turns the silhouette proof off
// sees what the post gate's law (d4) makes of a footprint-only air entry.
// The flag is per thread, so parallel tests never see each other's
// setting; [`FootprintOnly`] resets it when it drops, also on a panic.
#[cfg(test)]
thread_local! {
    static FOOTPRINT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Guard of the test seam: the air proof reads the sliced footprint alone
/// on this thread while the guard lives.
#[cfg(test)]
pub(super) struct FootprintOnly(());

#[cfg(test)]
impl FootprintOnly {
    pub(super) fn on() -> Self {
        FOOTPRINT_ONLY.with(|f| f.set(true));
        Self(())
    }
}

#[cfg(test)]
impl Drop for FootprintOnly {
    fn drop(&mut self) {
        FOOTPRINT_ONLY.with(|f| f.set(false));
    }
}

/// Whether the air proof reads the sliced footprint alone: never, outside
/// the test seam [`FootprintOnly`].
#[cfg(test)]
pub(super) fn footprint_only() -> bool {
    FOOTPRINT_ONLY.with(|f| f.get())
}

/// Whether the air proof reads the sliced footprint alone: never.
#[cfg(not(test))]
pub(super) fn footprint_only() -> bool {
    false
}

/// The XY bounding rectangle of `f`; `None` for non-finite facets.
fn bounding_rect(f: &[Triangle]) -> Option<Region> {
    let pts = f.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (mut lo, mut hi) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in pts {
        (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(p.x), lo.y.min(p.y), hi.x.max(p.x), hi.y.max(p.y));
    }
    if !(lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite()) {
        return None;
    }
    let corners = [lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
    let l = Loop::convex_hull(&corners).ok().flatten()?;
    Region::union_all(vec![l]).ok()
}

#[cfg(test)]
#[path = "air_stock_tests.rs"]
mod tests;
