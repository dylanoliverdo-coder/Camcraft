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

use camcraft_app::units::{Unit, len};
use camcraft_app::vise::{self, ViseStyle};
use camcraft_app::vise_fit::VisePreview;

use crate::state::{CommandKind, ViseDraft};

use super::fields::{num_plain_row, num_row};
use super::layout::{prop_row, prop_row_hint};

const LIP_TIP: &str = "A dovetail jaw: a lip standing above the jaw top at each clamping face. 0 for none. A jaw is a dovetail or a grip jaw, not both.";
const GRIP_DEPTH_TIP: &str = "A grip jaw: how far below the jaw top the step's ledge sits - the stock rests on the ledge and is gripped over this depth only (typically 3 mm). 0 for no step; set the dovetail lip to 0 to use it.";
const GRIP_WIDTH_TIP: &str = "A grip jaw: how far the ledge reaches in from each clamping face, under the stock's edge (typically 1.5 mm). Less than the jaw thickness; 0 for no step.";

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

/// The plain lines under the Fit checkbox: what the vise grips, and where
/// it lands with a stock (all from `vise_fit::preview`, the command's own
/// derivation).
fn fit_lines(ui: &mut Ui, u: Unit, d: &ViseDraft) {
    match &d.fit {
        Some(VisePreview::NoStock) => {
            ui.label(
                "This setup has no stock yet. A vise grips the stock - the block the part is cut from -                  not the imported model. Set the stock on the Stock page to fit the vise to it,                  or place the vise by position below.",
            );
        }
        Some(VisePreview::Fits { opening, at, centred, turn_deg }) if d.fit_stock => {
            ui.label(RichText::new("The vise grips the stock (set on the Stock page), not the imported model.").small());
            let l = |v: f64| format!("{} {}", len(v, u, 3), u.suffix());
            let (x, y, z) = (l(at.x), l(at.y), l(at.z));
            let seat = d.params.seat_height();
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
            ui.label(RichText::new("The vise grips the stock (set on the Stock page), not the imported model.").small());
        }
    }
}

/// The setup has no stock: the footer offers the Stock page (the refusal's
/// action stays reachable, #6191).
#[must_use]
pub(crate) fn no_stock(d: &ViseDraft) -> bool {
    matches!(d.fit, Some(VisePreview::NoStock))
}

pub(crate) fn body(ui: &mut Ui, u: Unit, d: &mut ViseDraft) {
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
        ui.checkbox(&mut d.fit_stock, fit);
    }
    fit_lines(ui, u, d);
    let fit_on = fitting(d);
    if !fit_on {
        prop_row(ui, "Jaw opening", |ui| num_row(ui, u, &mut d.params.opening));
        let axes = if centred { ["Centre X", "Centre Y", "Floor Z"] } else { ["Fixed jaw X", "Fixed jaw Y", "Floor Z"] };
        for (k, axis) in axes.iter().enumerate() {
            prop_row(ui, axis, |ui| num_row(ui, u, &mut d.pos[k]));
        }
    }
    if fit_on {
        prop_row_hint(ui, "Turn about Z (yaw)", "Quarter turn (0, 90, 180 or 270 degrees) while Fit to the stock is on.", |ui| {
            num_plain_row(ui, &mut d.yaw_deg)
        });
    } else {
        prop_row(ui, "Turn about Z (yaw)", |ui| num_plain_row(ui, &mut d.yaw_deg));
    }
    if let Some(err) = &d.error {
        super::error_text::error_text(ui, ui.visuals().error_fg_color, err);
    }
}
