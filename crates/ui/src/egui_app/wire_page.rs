//! The operation page: the Wire Contour's fields (#532) - the side and
//! the start hole on Geometry, the two workpiece planes on Heights, the
//! machine's condition on Passes, and the taper angle (#536) and the
//! 4-axis block (#537: the pairing rule, the twist tolerance and the
//! sync pairs as numbers; #1170: where the wire stands off, and the
//! verify tolerance) and the compensation mode (#4243) on Geometry.
//! Every value edits the page draft;
//! Apply rides the command history (EditOperationParams, undoable),
//! whose door refuses a condition the machine does not state. No Feeds
//! tab: a wire cut states no feed - the control's generator sets it.
//!
//! A minimal page: the tab law wants every kind's sections drawn, so
//! the fields exist. Picking the start hole in the viewport and the
//! wire EDM's own page layout are #535.
//!
//! Provenance: our own UI over our own wire parameters (general wire
//! EDM practice, cited in `motion::wire_edm`); no vendor text.

use super::fields::*;
use camcraft_app::links::Compensation;
use camcraft_app::operation::{
    WireContourOp, WireFourAxis, WirePairingRule, WireSide, WireSkim, WireSyncPair, WireTabs, WireWidening, SKIMS_MAX,
};

#[cfg(test)]
#[path = "wire_page_tests.rs"]
pub(super) mod tests;

const SIDES: [&str; 5] = [
    "Die - the wire runs inside the profile",
    "Punch - the wire runs outside the profile",
    "Left - an open run's kerf left of travel",
    "Right - an open run's kerf right of travel",
    "Centre - a slit along the run's line (the kerf burns both sides)",
];
const SIDE_OF: [WireSide; 5] = [WireSide::Die, WireSide::Punch, WireSide::Left, WireSide::Right, WireSide::Centre];
const PAIRINGS: [&str; 2] = ["By arc length from the start hole", "By sync points"];
const WIDENINGS: [&str; 2] = ["Only where the surface twists", "The same all round"];
const COMPS: [&str; 3] = ["In computer (offset path)", "In control (G41/G42)", "Wear (G41/G42)"];
const COMP_OF: [Compensation; 3] = [Compensation::Computer, Compensation::Control, Compensation::Wear];

/// #4243: the offset mode, and the command door's own refusal under it
/// while the draft holds a setting that the control's offset cannot ride.
fn compensation_field(ui: &mut Ui, p: &mut WireContourOp) {
    let mut ci = COMP_OF.iter().position(|c| *c == p.compensation).unwrap_or(0);
    prop_row(ui, "Compensation", |ui| combo(ui, "wire.comp", &mut ci, &COMPS));
    p.compensation = COMP_OF.get(ci).copied().unwrap_or_default();
    hint(ui, "in computer: the wire-centre path is posted; in control: the part contour is posted under G41 / G42 and each register holds its pass's kerf offset; wear: the wire-centre path is posted under G41 / G42 and the register holds only the wear delta");
    // #6300: the state word only; the reason is an Issues row (edm_reasons).
    if operation::wire_comp::refusal(p).is_some() {
        consequence(ui, "Not allowed with these settings - see Issues");
    }
}

/// Keep a removed machine condition visible until the user chooses another.
fn condition_field(ui: &mut Ui, label: &str, condition: &mut String, ids: &[String]) {
    let mut names = vec!["(none chosen)".to_owned()];
    names.extend(ids.iter().cloned());
    let mut idx = ids.iter().position(|i| i == condition).map_or(0, |i| i + 1);
    if idx == 0 && !condition.is_empty() {
        names.push(format!("{condition} (not stated by the machine)"));
        idx = names.len() - 1;
    }
    let was = idx;
    prop_row(ui, label, |ui| combo_owned(ui, label, &mut idx, &names));
    if idx != was {
        *condition = idx.checked_sub(1).and_then(|i| ids.get(i)).cloned().unwrap_or_default();
    }
}

fn skim_fields(ui: &mut Ui, skims: &mut Vec<WireSkim>, ids: &[String]) {
    let len = skims.len();
    let mut remove = None;
    let mut swap = None;
    for (i, skim) in skims.iter_mut().enumerate() {
        let n = i + 1;
        condition_field(ui, &format!("Skim {n} condition"), &mut skim.condition, ids);
        check_row(ui, &format!("Skim {n} reverse"), &mut skim.reverse);
        prop_row(ui, &format!("Skim {n} order"), |ui| {
            ui.vertical(|ui| {
                if button_enabled(ui, i > 0, format!("Move skim {n} up")).clicked() {
                    swap = Some((i, i.saturating_sub(1)));
                }
                if button_enabled(ui, n < len, format!("Move skim {n} down")).clicked() {
                    swap = Some((i, n));
                }
                if button(ui, format!("Remove skim {n}")).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        skims.remove(i);
    } else if let Some((a, b)) = swap {
        skims.swap(a, b);
    }
    prop_row(ui, "Skim passes", |ui| {
        if button_enabled(ui, skims.len() < SKIMS_MAX, "Add skim").clicked() {
            skims.push(WireSkim { condition: String::new(), reverse: false });
        }
    });
    hint(ui, "skims run in list order after the rough cut; choose each pass's condition from the machine, and reverse its travel if required");
}

fn tab_fields(ui: &mut Ui, u: Unit, tabs: &mut Option<WireTabs>, ids: &[String]) {
    let mut on = tabs.is_some();
    check_row(ui, "Hold with tabs", &mut on);
    if !on {
        *tabs = None;
        return;
    }
    let t = tabs.get_or_insert_with(WireTabs::default);
    let mut stated = t.count.is_some();
    check_row(ui, "Tab count stated", &mut stated);
    if stated {
        let count = t.count.get_or_insert(1);
        prop_row(ui, "Tab count", |ui| drag_row(ui, count, 0..=u32::MAX, super::fields::numeric::Field::new(1.0)));
    } else {
        t.count = None;
    }
    let mut stated = t.width.is_some();
    check_row(ui, "Tab width stated", &mut stated);
    if stated {
        prop_row(ui, "Tab width", |ui| num(ui, u, t.width.get_or_insert(1.0)));
    } else {
        t.width = None;
    }
    let mut remove = None;
    for (i, xy) in t.at.iter_mut().enumerate() {
        prop_row(ui, &format!("Tab {} X", i + 1), |ui| num(ui, u, &mut xy[0]));
        prop_row(ui, &format!("Tab {} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
        prop_row(ui, "Tab position", |ui| {
            if button(ui, format!("Remove tab position {}", i + 1)).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        t.at.remove(i);
    }
    prop_row(ui, "Tab positions", |ui| {
        if button_enabled(ui, t.at.len() < 1024, "Add tab position").clicked() {
            t.at.push([0.0, 0.0]);
        }
    });
    hint(ui, "state one world XY position on the profile per tab; the count, width and cut-off condition must be stated before generation");
    condition_field(ui, "Tab cut-off condition", &mut t.cutoff_condition, ids);
}

/// The 4-axis block (#537): the rule, the tolerance and the sync pairs.
fn four_axis_fields(ui: &mut Ui, u: Unit, f: &mut WireFourAxis, cx: &mut Cx<'_>) {
    let mut pi = usize::from(f.pairing == WirePairingRule::SyncPoints);
    prop_row(ui, "Pairing", |ui| combo(ui, "wire.pairing", &mut pi, &PAIRINGS));
    f.pairing = if pi == 1 { WirePairingRule::SyncPoints } else { WirePairingRule::ArcLength };
    prop_row(ui, "Twist tolerance", |ui| num(ui, u, &mut f.tolerance));
    hint(ui, "pick two profiles: the upper on the top plane, the lower on the bottom plane; where they turn against each other the wire stands this much farther off them at most, to keep its kerf out of the surface between");
    // #1170: where that standing-off is laid, and the verify tolerance.
    let mut wi = usize::from(f.widening == WireWidening::Uniform);
    prop_row(ui, "Stand off", |ui| combo(ui, "wire.widening", &mut wi, &WIDENINGS));
    f.widening = if wi == 1 { WireWidening::Uniform } else { WireWidening::PerRuling };
    hint(ui, "only where the surface twists: straight stretches are cut to size and the wire stands off at the twist alone; the same all round: every stretch stands off as far as the worst one needs");
    prop_row(ui, "Verify tolerance", |ui| num(ui, u, &mut f.verify_tolerance));
    hint(ui, "a lofted model is made of flat facets that stand a little past its true surface; state the tolerance the model was faceted at and the check before posting lets the wire into the facets by that much, and says how much it used; 0 checks the facets as they are");
    if f.pairing != WirePairingRule::SyncPoints {
        return;
    }
    let mut drop = None;
    for (i, s) in f.sync.iter_mut().enumerate() {
        for (which, q) in [("upper", &mut s.upper), ("lower", &mut s.lower)] {
            match q {
                Some(xy) => {
                    prop_row(ui, &format!("Sync {} {which} X", i + 1), |ui| num(ui, u, &mut xy[0]));
                    prop_row(ui, &format!("Sync {} {which} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
                }
                None => {
                    if button(ui, format!("State sync {} {which} point", i + 1)).clicked() {
                        *q = Some([0.0, 0.0]);
                    }
                }
            }
        }
        if button(ui, format!("Remove sync pair {}", i + 1)).clicked() {
            drop = Some(i);
        }
    }
    if let Some(i) = drop {
        f.sync.remove(i);
    }
    if button(ui, "Add sync pair").clicked() {
        f.sync.push(WireSyncPair { upper: Some([0.0, 0.0]), lower: Some([0.0, 0.0]) });
    }
    // #1171: state the pairs by two vertex clicks in the viewport.
    let label = if cx.sync_armed { "Stop picking sync points" } else { "Pick sync points in the viewport" };
    prop_row(ui, "Sync pick", |ui| {
        if button(ui, label).clicked() {
            cx.sync_toggle = true;
        }
    });
    if cx.sync_armed {
        crate::pick_home::drawn(ui, crate::pick_collectors::Collector::WireSync);
        list_row(ui, format!("Next: {}", crate::wire_sync_pick::next_click(&f.sync)));
    }
    hint(ui, "the first click of a pair is a vertex of the upper profile (the higher one), the second a vertex of the lower profile; Apply stores the pairs");
    hint(ui, "each sync pair is one point of the upper profile and the point of the lower profile the wire passes through with it; between pairs the profiles are walked at the same share of their length");
}

pub(super) fn fields(ui: &mut Ui, world: &World, params: &mut OpParams, cx: &mut Cx<'_>) {
    let (u, tab, op_ctx) = (cx.u, cx.tab, cx.op_ctx);
    let OpParams::WireContour(p) = params else {
        return;
    };
    if tab == SEC_GEO {
        let mut si = SIDE_OF.iter().position(|s| *s == p.side).unwrap_or(0);
        prop_row(ui, "Side", |ui| combo(ui, "wire.side", &mut si, &SIDES));
        p.side = SIDE_OF.get(si).copied().unwrap_or(WireSide::Die);
        compensation_field(ui, p);
    }
    let WireContourOp { top_z, bottom_z, condition, side, picks, burnout, clearance, taper_deg, four_axis, sharp_corners, overlap, lead_arc_radius, .. } = p;

    if tab == SEC_GEO {
        prop_row(ui, "Run-out clearance", |ui| num(ui, u, clearance));
        // #3216: the closing overlap rides the seam over.
        prop_row(ui, "Closing overlap", |ui| num(ui, u, overlap));
        super::start_exit_rows::wire_start_group(ui, u, picks);
        super::start_exit_rows::wire_exit_group(ui, u, picks);
        hint(ui, "pick the one closed profile to cut; the wire is threaded at the start hole - inside the profile for a die, outside it for a punch; a closing overlap rides the cut past its seam that far before the lead-out, to burn over the start (not with tabs)");
        hint(ui, "or pick one open run reaching the stock's edge at both ends (a cut-off, a slot): left / right puts the kerf beside its travel, centre cuts a slit along the run itself with the kerf on both sides; each pass is threaded outside the stock the run-out clearance off its edge");
        // #3207: sharp inside corners keep the wire's own radius.
        check_row(ui, "Sharp inside corners at the wire radius", sharp_corners);
        hint(ui, "on: an inside corner tighter than the wire is cut, and keeps the wire radius + gap - the leftover is said as a note; off refuses it");
        // #3991: a tangent arc lead-in and lead-out; off is the straight lead.
        let mut on = lead_arc_radius.is_some();
        check_row(ui, "Tangent arc lead-in and lead-out", &mut on);
        match (on, lead_arc_radius.as_mut()) {
            (true, Some(r)) => {
                prop_row(ui, "Lead arc radius", |ui| num(ui, u, r));
            }
            (true, None) => *lead_arc_radius = Some(operation::DEFAULT_LEAD_ARC_RADIUS),
            (false, _) => *lead_arc_radius = None,
        }
        hint(ui, "on: the wire enters and leaves the profile on a tangent arc, so it does not stop at the entry; the radius must be over wire radius + gap, the start hole more than twice the radius off the path - a selected DXF profile only");
        // #536: a constant taper, degrees from vertical.
        prop_row(ui, "Taper angle", |ui| drag_row(ui, taper_deg, -45.0..=45.0, super::fields::numeric::Field { suffix: "°", ..super::fields::numeric::Field::new(0.1) }));
        hint(ui, "0 cuts vertical; a positive taper widens the profile downward from the top plane (a die's relief), a negative one narrows it - the machine's edm.max_taper_deg bounds it");
        // #537: two profiles paired into a ruled surface.
        let mut on = four_axis.is_some();
        check_row(ui, "4-axis (upper and lower profiles)", &mut on);
        match (on, four_axis.as_mut()) {
            (true, Some(f)) => four_axis_fields(ui, u, f, cx),
            (true, None) => *four_axis = Some(WireFourAxis::default()),
            (false, _) => *four_axis = None,
        }
    }
    if tab == SEC_HEIGHTS {
        height_editor(ui, "Top of workpiece", world, op_ctx.as_deref(), top_z, "wire.top");
        height_editor(ui, "Bottom of workpiece", world, op_ctx.as_deref(), bottom_z, "wire.bottom");
        hint(ui, "the wire cuts through from top to bottom in one pass; its path is programmed on the bottom plane");
    }
    if tab == SEC_PASSES {
        // The conditions the op's machine states; one it no longer
        // states stays visible, named as such, until another is picked.
        let ids = operation::wire_op::conditions_of(world, op_ctx.as_deref());
        condition_field(ui, "Condition", condition, &ids);
        hint(ui, "the machine's EDM condition states the spark gap, and the mounted wire tool states the wire diameter; the path stands wire radius + gap off the profile");
        skim_fields(ui, &mut p.skims, &ids);
        check_row(ui, "Freed piece captured", &mut p.capture);
        hint(ui, "state that the freed piece is caught by a slug catcher, magnet or the machine's slug retention before allowing it to drop");
        // Agie-only: only the Agie Wire EDM post reads these two statements.
        if matches!(side, WireSide::Left | WireSide::Right) && super::agie_inspection::agie_job(world, op_ctx.as_deref()) {
            check_row(ui, "Both pieces clamped through all passes", &mut p.both_pieces_restrained);
            check_row(ui, "Stock centered in installed XY travel", &mut p.stock_centered_in_xy_travel);
            hint(ui, "The Agie Wire EDM job requires both clamps to hold independently until all trims finish. Center the stock on both installed travel midpoints and clear the wire corridors at both ends.");
        }
        tab_fields(ui, u, &mut p.tabs, &ids);
        // #540: no-core burnout - the pocket's interior burnt out by
        // offset rings, the wire at least the clearance from the walls.
        let mut on = burnout.is_some();
        check_row(ui, "Burn out the pocket (no core)", &mut on);
        match (on, burnout.as_mut()) {
            (true, Some(c)) => {
                prop_row(ui, "Wall clearance", |ui| num(ui, u, c));
            }
            (true, None) => *burnout = Some(0.5),
            (false, _) => *burnout = None,
        }
        hint(ui, "a burnout leaves no slug to drop; the wall clearance may not be under the kerf offset (wire radius + gap)");
    }
}
