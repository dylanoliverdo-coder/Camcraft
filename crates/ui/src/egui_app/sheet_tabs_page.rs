//! The operation page: the holding tabs of a sheet cut (#1883, #4585),
//! shared by the Plasma, Laser and Waterjet Profile pages - on or off,
//! the tab width, the automatic tabs of each outer contour by count or
//! by spacing, one world XY position per manual tab, the contours that
//! take their own automatic tabs, the start offset of the automatic
//! tabs (#5318) and the suppressed automatic tabs (#5169). Every value
//! edits the page
//! draft; Apply rides the command history (EditOperationParams,
//! undoable).
//!
//! Provenance: our own UI over our own tab parameters (general sheet-
//! cutting practice: tabs or micro-joints hold a part in the skeleton);
//! moved out of `waterjet_page`. No vendor text.

use super::fields::*;
use camcraft_app::operation::{JetTabsOp, TabOverrideOp};
use camcraft_app::waterjet::AutoTabs;

const AUTO: [&str; 3] = ["Off", "By count", "By spacing"];
/// The most manual positions and contour overrides the page adds.
const MAX_ROWS: usize = 256;

/// One automatic-tabs choice: off, a count, or a spacing, with its
/// number. `what` names the rows (`Automatic tabs`, `Contour 2 tabs`).
fn auto_rows(ui: &mut Ui, u: Unit, id: &str, what: &str, auto: &mut Option<AutoTabs>) {
    let mut mode = match auto {
        None => 0,
        Some(AutoTabs::Count(_)) => 1,
        Some(AutoTabs::Spacing(_)) => 2,
    };
    prop_row(ui, what, |ui| combo(ui, id, &mut mode, &AUTO));
    // A changed mode starts from a plain number; the same mode keeps its own.
    match (mode, *auto) {
        (0, _) => *auto = None,
        (1, Some(AutoTabs::Count(_))) | (2, Some(AutoTabs::Spacing(_))) => {}
        (1, _) => *auto = Some(AutoTabs::Count(4)),
        _ => *auto = Some(AutoTabs::Spacing(150.0)),
    }
    match auto {
        Some(AutoTabs::Count(n)) => {
            let mut v = f64::from(*n);
            prop_row(ui, &format!("{what} count"), |ui| num_plain(ui, &mut v));
            // Only a typed count is brought into the range.
            if v != f64::from(*n) {
                *n = v.clamp(1.0, 256.0).round() as u32;
            }
        }
        Some(AutoTabs::Spacing(s)) => {
            prop_row(ui, &format!("{what} spacing"), |ui| num(ui, u, s));
        }
        None => {}
    }
}

/// The tabs: on or off, the width, the automatic tabs, one world XY
/// position per manual tab, and the per-contour overrides. The manual
/// count is the number of positions.
pub(super) fn tab_fields(ui: &mut Ui, u: Unit, tabs: &mut Option<JetTabsOp>) {
    let mut on = tabs.is_some();
    check_row(ui, "Hold with tabs", &mut on);
    if !on {
        *tabs = None;
        return;
    }
    let t = tabs.get_or_insert_with(|| JetTabsOp { count: 1, width: 1.0, at: vec![[0.0, 0.0]], ..JetTabsOp::default() });
    prop_row(ui, "Tab width", |ui| num(ui, u, &mut t.width));
    auto_rows(ui, u, "tabs.auto", "Automatic tabs", &mut t.auto);
    let mut remove = None;
    for (i, xy) in t.at.iter_mut().enumerate() {
        prop_row(ui, &format!("Tab {} X", i + 1), |ui| num(ui, u, &mut xy[0]));
        prop_row(ui, &format!("Tab {} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
        prop_row(ui, &format!("Tab {} position", i + 1), |ui| {
            if button(ui, format!("Remove tab position {}", i + 1)).clicked() {
                remove = Some(i);
            }
        });
    }
    // The last position stays unless a contour takes automatic tabs: no
    // tabs at all is "Hold with tabs" off.
    let automatic = t.auto.is_some() || t.overrides.iter().any(|o| o.auto.is_some());
    if let Some(i) = remove.filter(|_| t.at.len() > 1 || automatic) {
        t.at.remove(i);
    }
    prop_row(ui, "Tab positions", |ui| {
        if button_enabled(ui, t.at.len() < MAX_ROWS, "Add tab position").clicked() {
            t.at.push([0.0, 0.0]);
        }
    });
    let mut drop = None;
    for (i, o) in t.overrides.iter_mut().enumerate() {
        let n = i + 1;
        prop_row(ui, &format!("Contour {n} X"), |ui| num(ui, u, &mut o.near[0]));
        prop_row(ui, &format!("Contour {n} Y"), |ui| num(ui, u, &mut o.near[1]));
        auto_rows(ui, u, &format!("tabs.override.{n}"), &format!("Contour {n} tabs"), &mut o.auto);
        prop_row(ui, &format!("Contour {n} override"), |ui| {
            if button(ui, format!("Remove contour override {n}")).clicked() {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        t.overrides.remove(i);
    }
    prop_row(ui, "Contour overrides", |ui| {
        if button_enabled(ui, t.overrides.len() < MAX_ROWS, "Add contour override").clicked() {
            t.overrides.push(TabOverrideOp { near: [0.0, 0.0], auto: None });
        }
    });
    offset_row(ui, u, t);
    suppress_rows(ui, u, t);
    t.count = u32::try_from(t.at.len()).unwrap_or(u32::MAX);
    hint(ui, "each tab is an uncut gap of this width; automatic tabs go evenly around each outer contour, clear of sharp corners, the first one the start offset along the cut from the middle of the longest edge; a contour override gives the contour nearest its point its own automatic tabs, or none; a suppressed tab leaves out the automatic tab nearest its point, and the others stay where they are");
}

/// #5318: the start offset of the automatic tabs, a length along each
/// contour's cut. Only automatic tabs move: with none, the row goes and
/// the offset returns to 0, so the draft never states an offset that the
/// generator refuses.
fn offset_row(ui: &mut Ui, u: Unit, t: &mut JetTabsOp) {
    let automatic = t.auto.is_some() || t.overrides.iter().any(|o| o.auto.is_some());
    if !automatic {
        t.start_offset = 0.0;
        return;
    }
    prop_row(ui, "Automatic tabs start offset", |ui| num(ui, u, &mut t.start_offset));
}

/// #5169: one world XY per suppressed automatic tab. Only automatic tabs
/// can be suppressed: with none, the rows go and the list empties, so
/// the draft never states a suppression that the generator refuses.
fn suppress_rows(ui: &mut Ui, u: Unit, t: &mut JetTabsOp) {
    let automatic = t.auto.is_some() || t.overrides.iter().any(|o| o.auto.is_some());
    if !automatic {
        t.suppress.clear();
        return;
    }
    let mut remove = None;
    for (i, xy) in t.suppress.iter_mut().enumerate() {
        let n = i + 1;
        prop_row(ui, &format!("Suppressed tab {n} X"), |ui| num(ui, u, &mut xy[0]));
        prop_row(ui, &format!("Suppressed tab {n} Y"), |ui| num(ui, u, &mut xy[1]));
        prop_row(ui, &format!("Suppressed tab {n}"), |ui| {
            if button(ui, format!("Remove suppressed tab {n}")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        t.suppress.remove(i);
    }
    prop_row(ui, "Suppressed tabs", |ui| {
        if button_enabled(ui, t.suppress.len() < MAX_ROWS, "Suppress an automatic tab").clicked() {
            t.suppress.push([0.0, 0.0]);
        }
    });
}

const LOOP_SHAPES: [&str; 2] = ["Triangle", "Arc"];

/// Corner loops and contour overcut of a sheet cut (#5060, #4584).
pub(super) fn finish_fields(
    ui: &mut Ui,
    u: Unit,
    finish: &mut camcraft_app::sheet::ContourFinish,
    control_comp: bool,
    id_prefix: &str,
) {
    use camcraft_app::sheet::{CornerLoops, LoopShape};
    let mut loops_on = finish.corner_loops.is_some();
    check_row(ui, "Corner loops", &mut loops_on);
    if loops_on {
        let l = finish.corner_loops.get_or_insert(CornerLoops {
            min_angle: 45.0,
            size: 2.0,
            shape: LoopShape::Triangle,
        });
        prop_row(ui, "Minimum corner angle", |ui| num_unit(ui, &mut l.min_angle, "\u{b0}"));
        prop_row(ui, "Loop size", |ui| num(ui, u, &mut l.size));
        let mut si = usize::from(l.shape == LoopShape::Arc);
        prop_row(ui, "Loop shape", |ui| combo(ui, &format!("{id_prefix}.loop_shape"), &mut si, &LOOP_SHAPES));
        l.shape = if si == 1 { LoopShape::Arc } else { LoopShape::Triangle };
    } else {
        finish.corner_loops = None;
    }
    prop_row(ui, "Overcut", |ui| num(ui, u, &mut finish.overcut));
    if control_comp {
        consequence(
            ui,
            "corner loops and overcut require computer compensation (in-control G41/G42 refuses them)",
        );
    }
}
