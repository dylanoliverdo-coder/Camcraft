//! The keep-down level link of a whole ring beside a "Do not touch" item:
//! the tool stands on the ring's seam and goes down to the next level there.
//!
//! #9057: an item lower than the first level can take the room of the
//! lead-out from one level on, so that level's lead-out runs on a new line
//! over stock that no level above cut. A stay cannot cut that stock one
//! stepdown at a time, because it stands on the seam under it. Thus the
//! level does not stay down there: it is entered from above, where
//! `contour_avoid_start::step_to_start` steps it down as for each other link.
//!
//! #9096: the same holds for the ring itself. With Blend turns, an item near
//! a corner changes the blend that fits there from one level on, so the ring
//! of that level runs over a corner that no level above cut.
//! Provenance: our own stepdown law of #8397 and #8529 on the input of issue
//! #9057. No vendor material consulted.

use camcraft_sim::verify::AvoidSpec;

use crate::cl::PathBuilder;
use crate::geo2d::{Point2, Region};

use super::arcs::{Seg, push_segs};
use super::contour::{ContourParams, Side};
use super::contour_avoid_clip::{legal_regions, segs_clear_of};
use super::contour_avoid_piece::AvoidSink;
use super::contour_avoid_stock::stock_planes;
use super::contour_entry::{flatten, say};
use super::contour_link::{Stay, at_level_seam, push_stay};
use super::contour_stay_default::push_lead_out;
use super::face::GenError;
use super::fillet::Legal;

/// One level that is planned to stay down, as it was fitted.
pub(super) struct StayCut<'a> {
    pub stay: Stay,
    /// The plane of the level above, and the level itself.
    pub zp: f64,
    pub z: f64,
    pub poly: &'a [Point2],
    pub walk: &'a [Seg],
    pub out: &'a [Seg],
    /// Where the item keeps the tool out at the level itself.
    pub ko_cut: &'a Region,
    /// Does the level below stay down too?
    pub again: bool,
}

/// Go down from the seam onto `c` and cut it. `false`, nothing posted and the
/// reason named, where the level must be entered from above.
pub(super) fn stay_down(
    b: &mut PathBuilder,
    p: &ContourParams,
    base: &Region,
    avoid: &AvoidSpec,
    pad: f64,
    c: &StayCut,
    sink: &mut AvoidSink,
) -> Result<bool, GenError> {
    let (Some(&seam), Some(&end)) = (c.poly.first(), c.poly.last()) else {
        return Ok(false);
    };
    let ko_stay = avoid.keepout_region(c.z, c.zp, pad).map_err(GenError::Invalid)?;
    // #8250: a way out that the keep-out blocks here is blocked below too.
    let way_out = !c.again || segs_clear_of(end, c.out, c.ko_cut);
    let why = if sink.first_entry || !at_level_seam(b, c.zp, seam) {
        let at = b.at();
        format!("the tool stands at ({:.3}, {:.3}), not at the level start ({:.3}, {:.3})", at.x, at.y, seam.x, seam.y)
    } else if !match c.stay {
        Stay::Laps(_) => segs_clear_of(seam, c.walk, &ko_stay),
        Stay::Plunge | Stay::Arc => !ko_stay.contains(seam),
    } {
        format!("protected 'Do not touch' {} blocks the descent", avoid.names_list())
    } else if over_stock(b, p, &flatten(seam, c.walk), c.z, sink) {
        "the ring runs beside 'Do not touch' over stock that no level above cut".into()
    } else if way_out && over_stock(b, p, &flatten(end, c.out), c.z, sink) {
        "the lead-out runs beside 'Do not touch' over stock that no level above cut".into()
    } else {
        let inside = p.side == Side::Inside;
        let (_, room) = legal_regions(base, inside, &ko_stay, &ko_stay)?;
        let legal = Legal { region: &room, inside, air_left: Some(p.climb) };
        // `false`: `push_stay` named its own reason (#8330).
        let stays = push_stay(b, c.stay, c.poly, c.walk, c.zp, c.z, p, &legal, &mut sink.lead_notes);
        if stays {
            sink.first_entry = false;
            push_segs(b, c.walk, c.z, p.feed);
            if way_out {
                push_lead_out(b, Some(end), c.out, c.z, p.feed, c.again);
            }
        }
        return Ok(stays);
    };
    say(
        &mut sink.lead_notes,
        format!(
            "level link: no stay-down onto Z {:.3} at ({:.3}, {:.3}) - {why}; retract and re-enter there",
            c.z, seam.x, seam.y
        ),
    );
    Ok(false)
}

/// Does more than one stepdown of stock stand under the tool on `path` at `z`?
fn over_stock(b: &PathBuilder, p: &ContourParams, path: &[Point2], z: f64, sink: &mut AvoidSink) -> bool {
    sink.opened.read(b.moves());
    stock_planes(&sink.opened, super::contour_arc_lane::stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &[path], z).len() > 1
}
