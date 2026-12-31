//! A setup's own stock that nothing holds (#8378, `seat_check_own`): it moved out of
//! the only vise, or off the only block. At a stock that is taken over such a vise is a
//! spare one and a note. Here it is the fixture that did not follow the stock.
//!
//! - **Only when nothing has the stock.** A vise, a chuck or a mod vise that has it, and
//!   a known top under it, keep their own rules. A spare vise beside them is a note.
//! - **A fixture has the stock only where the stock is measured at it.** A tilted vise or
//!   chuck is not judged, so it must touch the stock to count.
//! - **An imported or drawn fixture, a strap clamp, a step block, or a plate that is not
//!   level, that can have it** makes this a warning: the document does not know what it
//!   holds.
//! - **A block that touches the stock is a stop**, not a lost seat.
//! - **No step seats it again**: the document does not say where the user wants it.
//!
//! Provenance: our own geometry over `held_stock`.

use super::{Finding, Level, NOT_CHECKED, Scene, Steel, carriers, has_seat, is_plain};
use crate::accessory::Accessory;
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::vise_grip::{self, around};

/// Over [`TOL`], and over the touch that `Held::heights` leaves out at the ends.
const NEAR: f64 = 3.0 * TOL;

fn grown(r: Range) -> Range {
    (r.0 - NEAR, r.1 + NEAR)
}

/// Does the box of `t` come to the stock, or touch it?
pub(super) fn meets(s: &Scene, t: &Steel) -> bool {
    let level = t.solid.is_some_and(|b| b.min.z <= s.all.max.z + NEAR && b.max.z >= s.all.min.z - NEAR);
    level && t.footprint().is_some_and(|(plan, f)| s.held.heights(&plan, (grown(f.0), grown(f.1))).is_some())
}

/// Where the stock must stand, seen from above: between the jaws, or over the top.
fn room(t: &Steel) -> Option<(Plan, Foot)> {
    match &t.def.vise {
        Some(p) => Some((Plan::of(&t.at)?, (around(0.0, p.width), vise_grip::jaws(p)))),
        None => t.footprint(),
    }
}

/// How far the stock stands beside `t`, seen from above; 0 where that is not a
/// distance along one of its sides.
fn beside(s: &Scene, t: &Steel) -> f64 {
    let far = || {
        let (plan, foot) = room(t)?;
        let turned = Plan::through(plan.world(0.0, 0.0), plan.world(0.0, 1.0))?;
        let across = s.held.faces(&plan, ALL, ALL).ok()??;
        // Across the turned frame runs against the first one's length.
        let along = s.held.faces(&turned, ALL, ALL).ok()?.map(|(lo, hi)| (-hi, -lo))?;
        let gap = |r: Range, on: Range| (on.0 - r.1).max(r.0 - on.1).max(0.0);
        Some(gap(foot.0, along).hypot(gap(foot.1, across)))
    };
    far().unwrap_or(0.0)
}

/// The fixture that can have the stock where the document does not know its seat: an
/// imported or drawn one, a strap clamp or a plate that is not level that touches it,
/// or a step block under it.
pub(super) fn perhaps<'a>(s: &'a Scene) -> Option<&'a Steel> {
    let can = |t: &&Steel| {
        let clamp = matches!(t.def.accessory, Some(Accessory::StrapClamp { .. }));
        let step = carriers::carry(&t.def) == carriers::Carry::Unknown && carriers::under_the_piece(s, t);
        (is_plain(&t.def) || clamp || angle_plate(t) || step) && meets(s, t)
    };
    s.tagged.iter().find(can)
}

/// The words of a warning where `o` can have the stock that a fixture lost.
pub(super) fn can_hold(what: &str, o: &Steel) -> String {
    format!("{what}. '{}' can hold the stock, but the document does not know its seat. Check what holds the stock", o.name)
}

/// Does the stock lie on the known top of `t`, with no gap?
pub(super) fn lies_on(s: &Scene, t: &Steel) -> bool {
    carriers::under_the_piece(s, t) && carriers::gap_over_top(s, t).is_some_and(|(_, gap)| gap.abs() <= s.held.tol)
}

/// Is it a plate that is not level? The stock can be bolted to it as to a wall.
fn angle_plate(t: &Steel) -> bool {
    t.def.plate.plate.is_some() && Plan::of(&t.at).is_none()
}

/// Hold each fixture with a seat that has lost the stock, when nothing has it.
/// `holders`: the vises, chucks and mod vises that have it.
pub(super) fn judge(s: &Scene, holders: &[String], out: &mut Vec<Finding>) {
    // A known top under it that touches it, or that holds the post for its gap.
    let under = |t: &Steel| carriers::has_top(&t.def) && carriers::under_the_piece(s, t);
    let known = |t: &Steel| lies_on(s, t) || (under(t) && out.iter().any(|f| f.fixture == t.name && f.level == Level::Hold));
    if !holders.is_empty() || s.tagged.iter().any(known) {
        return;
    }
    let perhaps = perhaps(s);
    for t in s.tagged.iter().filter(|t| has_seat(&t.def)) {
        let in_a_vise = s.tagged.iter().any(|v| v.name != t.name && carriers::in_vise(t, v));
        let stop = t.def.accessory.is_some() && meets(s, t);
        // Steel in the stock has its own words.
        let named = out.iter().any(|f| f.fixture == t.name && f.level == Level::Hold && f.kind == super::inside::IN_THE_STOCK);
        if in_a_vise || stop || named || under(t) {
            continue;
        }
        out.retain(|f| f.fixture != t.name);
        let chuck = t.def.accessory.as_ref().is_some_and(crate::accessory::chuck::is_chuck);
        let place = if t.def.vise.is_some() || chuck { "between its jaws" } else { "on it" };
        let mut what = format!("the stock does not stand {place}");
        let far = beside(s, t);
        if far > TOL {
            what.push_str(&format!(": it is {far:.3} mm beside that place"));
        }
        let mut f = s.hold(&t.name);
        if angle_plate(t) && meets(s, t) {
            f.what = "it is not level and stands at the stock: the stock can be bolted to it, but its seat is not checked. Check what holds the stock".into();
            (f.level, f.kind) = (Level::Unchecked, NOT_CHECKED);
        } else if let Some(o) = perhaps {
            f.what = can_hold(&what, o);
            (f.level, f.kind) = (Level::Unchecked, NOT_CHECKED);
        } else {
            f.what = format!("{what}, and nothing else holds the stock");
            f.refusal = Some("fit it to the stock, or move it there".into());
        }
        out.push(f);
    }
}
