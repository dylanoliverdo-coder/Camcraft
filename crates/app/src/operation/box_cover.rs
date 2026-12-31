//! An area that is over one box alone (#9281): the rapids at a copy of a pattern folder read no block there but that of the first place.
//!
//! Provenance: our own geometry (a point is in a box when it is between its sides).

use super::rapid_stack::Span;
use crate::geometry::{Point3, Triangle};
use crate::verify;

/// The block of the first place, when it is a box: all of an area over it is then in it. Its bottom and its top.
pub(super) fn covers(first: &[Triangle], area: Span) -> Option<(f64, f64)> {
    if !verify::closed_solids(&[first.to_vec()]) {
        return None;
    }
    let b = crate::setup_align::bounds(first.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    let corner = |p: Point3| {
        let at = |v: f64, lo: f64, hi: f64| (v - lo).abs() < super::rapid_copies::SAME || (v - hi).abs() < super::rapid_copies::SAME;
        at(p.x, b.min.x, b.max.x) && at(p.y, b.min.y, b.max.y) && at(p.z, b.min.z, b.max.z)
    };
    // Six times the volume of a closed shell with its corners there: a box, or less than one.
    let six: f64 = first.iter().map(|t| t.a.x * (t.b.y * t.c.z - t.b.z * t.c.y) - t.a.y * (t.b.x * t.c.z - t.b.z * t.c.x) + t.a.z * (t.b.x * t.c.y - t.b.y * t.c.x)).sum();
    let full = 6.0 * (b.max.x - b.min.x) * (b.max.y - b.min.y) * (b.max.z - b.min.z);
    let boxed = first.iter().all(|t| corner(t.a) && corner(t.b) && corner(t.c)) && (six.abs() - full).abs() <= 1e-9 * full;
    let [x0, y0, x1, y1] = area.0;
    (boxed && x0 >= b.min.x && y0 >= b.min.y && x1 <= b.max.x && y1 <= b.max.y).then_some((b.min.z, b.max.z))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bottom at Z0 adds nothing to the volume, so without it only the check for a closed shell refuses the box.
    #[test]
    fn a_block_with_no_bottom_covers_nothing() {
        let mut block = crate::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 30.0)).facets.to_vec();
        let (over, past) = (Span([-10.0, -10.0, 10.0, 10.0]), Span([40.0, -10.0, 51.0, 10.0]));
        assert_eq!(covers(&block, over), Some((0.0, 30.0)));
        assert_eq!(covers(&block, past), None, "past the end of the block");
        block.retain(|t| [t.a, t.b, t.c].iter().any(|p| p.z > 0.0));
        assert_eq!(block.len(), 10);
        assert_eq!(covers(&block, over), None, "no closed shell");
    }
}
