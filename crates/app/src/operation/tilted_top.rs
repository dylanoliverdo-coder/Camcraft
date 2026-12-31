//! #2991, #5769, #5798: the top of the start stock and the part in a tilted
//! frame's own height scale, read by the plane's verify (`stock_top_z`) and
//! by the live first-traverse recheck. Provenance: our own geometry (a
//! linear height takes its max over a polyhedron at a vertex); no vendor
//! material consulted.

use crate::cl::TiltedFrame;
use crate::fixture::FixtureBox;
use crate::geometry::{Point3, Triangle};
use crate::verify;

/// Top of the start stock and part geometry in a tilted frame `f`'s local
/// height scale (#2991, #5769).
///
/// #5798: `stock` is the stock's own world facets where its mesh is known
/// (`None`: only its world box). A linear height takes its max over a mesh
/// at a vertex, so the vertices give the turned stock's exact top; the
/// corners of its world box stand above that by the turn, and convicted
/// rapids that pass over the stock. `part_is_stock`: the source is the
/// stock read in `stock`, so its part box is not read again.
pub(super) fn tilted_stock_top(
    f: &TiltedFrame,
    stock_aabb: Option<(Point3, Point3)>,
    stock: Option<&[Triangle]>,
    part_is_stock: bool,
    part_facets: &[Triangle],
) -> f64 {
    let exact = stock.filter(|s| !s.is_empty());
    let mut top = match exact {
        Some(s) => s.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| f.z_local(p)).fold(f64::NEG_INFINITY, f64::max),
        None => stock_aabb
            .map_or(f64::NEG_INFINITY, |(min, max)| verify::box_top(&FixtureBox { min, max }, |p| f.z_local(p))),
    };
    if exact.is_some() && part_is_stock {
        return top;
    }
    if let Some((min, max)) = facet_bounds(part_facets) {
        top = top.max(verify::box_top(&FixtureBox { min, max }, |p| f.z_local(p)));
    }
    top
}

/// #5798: the stock mesh that [`tilted_stock_top`] may read vertex by
/// vertex: the setup's (or the carried) stock facets, else the source
/// itself when it is the stock - and only where the stock's mesh fidelity
/// is known, the same trust the turned-stock acquittal takes
/// (`stock_top_law::tilted_solid`).
pub(super) fn exact_stock<'a>(
    fidelity_known: bool,
    stock_facets: Option<&'a [Triangle]>,
    src_is_stock: bool,
    material_facets: &'a [Triangle],
) -> Option<&'a [Triangle]> {
    if !fidelity_known {
        return None;
    }
    stock_facets.or_else(|| src_is_stock.then_some(material_facets))
}

pub(super) fn facet_bounds(facets: &[Triangle]) -> Option<(Point3, Point3)> {
    let first = facets.first()?.a;
    let (mut lo, mut hi) = (first, first);
    for t in facets {
        for p in [t.a, t.b, t.c] {
            lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
    }
    Some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::{exact_stock, facet_bounds, tilted_stock_top};
    use crate::cl::TiltedFrame;
    use crate::geometry::{Point3, Triangle, cube};

    /// A box laid along the frame, from local `lo` to `hi`, placed in the
    /// world.
    fn laid(f: &TiltedFrame, lo: Point3, hi: Point3) -> Vec<Triangle> {
        cube(lo, hi).facets.iter().map(|t| Triangle::new(f.to_world(t.a), f.to_world(t.b), f.to_world(t.c))).collect()
    }

    /// The compound a 30 / b 20 frame (the tool axis off every machine
    /// axis) and a box laid along it: local -10..70 x -10..50 x -40..10.
    fn turned() -> (TiltedFrame, Vec<Triangle>) {
        let f = TiltedFrame::from_angles(Point3::new(0.0, 0.0, 0.0), 30.0, 20.0).expect("a frame");
        let stock = laid(&f, Point3::new(-10.0, -10.0, -40.0), Point3::new(70.0, 50.0, 10.0));
        (f, stock)
    }

    /// The turned box's own vertices give its top: local Z 10, where its
    /// world box reads far higher (the false `RapidInStock` of #5798).
    #[test]
    fn a_known_turned_stock_tops_at_its_own_face_not_its_world_box() {
        let (f, stock) = turned();
        let aabb = facet_bounds(&stock);
        let own = exact_stock(true, None, true, &stock);
        let exact = tilted_stock_top(&f, aabb, own, true, &stock);
        assert!((exact - 10.0).abs() < 1e-9, "the turned box's top is its own face: {exact}");
        let boxed = tilted_stock_top(&f, aabb, None, true, &stock);
        assert!(boxed > exact + 5.0, "its world box reads higher: {boxed}");
    }

    /// A stock whose mesh fidelity is unknown keeps the world box: an
    /// over-report, never a hide.
    #[test]
    fn an_unknown_stock_mesh_keeps_the_world_box() {
        let (f, stock) = turned();
        let aabb = facet_bounds(&stock);
        let own = exact_stock(false, None, true, &stock);
        assert!(own.is_none());
        let top = tilted_stock_top(&f, aabb, own, true, &stock);
        assert!(top > 15.0, "the box corners stand: {top}");
    }

    /// The exact stock never drops a part that stands above it: a model
    /// source keeps its part read beside the stock's own top.
    #[test]
    fn a_part_above_the_turned_stock_still_raises_the_top() {
        let (f, stock) = turned();
        let part = laid(&f, Point3::new(0.0, 0.0, 30.0), Point3::new(10.0, 10.0, 40.0));
        let own = exact_stock(true, Some(&stock), false, &part);
        let top = tilted_stock_top(&f, facet_bounds(&stock), own, false, &part);
        assert!(top >= 40.0 - 1e-9, "the part's top (local 40) is read: {top}");
    }
}
