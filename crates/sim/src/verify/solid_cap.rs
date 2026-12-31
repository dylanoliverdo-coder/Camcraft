//! The one guard of law (c)'s stock-solid acquittal (#4816, #5645 review) - the ray bound of `stock_top_shell` (a closed surface covers every plan point it encloses) read over the band's own column, with the model excess of #864/#904; our own reading, no vendor material consulted.
//!
//! A stock conviction from the corner cap is dropped only when every
//! reach point's band disc stands above the stock solid. That reading
//! is a proof only when all of these hold, and a doubt on any of them
//! keeps the hit:
//!
//! - the solids are every solid the cap was raised over (#5645 review:
//!   the stock and the part - a part taller than its stock is material
//!   over the slab), and there is at least one;
//! - each solid is one closed, outward shell with finite vertices
//!   (`stock_top_shell::closed_shell`): an open or corrupt mesh reads a
//!   missing facet as air, and one such solid voids the whole proof;
//! - the model excess is a finite, non-negative length: the material may
//!   stand that far outside its facets, sideways and upward;
//! - the move has reach points: an empty list proves nothing;
//! - the disc is the band's column - its centre is the tip plus the
//!   column's offset, the same centre the samples were read at - grown
//!   by the band growth and the excess;
//! - the highest top of any solid in that disc, raised by the excess,
//!   is at or below the band's lowest rim. A disc that meets no solid
//!   reads nothing, and is no proof.

use super::prior_leave::part_top_in_disc;
use super::sample_batch::Column;
use super::stock_top_shell::closed_shell;
use crate::geo2d::Point2;
use crate::geometry::Triangle;

/// The solids under the cap that passed the gate, with the excess they
/// are read at.
pub(super) struct SolidCap<'a> {
    solids: &'a [&'a [Triangle]],
    excess: f64,
}

impl<'a> SolidCap<'a> {
    /// The cap of `solids`, or `None` when there is no solid, or a solid
    /// or the excess cannot carry the proof (module doc). One shell walk
    /// of each solid for each call.
    pub(super) fn of(solids: &'a [&'a [Triangle]], excess: f64) -> Option<Self> {
        if solids.is_empty() || !(excess.is_finite() && excess >= 0.0) || !solids.iter().all(|s| closed_shell(s)) {
            return None;
        }
        Some(Self { solids, excess })
    }

    /// Whether the band column `col` stands above every solid at every
    /// reach point `(tip, z)`. A reading that misses all the solids is
    /// no proof, and it answers `false`.
    pub(super) fn clears(&self, pts: &[(Point2, f64)], col: &Column, grow: f64) -> bool {
        let rho = col.r_band + grow + self.excess;
        if pts.is_empty() || !rho.is_finite() {
            return false;
        }
        pts.iter().all(|&(p, z)| {
            let h0 = z + col.lo - col.dip;
            let (x, y) = (p.x + col.offx, p.y + col.offy);
            // `part_top_in_disc` answers finite heights only.
            let top = self.solids.iter().filter_map(|s| part_top_in_disc(s, x, y, rho)).reduce(f64::max);
            h0.is_finite() && top.is_some_and(|top| top + self.excess <= h0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SolidCap;
    use crate::geo2d::Point2;
    use crate::geometry::{Point3, Triangle};
    use crate::verify::sample_batch::Column;

    /// A closed, outward box.
    fn boxed(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let p = |x: bool, y: bool, z: bool| {
            Point3::new(if x { hi.x } else { lo.x }, if y { hi.y } else { lo.y }, if z { hi.z } else { lo.z })
        };
        let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
        [
            quad(p(false, false, false), p(false, true, false), p(true, true, false), p(true, false, false)),
            quad(p(false, false, true), p(true, false, true), p(true, true, true), p(false, true, true)),
            quad(p(false, false, false), p(true, false, false), p(true, false, true), p(false, false, true)),
            quad(p(false, true, false), p(false, true, true), p(true, true, true), p(true, true, false)),
            quad(p(false, false, false), p(false, false, true), p(false, true, true), p(false, true, false)),
            quad(p(true, false, false), p(true, true, false), p(true, true, true), p(true, false, true)),
        ]
        .concat()
    }

    fn column(offy: f64) -> Column {
        Column { offx: 0.0, offy, r_band: 6.0, lo: 10.0, dip: 0.0 }
    }

    fn stock() -> Vec<Triangle> {
        boxed(Point3::new(-40.0, -40.0, -20.0), Point3::new(40.0, 40.0, 9.5))
    }

    #[test]
    fn a_closed_solid_below_the_rim_clears_and_every_doubt_keeps_the_hit() {
        let solid = stock();
        let pts = [(Point2::new(0.0, 0.0), 0.0)];
        let solids: [&[Triangle]; 1] = [&solid];
        let cap = |e: f64| SolidCap::of(&solids, e);
        assert!(cap(0.0).is_some_and(|c| c.clears(&pts, &column(0.0), 0.0)), "top 9.5 under rim 10");
        // No reach point proves nothing.
        assert!(cap(0.0).is_some_and(|c| !c.clears(&[], &column(0.0), 0.0)));
        // The stock may stand 2 mm above its facets: 11.5 over the rim.
        assert!(cap(2.0).is_some_and(|c| !c.clears(&pts, &column(0.0), 0.0)));
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            assert!(cap(bad).is_none(), "excess {bad} is no length");
        }
        assert!(SolidCap::of(&[], 0.0).is_none());
        // A disc that misses the solid reads nothing, and keeps the hit.
        assert!(cap(0.0).is_some_and(|c| !c.clears(&pts, &column(500.0), 0.0)));
    }

    #[test]
    fn an_open_or_corrupt_solid_is_no_cap() {
        let mut open = stock();
        open.truncate(10);
        assert!(SolidCap::of(&[&open], 0.0).is_none(), "a missing face");
        let mut nan = stock();
        nan[2].a.z = f64::NAN;
        assert!(SolidCap::of(&[&nan], 0.0).is_none(), "a NaN vertex");
        assert!(SolidCap::of(&[&[]], 0.0).is_none(), "no facets");
    }

    /// The disc is the column's, not the tip's. A low solid under the tip
    /// says nothing of a column that stands 25 mm away: the reading
    /// misses, and the hit stays.
    #[test]
    fn the_disc_is_read_at_the_column_centre() {
        let solid = boxed(Point3::new(-10.0, -10.0, -20.0), Point3::new(10.0, 10.0, 9.5));
        let pts = [(Point2::new(0.0, 0.0), 0.0)];
        assert!(SolidCap::of(&[&solid], 0.0).is_some_and(|c| !c.clears(&pts, &column(-25.0), 0.0)));
    }

    /// #5645 review: a part taller than its stock. The slab's top (9.5)
    /// is under the rim (10), and the part's top (30) is not: the highest
    /// solid in the disc is the reading, in either order. A column over
    /// the slab alone, 30 mm from the part, still clears.
    #[test]
    fn the_highest_solid_in_the_disc_is_the_reading() {
        let (slab, part) = (stock(), boxed(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 30.0)));
        let pts = [(Point2::new(0.0, 0.0), 0.0)];
        for solids in [[&slab[..], &part[..]], [&part[..], &slab[..]]] {
            let cap = SolidCap::of(&solids, 0.0);
            assert!(cap.as_ref().is_some_and(|c| !c.clears(&pts, &column(0.0), 0.0)), "the part stands over the rim");
            assert!(cap.as_ref().is_some_and(|c| c.clears(&pts, &column(30.0), 0.0)), "only the slab is under this column");
            // Clear of the slab too: no solid is read, and the hit stays.
            assert!(cap.is_some_and(|c| !c.clears(&pts, &column(500.0), 0.0)));
        }
    }

    /// One open solid in the list voids the proof, whatever the other is.
    #[test]
    fn one_open_solid_in_the_list_is_no_cap() {
        let (slab, mut open) = (stock(), boxed(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 5.0)));
        assert!(SolidCap::of(&[&slab, &open], 0.0).is_some(), "both closed");
        open.truncate(10);
        assert!(SolidCap::of(&[&slab, &open], 0.0).is_none(), "the second is open");
        assert!(SolidCap::of(&[&open, &slab], 0.0).is_none(), "the first is open");
        assert!(SolidCap::of(&[&slab, &[]], 0.0).is_none(), "a solid with no facets");
    }
}
