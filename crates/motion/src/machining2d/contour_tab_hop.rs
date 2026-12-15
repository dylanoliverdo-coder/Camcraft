//! Tab-to-tab hop clearance and dive (#3685, #3678), split out of
//! `contour_link` to keep `contour_link.rs` within the 400-line law.
//!
//! Provenance: our own multi-depth tab-window transition law; no vendor
//! material consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::FeedStart;

use super::axial_entry::plunge_contour;
use super::contour::ContourParams;
use super::contour_link::guard;

/// Clearance above a tab's top for a tab-to-tab hop (#3685).
pub const TAB_HOP_CLEARANCE: f64 = 1.0;

/// Height tolerance of the low-hop tests (the same as `contour_peck`'s).
const Z_EPS: f64 = 1e-6;

/// Tab-hop height for a tabbed level: `tab_top + TAB_HOP_CLEARANCE`, capped
/// at the level's `hop_z` so a tab near the top never rises above clearance (#3685).
#[must_use]
fn tab_hop_z(p: &ContourParams, hop_z: f64) -> f64 {
    (p.bottom_z + p.tab_height + TAB_HOP_CLEARANCE).min(hop_z)
}

/// True when the low hop may carry the rapid chord `from -> to`: `uncut`
/// is present, `feed_start` is `Auto` (explicit `FeedStart` governs the dive
/// and repeat pecks), and the whole closed chord is proved clear at
/// `low_hop` (`chord_covered`), not only sample points on it.
fn chord_clear_at_low_hop(b: &PathBuilder, p: &ContourParams, from: Point2, to: Point2, low_hop: f64, uncut: Option<f64>) -> bool {
    if p.links.approach.feed_start != FeedStart::Auto {
        return false;
    }
    let Some(u) = uncut else {
        return false;
    };
    if from == to {
        let r = p.tool_diameter * 0.5;
        return super::contour_peck::disc_floor(b.moves(), from, r, u) <= low_hop + Z_EPS;
    }
    chord_covered(b.moves(), from, to, low_hop, u)
}

/// True when earlier straight, flat feeds at or below `low_hop`, with the
/// tool centre on the chord's own axis-aligned line, cover the closed chord
/// `[from, to]` with no gap. The tool disc then swept the whole band the
/// rapid passes through, so no part feature can stand in it. A chord that
/// is not axis-aligned, or any gap, is not proved: the caller stays at
/// `hop_z` (#3685 review: sampled chords miss narrow features).
fn chord_covered(moves: &[Move], from: Point2, to: Point2, low_hop: f64, uncut: f64) -> bool {
    // (line coordinate, coordinate along the line) of a point.
    let key: fn(Point2) -> (f64, f64) = if from.y == to.y {
        |q| (q.y, q.x)
    } else if from.x == to.x {
        |q| (q.x, q.y)
    } else {
        return false;
    };
    let (line, a) = key(from);
    let (_, b) = key(to);
    let (lo, hi) = (a.min(b), a.max(b));
    let mut spans: Vec<(f64, f64)> = moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z)
        .filter(|m| m.to.z <= low_hop + Z_EPS && m.to.z < uncut - Z_EPS)
        .filter_map(|m| {
            let (l0, s0) = key(Point2::new(m.from.x, m.from.y));
            let (l1, s1) = key(Point2::new(m.to.x, m.to.y));
            (l0 == line && l1 == line).then(|| (s0.min(s1), s0.max(s1)))
        })
        .filter(|&(s, e)| e >= lo && s <= hi)
        .collect();
    spans.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut reach = lo;
    for (s, e) in spans {
        if s > reach {
            return false;
        }
        reach = reach.max(e);
        if reach >= hi {
            return true;
        }
    }
    false
}

/// Tab window to tab window: up over the tab, across, down (pecked where
/// the dive would go deep under the disc, #3678: `uncut` is
/// `contour_peck::uncut_floor`). The low hop is never below the plane the
/// dive starts from (`lead_top`) or the tool's own height: then the feed up
/// and the dive keep `hop_z`, and no plunge moves up (#3685 review).
pub(super) fn tab_window_dive(b: &mut PathBuilder, p: &ContourParams, e2: Point2, hop_z: f64, lead_top: f64, uncut: Option<f64>) {
    let low_hop = tab_hop_z(p, hop_z);
    let cur = b.at();
    let from = Point2::new(cur.x, cur.y);
    let above_dive = low_hop >= lead_top - Z_EPS && low_hop >= cur.z - Z_EPS;
    let hop_z = if above_dive && chord_clear_at_low_hop(b, p, from, e2, low_hop, uncut) { low_hop } else { hop_z };
    b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, hop_z), Some(p.feed));
    b.push(MoveKind::Rapid, Point3::new(e2.x, e2.y, hop_z), None);
    guard(b, p, e2, lead_top, p.entry_top(), "the dive past a tab");
    let pf = p.plunge_feed;
    super::contour_peck::dive(b, p, e2, lead_top, uncut, hop_z, pf, |b, d| plunge_contour(b, p, e2, d, pf));
}
