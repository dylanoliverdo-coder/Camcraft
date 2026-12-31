//! Law (d4), #5681: an axial descent read against the real stock - the
//! thin flange or skirt the stock's sliced prism footprint misses (#5681),
//! and, for a feed plunge of a tool that is not centre-cutting, the whole
//! stock under its disc (#7469). The real stock is read along vertical
//! lines through the tool disc (the winding rule of a closed solid's
//! faces, computational geometry textbook material) on our own rest
//! model; no vendor source.
//!
//! The rapid law (d) reads the stock as the prism of [`VerifyContext::stock`]:
//! a sample outside that footprint is air to it. Where the context names
//! the thin stock it misses ([`ThinStock`]), a rapid that goes down into
//! metal there is convicted [`Warning::RapidInStock`]. A feed plunge of a
//! tool that is not centre-cutting is read against the whole stock: the
//! missed zone with the rapid's own disc (main's verdict, no rim margin)
//! and the prism footprint with a margin disc ([`FEED_RIM_MARGIN`]). Metal
//! the cuts before it left standing ([`Rest::surface_before`]) between the
//! move's start and its tip convicts [`Warning::CenterCutPlunge`], the
//! tool having no edge at its centre to cut that metal. The margin keeps
//! the sliver a Zigzag row leaves at the wall hand-off from conviction
//! (#7469 pre-check), and only in the prism footprint - a flange in the
//! missed zone keeps main's stricter reading. A rapid reads the missed
//! zone only (law (d) has its say over the prism footprint), so a
//! centre-cutting tool's verdicts of a prism stock stay byte-identical.

use super::laws::xy;
use super::probe::Cutter;
use super::rapids::footprint;
use super::rest::Rest;
use super::types::{Mode, VerifyContext, Warning};

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;

/// The real stock law (d4) reads (#5681, #7469).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinStock<'a> {
    /// The stock solid, in the path's frame (a closed mesh).
    pub facets: &'a [Triangle],
    /// The stock's silhouette less its sliced footprint: the zone a rapid
    /// reads. `None` is a prism stock (a box, a cylinder, any prism) -
    /// law (d) reads its footprint and nothing is missed; a feed plunge
    /// of a tool that is not centre-cutting still reads the whole stock
    /// (#7469).
    pub missed: Option<&'a Region>,
    /// Whether the tool cuts at its centre: one that does may plunge into
    /// stock, one that does not (a face mill) may not.
    pub center_cutting: bool,
}

/// The stock depth (mm) a descent may graze before it is convicted.
pub(super) const GRAZE: f64 = 0.01;
/// The rim margin (mm) a feed descent's prism read keeps clear of the
/// stock, wider than the planner's own wall margin: a Zigzag Pocket's
/// rows end 0.01 mm short of the wall in X and in Y (0.0142 mm across),
/// so the wall pass's dive at its start stands on a sliver of at most
/// that width which no row reached. Convicting that sliver refuses
/// programs that post on `main` (#7469 pre-check, measured). A real
/// plunge into standing stock is far wider than the margin removes: the
/// dive of #7469 still stands 3.60 mm2 of metal at this margin. The
/// margin is the prism footprint's alone (#7469 review): the missed
/// zone is read with the rapid's disc, no margin (main's verdict).
pub(super) const FEED_RIM_MARGIN: f64 = 0.02;
/// A tiny fixed offset of each vertical line, off the mesh's edges and
/// vertices, so the crossing count is read off faces only.
const JITTER: (f64, f64) = (1.3e-7, 2.9e-7);

/// Law (d4), the module law: [`Warning::RapidInStock`] for a rapid and
/// [`Warning::CenterCutPlunge`] for a feed plunge of a tool that is not
/// centre-cutting, at most one per move.
pub(super) fn thin_stock(path: &Toolpath, cx: &VerifyContext, rest: &Rest, cutter: &Cutter, warns: &mut Vec<Warning>) {
    let Some(ts) = cx.thin_stock else { return };
    if cx.mode != Mode::Area {
        return;
    }
    // A centre-cutting tool reads the missed zone only, for its rapids.
    // A tool that is not centre-cutting also reads every feed descent
    // against the whole stock, missed zone and prism footprint alike
    // (#7469).
    if ts.center_cutting && ts.missed.is_none_or(Region::is_empty) {
        return;
    }
    let d = cx.tool.radius - cx.tightened(cx.gouge_tol);
    // A feed descent reads a disc whose rim margin is at least
    // [`FEED_RIM_MARGIN`], never wider than the rapid's read: the
    // planner's own wall hand-off leaves a sliver no row reached, and
    // convicting it would refuse programs that post (#7469).
    let d_feed = cx.tool.radius - cx.tightened(cx.gouge_tol).max(FEED_RIM_MARGIN);
    for (i, m) in path.moves.iter().enumerate() {
        let rapid = m.kind == MoveKind::Rapid;
        if !rapid && ts.center_cutting {
            continue;
        }
        let (a, b) = (xy(&m.from), xy(&m.to));
        let axial = m.arc.is_none() && (b.x - a.x).hypot(b.y - a.y) <= cx.z_tol;
        // #9360: law (d) can have named the rapid already.
        if !axial || m.to.z >= m.from.z - cx.z_tol || (rapid && warns.contains(&Warning::RapidInStock { at: i })) {
            continue;
        }
        // The read is split by zone (#7469 review): the missed zone is
        // judged with the rapid's own disc `d` - main's verdict, no rim
        // margin - and the prism footprint with the feed's margin disc.
        // Two footprint calls, one per zone: filtering one call's
        // samples by zone would move the rim-sliver pin's geometry.
        let read = |disc: f64, in_missed: bool| {
            footprint(b, disc).any(|(q, rho)| {
                if ts.missed.is_some_and(|r| r.contains(q)) != in_missed {
                    return false;
                }
                let tip = m.to.z + cutter.lift_at(rho);
                let top = m.from.z.min(rest.surface_before(q, i));
                metal_between(ts.facets.iter(), q, tip, top)
            })
        };
        let hit = read(d, true) || (!rapid && read(d_feed, false));
        if hit {
            warns.push(if rapid { Warning::RapidInStock { at: i } } else { Warning::CenterCutPlunge { at: i } });
        }
        if rest.law_failed() {
            return;
        }
    }
}

/// Whether the solid `facets` holds more than [`GRAZE`] of metal on the
/// vertical line through `q` between `lo` and `hi`. Metal is where the
/// winding count of the faces crossed below is not zero (a down-facing
/// face enters metal going up, an up-facing one leaves it): shells that
/// overlap (a flange modelled through a column) read as their union, and
/// a mesh turned inside out (every facet reversed, count 0, -1, 0) reads
/// its metal all the same. A line whose count does not close (an open
/// mesh) reads metal over its whole crossed span - it fails closed.
pub(super) fn metal_between<'a>(facets: impl Iterator<Item = &'a Triangle>, q: Point2, lo: f64, hi: f64) -> bool {
    if !(lo.is_finite() && hi.is_finite()) || hi - lo <= GRAZE {
        return false;
    }
    let (x, y) = (q.x + JITTER.0, q.y + JITTER.1);
    let mut zs: Vec<(f64, i32)> = facets.filter_map(|t| crossing(t, x, y)).collect();
    zs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut count, mut from, mut spans) = (0i32, f64::NAN, Vec::new());
    for &(z, s) in &zs {
        let was = count;
        count += s;
        if was == 0 && count != 0 {
            from = z;
        } else if was != 0 && count == 0 {
            spans.push((from, z));
        }
    }
    if count != 0 {
        spans = zs.first().zip(zs.last()).map(|(s, e)| vec![(s.0, e.0)]).unwrap_or_default();
    }
    spans.iter().any(|&(s, e)| e.min(hi) - s.max(lo) > GRAZE)
}

/// The Z where the vertical line through `(x, y)` crosses `t`, and +1
/// for a down-facing face (going up, the line enters metal there) or -1
/// for an up-facing one (barycentric test in XY; a vertical facet is
/// never crossed).
fn crossing(t: &Triangle, x: f64, y: f64) -> Option<(f64, i32)> {
    let (a, b, c) = (t.a, t.b, t.c);
    let den = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
    if !den.is_finite() || den.abs() < 1e-18 {
        return None;
    }
    let u = ((b.y - c.y) * (x - c.x) + (c.x - b.x) * (y - c.y)) / den;
    let v = ((c.y - a.y) * (x - c.x) + (a.x - c.x) * (y - c.y)) / den;
    let w = 1.0 - u - v;
    if !(u >= 0.0 && v >= 0.0 && w >= 0.0) {
        return None;
    }
    let z = u * a.z + v * b.z + w * c.z;
    // The XY winding of (a, b, c) is the sign of the face normal's Z.
    let up = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.0;
    z.is_finite().then_some((z, if up { -1 } else { 1 }))
}
