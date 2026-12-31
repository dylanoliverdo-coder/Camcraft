//! #7117: the ride over a tab between two cuts of a tabbed level - up to
//! the tab top, along the ring over the tab, down after it - so the level
//! is one pass with no retract and no new lead-in for each tab.
//!
//! Provenance: our own tab traverse on the level's tool-centre ring
//! (general CAM tab practice: the tool lifts over the tab and comes down
//! after it); no vendor material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arcs::{fit_arcs_sided, push_segs};
use super::axial_entry::plunge_contour;
use super::contour::ContourParams;
use super::contour_link::guard;
use super::contour_tab_hop::tab_window_dive;
use super::ring::Ring;

/// How near (mm) the tool must stand to the ring at the end of the cut
/// before the tab for the ride to start there.
const ON_RING: f64 = 1e-6;

/// How far (mm) the ride stands above the tab top. The whole ring was cut
/// at the tab top already, so the ride is in air either way; at the same
/// height its arcs would retrace that cut on other chords, which the
/// verify crossing law reads as a crossing.
pub const TAB_RIDE_LIFT: f64 = 0.05;

/// The link over the tab from the end of the cut before it (ring arc
/// position `from`) to the start of the cut after it (`to`, standing at
/// `e2`) on the level `z`. The tool feeds up to just above the tab top
/// (`TAB_RIDE_LIFT`), follows the ring at that height - over the path the whole
/// ring took at the tab top level (`ContourParams::ring_levels`), so it
/// crosses only cleared air - and plunges at `e2`, pecked as the hop's dive
/// is (`uncut`, `contour_peck::uncut_floor`). A tool that does not stand on
/// the ring at `from` (the cut before it was too short to walk), a ring not
/// cut whole at the tab top (not one of its `levels`: a tab as tall as the
/// cut), or a ride height outside `z ..= hop_z`, takes the hop
/// (`tab_window_dive`, its dive stopping at `lead_top`) instead.
#[allow(clippy::too_many_arguments)]
pub(super) fn tab_ride(
    b: &mut PathBuilder,
    p: &ContourParams,
    ring: &Ring,
    (from, to): (f64, f64),
    e2: Point2,
    (z, lead_top): (f64, f64),
    (hop_z, levels): (f64, &[f64]),
    uncut: Option<f64>,
    air_left: Option<bool>,
) {
    let cur = b.at();
    let start = ring.at(from);
    // The same sum as `ContourParams::ring_levels`: the whole ring was cut
    // at the tab top only when that is one of its levels.
    let top = p.bottom_z + p.tab_height;
    let whole = levels.iter().any(|q| q.to_bits() == top.to_bits());
    let on = (cur.x - start.x).hypot(cur.y - start.y) <= ON_RING && (cur.z - z).abs() <= ON_RING;
    let ride = top + TAB_RIDE_LIFT;
    if !(on && whole && top >= z && ride <= hop_z && ring.len > 0.0) {
        tab_window_dive(b, p, e2, hop_z, lead_top, uncut);
        return;
    }
    b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, ride), Some(p.feed));
    let over = ring.arc_between(from, from + (to - from).rem_euclid(ring.len));
    push_segs(b, &fit_arcs_sided(&over, p.tolerance, air_left), ride, p.feed);
    b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, ride), Some(p.feed));
    guard(b, p, e2, z, p.entry_top(), "the dive after a tab");
    let pf = p.plunge_feed;
    super::contour_peck::dive(b, p, e2, z, uncut, top, pf, |b, d| plunge_contour(b, p, e2, d, pf));
}
