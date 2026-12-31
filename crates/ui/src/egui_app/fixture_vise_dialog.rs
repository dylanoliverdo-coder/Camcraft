//! The "Add built-in vise…" dialog body (#788), drawn inside the fixture
//! library's window: pick a size from the table, edit any figure to match
//! the shop's own vise, then either fit it to the setup's stock (fixed
//! jaw on the stock's +Y side, centred, floor under it, jaws opened to
//! the stock) or type where its frame goes. Place queues one undoable
//! `InsertVise` through the command queue. The 5-axis self-centering
//! sizes (#787) are a second row of the picker: centred on the stock,
//! with a clamping range and an optional dovetail lip instead of a
//! screw housing - or, instead of the lip, a grip step (#1274): a ledge
//! cut into each jaw's inside top edge that the stock sits on.
//! Provenance: our own layout over our own vise commands.

use egui::{RichText, Ui};

use camcraft_app::commands::vise_turn_place::TurnAdvice;
use camcraft_app::geometry::{Point3, quat_rotate_point};
use camcraft_app::schema::Location;
use camcraft_app::units::{Unit, len};
use camcraft_app::vise::{self, ViseStyle};
use camcraft_app::vise_fit::VisePreview;

use crate::state::{CommandKind, HoldRead, HoldingCmd, ViseDraft};

use super::fields::{num_plain_row, num_row};
use super::layout::{prop_row, prop_row_hint};

const LIP_TIP: &str = "A dovetail jaw: a lip standing above the jaw top at each clamping face. 0 for none. A jaw is a dovetail or a grip jaw, not both.";
const GRIP_DEPTH_TIP: &str = "A grip jaw: how far below the jaw top the step's ledge sits - the stock rests on the ledge and is gripped over this depth only (typically 3 mm). 0 for no step; set the dovetail lip to 0 to use it.";
const GRIP_WIDTH_TIP: &str = "A grip jaw: how far the ledge reaches in from each clamping face, under the stock's edge (typically 1.5 mm). Less than the jaw thickness; 0 for no step.";

/// On a large job the hold is read when the user asks.
pub(crate) const LARGE_JOB: &str = "This job is large. How the vise holds the stock, and what else fits, is read when you ask.";
pub(crate) const CHECK_HOLD: &str = "Check the hold";

/// The Place button's command for this draft.
#[must_use]
pub(crate) fn place_command(d: &ViseDraft) -> CommandKind {
    CommandKind::InsertBuiltinVise {
        setup: (!d.setup.is_empty()).then(|| d.setup.clone()),
        params: d.params.clone(),
        fit_stock: fitting(d),
        pos: d.pos,
        yaw_deg: d.yaw_deg,
    }
}

/// Is Fit in force: ticked, and the setup has a stock body to fit to.
fn fitting(d: &ViseDraft) -> bool {
    d.fit_stock && !matches!(d.fit, Some(VisePreview::NoStock))
}

/// What a click under a refused fit asks for (#7910).
enum FitAct {
    /// Turn the part 90 degrees and place this vise, one undo step.
    TurnAndPlace,
    /// Choose the listed vise of this index, which holds the stock.
    Choose(usize),
}

/// "jaws along X, the fixed jaw at the back": the vise of the draft, standing at `at`.
fn stands_words(d: &ViseDraft, at: &Location) -> String {
    let x = quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    let along = if x.x.abs() > x.y.abs() { "X" } else { "Y" };
    if matches!(d.params.style, ViseStyle::SelfCentering(_)) {
        return format!("jaws along {along}, centred on it");
    }
    // The fixed jaw is on the +y side of the vise.
    let y = quat_rotate_point(at.rot, Point3::new(0.0, 1.0, 0.0));
    let side = if y.y > 0.5 {
        "at the back"
    } else if y.y < -0.5 {
        "at the front"
    } else if y.x < 0.0 {
        "on the left"
    } else {
        "on the right"
    };
    format!("jaws along {along} and the fixed jaw {side}")
}

/// The words when Fit is refused because the stock is too wide across the
/// jaws: the three widths, and the way out - turn the part,
/// or a listed vise that holds it.
fn too_wide(ui: &mut Ui, u: Unit, d: &ViseDraft, advice: &TurnAdvice) -> Option<FitAct> {
    let l = |v: f64| format!("{} {}", len(v, u, 1), u.suffix());
    let err = ui.visuals().error_fg_color;
    let mut act = None;
    match advice {
        TurnAdvice::FitsTurned { widths: w, .. } | TurnAdvice::TurnRefused { widths: w, .. } => {
            ui.colored_label(err, format!("This vise cannot be fitted to the stock as it stands: the stock is {} across the jaws; this vise opens to {}; turned 90° it is {}.", l(w.across), l(w.opens), l(w.turned)));
            let (at, moved, holds) = match advice {
                TurnAdvice::FitsTurned { at, moved, holds, .. } => (at, moved, *holds),
                TurnAdvice::TurnRefused { why, .. } => {
                    ui.label(format!("The part cannot be turned for it: {why}."));
                    return None;
                }
                TurnAdvice::FitsNeither { .. } => return None,
            };
            // Where the vise stands, and that it holds, is read from the step that the
            // button runs.
            let then = if holds { "the vise then holds it" } else { "the vise then goes to it" };
            ui.label(format!("Turn the part 90° about Z: {then}, {}.", stands_words(d, at)));
            if !moved.is_empty() {
                ui.label(format!("The step moves these too: {}.", moved.join(", ")));
            }
            if super::layout::button(ui, "Turn the part 90° and place").on_hover_text("One undo step: the part and its stock turn a quarter about Z, then the vise closes on them").clicked() {
                act = Some(FitAct::TurnAndPlace);
            }
        }
        TurnAdvice::FitsNeither { widths: w, other } => {
            // The fit's own refusal first (it names a self-centering vise's
            // clamping range), then the turned width.
            let why = match &d.fit {
                Some(VisePreview::Refused(why)) => why.clone(),
                _ => format!("the stock is {} across the jaws; this vise opens to {}", l(w.across), l(w.opens)),
            };
            ui.colored_label(err, format!("This vise cannot be fitted to the stock: {why}."));
            let least = match &d.params.style {
                ViseStyle::SelfCentering(sc) => sc.min_opening,
                ViseStyle::Standard => 0.0,
            };
            let why = if w.turned < least { format!("smaller than the least opening, {}", l(least)) } else { "still too wide".to_owned() };
            ui.label(format!("Turned 90° the stock is {} across the jaws: {why}.", l(w.turned)));
            match other.and_then(|o| vise::preset(o.size).map(|s| (o, s))) {
                Some((o, s)) => {
                    // Tried out as "Choose" and "Place" put it there.
                    let holds = if o.holds { " and holds it as it stands" } else { "" };
                    ui.label(format!("The {} vise opens to {}{holds}.", s.label, l(s.max_opening)));
                    if super::layout::button(ui, format!("Choose {}", s.label)).clicked() {
                        act = Some(FitAct::Choose(o.size));
                    }
                }
                None => {
                    ui.label("No listed vise can be placed on the stock as it stands: turn the part first, type the figures of a larger vise above, or place it by position.");
                }
            }
        }
    }
    act
}

/// The plain lines under the Fit checkbox: what the vise grips, and where
/// it lands with a stock (all from `vise_fit::preview`, the command's own
/// derivation).
fn fit_lines(ui: &mut Ui, u: Unit, d: &ViseDraft) -> Option<FitAct> {
    if let (Some(VisePreview::Refused(_)), Some(advice), true) = (&d.fit, &d.advice, d.fit_stock) {
        return too_wide(ui, u, d, advice);
    }
    match &d.fit {
        Some(VisePreview::NoStock) => {
            ui.label(
                "This setup has no stock yet. A vise grips the stock - the block the part is cut from -                  not the imported model. Set the stock on the Stock page to fit the vise to it,                  or place the vise by position below.",
            );
        }
        Some(VisePreview::Fits { opening, at, centred, turn_deg }) if d.fit_stock => {
            ui.label(RichText::new("The vise goes to the stock (set on the Stock page), not the imported model.").small());
            let l = |v: f64| format!("{} {}", len(v, u, 3), u.suffix());
            let (x, y, z) = (l(at.x), l(at.y), l(at.z));
            let seat = d.params.seat_height();
            // That a jaw touches, and on what the stock sits, is said only where the seat
            // check has it so. Else: where the vise goes, and how far it is open.
            if !d.holds {
                let low = if seat > 0.0 { "grip steps" } else { "jaw floor" };
                ui.label(format!("Goes to the stock at X {x}, Y {y}, with the jaws {} apart and the {low} at Z {z}.", l(*opening)));
                if let Some(why) = &d.no_word {
                    ui.label(format!("{why}."));
                }
                return None;
            }
            let width_axis = if *turn_deg == 90 || *turn_deg == 270 { "X" } else { "Y" };
            if *centred && seat > 0.0 {
                ui.label(format!(
                    "Centred on the stock at X {x}, Y {y}; the jaws close on its {} {width_axis} width; the stock sits on the grip steps (Z {z}), {} above the vise floor.",
                    l(*opening),
                    l(seat)
                ));
            } else if *centred {
                ui.label(format!(
                    "Centred on the stock at X {x}, Y {y}; the jaws close on its {} {width_axis} width; the stock sits on the jaw floor (Z {z}).",
                    l(*opening)
                ));
            } else {
                let (side, fixed_at, centre_axis, centre_at) = match *turn_deg {
                    90 => ("-X", format!("X {x}"), "Y", y.as_str()),
                    180 => ("-Y", format!("Y {y}"), "X", x.as_str()),
                    270 => ("+X", format!("X {x}"), "Y", y.as_str()),
                    _ => ("+Y", format!("Y {y}"), "X", x.as_str()),
                };
                ui.label(format!(
                    "Opens to {} on the stock's {width_axis} width; the fixed jaw sits against the stock's {side} side ({fixed_at}), centred in {centre_axis} ({centre_at}); the stock sits on the jaw floor (Z {z}).",
                    l(*opening)
                ));
            }
        }
        Some(VisePreview::Refused(why)) if d.fit_stock => {
            ui.colored_label(ui.visuals().error_fg_color, format!("This vise cannot be fitted to the stock: {why}"));
        }
        _ => {
            ui.label(RichText::new("The vise goes to the stock (set on the Stock page), not the imported model.").small());
        }
    }
    None
}

/// The setup has no stock: the footer offers the Stock page (the refusal's
/// action stays reachable, #6191).
#[must_use]
pub(crate) fn no_stock(d: &ViseDraft) -> bool {
    matches!(d.fit, Some(VisePreview::NoStock))
}

/// The dialog body; `Some` is the command a click under a refused fit asks for.
pub(crate) fn body(ui: &mut Ui, u: Unit, d: &mut ViseDraft) -> Option<CommandKind> {
    ui.label(RichText::new("A generic vise built from these figures; edit them to match yours.").small());
    ui.add_space(4.0);
    let mut picked = None;
    for (title, self_centering) in [("Size (jaw width)", false), ("5-axis self-centering", true)] {
        ui.label(title);
        ui.horizontal_wrapped(|ui| {
            for (k, row) in vise::presets().enumerate() {
                if matches!(row.style, ViseStyle::SelfCentering(_)) == self_centering
                    && ui.selectable_label(d.size == k, row.label).clicked()
                {
                    picked = Some(k);
                }
            }
        });
    }
    if let Some(k) = picked {
        d.pick(k);
    }
    let p = &mut d.params;
    ui.push_id("builtin-vise-dims", |ui| {
        let mut rows: Vec<(&str, Option<&str>, &mut f64)> = vec![
            ("Jaw width", None, &mut p.jaw_width),
            ("Jaw height", None, &mut p.jaw_height),
            ("Jaw thickness", None, &mut p.jaw_thickness),
            ("Jaw body depth", None, &mut p.jaw_body_depth),
            ("Max opening", None, &mut p.max_opening),
            ("Overall length", None, &mut p.length),
            ("Overall width", None, &mut p.width),
            ("Base height", None, &mut p.base_height),
        ];
        match &mut p.style {
            ViseStyle::Standard => {
                rows.push(("Housing length", None, &mut p.housing_length));
                rows.push(("Housing height", None, &mut p.housing_height));
            }
            ViseStyle::SelfCentering(sc) => {
                rows.push(("Min opening", None, &mut sc.min_opening));
                rows.push(("Dovetail lip height", Some(LIP_TIP), &mut sc.lip_height));
                rows.push(("Dovetail lip depth", Some(LIP_TIP), &mut sc.lip_depth));
                rows.push(("Grip step depth", Some(GRIP_DEPTH_TIP), &mut sc.grip_depth));
                rows.push(("Grip step width", Some(GRIP_WIDTH_TIP), &mut sc.grip_width));
            }
        }
        for (label, tip, v) in rows {
            match tip {
                Some(tip) => prop_row_hint(ui, label, tip, |ui| num_row(ui, u, v)),
                None => prop_row(ui, label, |ui| num_row(ui, u, v)),
            }
        }
    });
    let centred = matches!(d.params.style, ViseStyle::SelfCentering(_));
    let fit = if centred { "Fit to the stock (centred, jaws closed on it)" } else { "Fit to the stock (jaws open to it)" };
    if matches!(d.fit, Some(VisePreview::NoStock)) {
        let mut off = false;
        ui.add_enabled(false, egui::Checkbox::new(&mut off, fit))
            .on_disabled_hover_text("Fit to the stock needs a stock: this setup has none yet.");
    } else {
        // Beside the tick: the lines under it can be below the edge of a small window.
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.fit_stock, fit);
            if fitting(d) && d.hold == HoldRead::Waits && super::layout::button(ui, CHECK_HOLD).on_hover_text(LARGE_JOB).clicked() {
                d.hold = HoldRead::Asked;
            }
        });
    }
    let mut queued = None;
    match fit_lines(ui, u, d) {
        Some(FitAct::TurnAndPlace) => {
            queued = Some(CommandKind::Holding(HoldingCmd::TurnAndPlace { setup: d.setup.clone(), params: d.params.clone(), yaw_deg: d.yaw_deg }));
        }
        Some(FitAct::Choose(k)) => d.pick(k),
        None => {}
    }
    let fit_on = fitting(d);
    if !fit_on {
        prop_row(ui, "Jaw opening", |ui| num_row(ui, u, &mut d.params.opening));
        let axes = if centred { ["Centre X", "Centre Y", "Floor Z"] } else { ["Fixed jaw X", "Fixed jaw Y", "Floor Z"] };
        for (k, axis) in axes.iter().enumerate() {
            prop_row(ui, axis, |ui| num_row(ui, u, &mut d.pos[k]));
        }
    }
    if fit_on {
        prop_row_hint(ui, "Turn about Z (yaw)", "Quarter turn (0, 90, 180 or 270 degrees) while Fit to the stock is on. 0 is the usual placement: jaws along X, the fixed jaw at the back; to hold the part the other way, turn the part (Stock group, Part turned).", |ui| {
            num_plain_row(ui, &mut d.yaw_deg)
        });
    } else {
        prop_row(ui, "Turn about Z (yaw)", |ui| num_plain_row(ui, &mut d.yaw_deg));
    }
    if let Some(err) = &d.error {
        super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
    }
    queued
}
