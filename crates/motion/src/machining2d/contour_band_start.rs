//! #9037: the start of a ring in a later depth band. The bands above can
//! have stayed down on the ring, or led in at a different place, so the
//! stock beside the ring stands several stepdowns high where this band
//! leads in and out. The leads (and the lane of a wall arc) are then cut
//! one stepdown at a time before the level itself is entered. The posted
//! cuts alone say what is open (`contour_avoid_stock`).
//!
//! Provenance: our own stepdown law of #8397 and #8529, on the wall side of
//! a whole-model contour; the inputs of issue #9037. No vendor material
//! consulted.

use crate::cl::{Move, MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::links::Link;

use super::arcs::push_segs;
use super::contour_arc_lane::{lane_open, lift_plane, rapid_top, stock_ceiling};
use super::contour_avoid_start::{RingCut, Stepped, slope_repeats};
use super::contour_avoid_stock::{Opened, stock_planes};
use super::contour_comp;
use super::contour_entry::{Engage, OpenedArc, flatten, say, wall_arc_to, wall_arc_top};
use super::contour_entry_arc::wall_arc_fit;
use super::contour_params::{ContourParams, Lead};
use super::contour_step::{Said, Step, engage_level};
use super::face::GenError;
use super::ring::dist;

/// Cut the leads of `c`, the first level of its ring in this band, one
/// stepdown at a time where the bands above left stock under them. `None`,
/// and nothing posted, where nothing is cut yet or the level is within one
/// stepdown of the opened stock. `begins`: `c` is the untabbed wall-side
/// start of its ring in this band. `first`: the tool stands at clearance.
#[allow(clippy::too_many_arguments)]
pub(super) fn open_band_start(
    b: &mut PathBuilder,
    eng: &Engage,
    c: &RingCut,
    begins: bool,
    opened: &mut Opened,
    (first, hop_z): (bool, f64),
    said: &mut Said,
    notes: &mut Vec<String>,
    arc: &mut Option<OpenedArc>,
) -> Result<Option<Stepped>, GenError> {
    // A tilted frame has stock over the entry's top that only `rapid_top`
    // knows: each descent of a pass stops its rapid over that (#4131).
    let raised = (rapid_top(eng.p) > eng.p.entry_top()).then(|| {
        let mut p = eng.p.clone();
        p.links.approach.material_top = Some(rapid_top(eng.p));
        p
    });
    let eng = &Engage { p: raised.as_ref().unwrap_or(eng.p), ..*eng };
    let p = eng.p;
    let (Some(&start), Some(&end)) = (c.poly.first(), c.poly.last()) else {
        return Ok(None);
    };
    if !begins || c.lead.is_empty() && c.out.is_empty() || b.moves().iter().all(|m| m.kind == MoveKind::Rapid) {
        return Ok(None);
    }
    opened.read(b.moves());
    // The stock proof reads a sloped cut at its higher end. A lead-in that a
    // band above cut on the same slope, one stepdown higher, left a ridge:
    // the dive over it (`Ridges::enter`) goes down that slope again (#8953).
    let slope = RingCut { arm: Entry3D::Plunge, lead_top: c.z + p.links.approach.lead_height, ..*c };
    let lead = if slope_repeats(b, &slope, p.stepdown) { Vec::new() } else { flatten(c.e2, c.lead) };
    // `wall_arc_to` steps a shut lane itself (#9058). The passes here can not
    // be compensated, so such a job reads its leads alone.
    let lane = if contour_comp::wanted(p) { Vec::new() } else { arc_lane(b.moves(), eng, c, first, hop_z) };
    let paths = [lead, flatten(end, c.out), lane];
    let paths: Vec<&[Point2]> = paths.iter().filter(|l| !l.is_empty()).map(Vec::as_slice).collect();
    let mut planes = stock_planes(opened, stock_ceiling(p), p.stepdown, p.tool_diameter * 0.5, &paths, c.z);
    planes.pop();
    if planes.is_empty() {
        return Ok(None);
    }
    // Whole stepdowns over the level, as `wall_arc_to` steps its lane: no
    // more passes, and none deeper than from the top of the stock down.
    let n = planes.len();
    planes = (1..=n).rev().map(|k| c.z + p.stepdown * k as f64).collect();
    if contour_comp::wanted(p) {
        return Err(contour_comp::refused_as(
            p,
            format!(
                "the ring at Z {:.3} leads in at ({:.3}, {:.3}) over stock that no depth band above cut",
                c.z, c.e2.x, c.e2.y
            ),
        )
        .with_ghost_moves(b.moves()));
    }
    say(
        notes,
        format!(
            "entry: the ring at Z {:.3} leads in at ({:.3}, {:.3}) where the depth bands above left stock - its leads are cut one stepdown at a time",
            c.z, c.e2.x, c.e2.y
        ),
    );
    let plane = if p.links.level == Link::Retract && !first { lift_plane(p, hop_z) } else { p.clearance_z };
    said.ridges.over = false; // these passes are flat, over no ridge
    let mut prev = None;
    for &z in &planes {
        let arced = c.arm == Entry3D::Arc
            && p.lead != Lead::None
            && !c.lead.is_empty()
            && wall_arc_to(b, eng, arc, c.e2, z, wall_arc_top(p, &[z], 0, lift_plane(p, hop_z)), 1, hop_z, c.lead.first()).is_ok();
        if !arced {
            let step = Step {
                arm: c.arm,
                e2: c.e2,
                z,
                prev_z: prev.unwrap_or(p.clearance_z),
                first: first && prev.is_none(),
                opened: false,
                inside: false,
                tabbed: false,
                lead_top: z,
                uncut: None,
                rzi: usize::from(prev.is_some()),
                shallow: false,
                traverse: Some(plane),
            };
            engage_level(b, eng, &step, c.lead, c.walk, said, arc);
        }
        said.ridges.lead_in(b, c.lead, c.e2, z, p.links.approach.lead_feed(p.feed));
        if dist(start, end) > 1e-6 {
            push_segs(b, c.walk, z, p.feed);
        }
        push_segs(b, c.out, z, p.feed);
        prev = Some(z);
    }
    Ok(prev.map(|prev_z| Stepped { prev_z, plane }))
}

/// The arm that enters a ring where a band starts it: the asked entry on the
/// path's first engagement, the wall arc where the transition is one, else
/// the asked entry again after another ring of the level (`ring_entry` reads
/// the same). `after_ring`: another ring was the last cut, at this level.
pub(super) fn band_arm(p: &ContourParams, first: bool, after_ring: bool) -> Entry3D {
    let arm = p.links.arm(p.entry);
    if first || after_ring && arm != Entry3D::Arc { p.entry } else { arm }
}

/// The line that the wall arc onto `c` comes down over: from `e2` back to the
/// start of the arc that `wall_arc_to` posts there. Empty where none is
/// asked or none fits, and where the posted cuts opened the lane by the rule
/// that `wall_arc_to` reads (`lane_open`): the arc then takes one stepdown
/// off all along, though the stock at its high end stands more than a
/// stepdown over the level.
fn arc_lane(moves: &[Move], eng: &Engage, c: &RingCut, first: bool, hop_z: f64) -> Vec<Point2> {
    let p = eng.p;
    // After another ring, only a transition Arc posts one; with no lead-in the
    // arc stands down (#3132).
    if band_arm(p, first, false) != Entry3D::Arc || p.lead == Lead::None {
        return Vec::new();
    }
    let cut = c.lead.first().or(c.walk.first());
    match wall_arc_fit(eng, c.e2, c.z, wall_arc_top(p, &[c.z], 0, lift_plane(p, hop_z)), cut) {
        Ok(arc) if !lane_open(moves, &arc, c.e2, c.z, stock_ceiling(p), p.stepdown) => vec![c.e2, arc.start],
        _ => Vec::new(),
    }
}
