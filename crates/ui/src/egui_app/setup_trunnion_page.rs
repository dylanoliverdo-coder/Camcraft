//! The trunnion-mount rows of a setup's Machine page (#3592): where the
//! AC trunnion's A pivot stands on the table for this setup (it wins
//! over the machine file's), and the point the work offset is set on.
//! Each committed edit is one undoable `SetupTrunnion` command. Drawn
//! only when the machine is an AC trunnion (an A rotary that carries a C
//! rotary), or when the setup states a mount that must stay clearable.
//! Provenance: our own page law over `camcraft_app::setup_trunnion`; no
//! vendor material consulted.

use egui::{ComboBox, RichText, Ui};

use camcraft_app::setup_trunnion::{self, WorkDatum};
use camcraft_app::units::{self, Unit};

use crate::state::{CommandKind, State};

use super::fields::numeric::{Field, UNBOUNDED, add};

/// The heading the section draws (the structural twin reads it).
pub(crate) const HEADING: &str = "Trunnion mount";
/// The checkbox that states the setup's own pivot.
pub(crate) const STATE_OWN: &str = "This setup states where the trunnion A pivot stands (machine coordinates)";
/// The label of the work-datum choice.
pub(crate) const DATUM: &str = "Work offset is set on";
/// The choices of the work datum, in combo order.
pub(crate) const DATUM_CHOICES: [&str; 4] =
    ["C platter centre (A0 C0)", "A pivot", "Part WCS origin (A0 C0)", "A point in machine coordinates"];

fn choice_of(d: Option<WorkDatum>) -> usize {
    match d {
        None | Some(WorkDatum::CPlatter) => 0,
        Some(WorkDatum::APivot) => 1,
        Some(WorkDatum::PartWcs) => 2,
        Some(WorkDatum::Machine(_)) => 3,
    }
}

/// Three length fields for `value` (mm), one row for each axis so that
/// they fit a narrow pane; the edited triple when one is committed.
/// `what` names the triple for the fields' accessible names.
fn xyz_rows(ui: &mut Ui, u: Unit, what: &str, value: [f64; 3]) -> Option<[f64; 3]> {
    let mut out = None;
    for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            // #5038: the seam's commit policy - focus without typing writes nothing.
            let mut d = units::to_display(value[i], u);
            let speed = if u == Unit::Millimeters { 0.1 } else { 0.1 / 25.4 };
            let label = ui.label(format!("{what} {axis}"));
            let suffix = format!(" {}", u.suffix());
            let field = Field { suffix: &suffix, ..Field::new(speed) };
            let resp = add(ui, &mut d, UNBOUNDED, field).labelled_by(label.id);
            if resp.changed() {
                let mm = units::from_display(d, u);
                if (mm - value[i]).abs() > 1e-9 {
                    let mut next = value;
                    next[i] = mm;
                    out = Some(next);
                }
            }
        });
    }
    out
}

/// The section, for setup `ctx` (`None` - the implicit context).
pub(super) fn section(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let (pivot, datum) = setup_trunnion::stated(&state.world, ctx);
    let machine = camcraft_app::machine::of_setup(&state.world, ctx).1;
    let rotary = |letter: &str| machine.as_ref().and_then(|m| m.axes.iter().find(|a| a.rotary && a.name == letter));
    let trunnion = rotary("A").is_some() && rotary("C").is_some_and(|c| c.parent.as_deref() == Some("A"));
    if !trunnion && pivot.is_none() && datum.is_none() {
        return;
    }
    let file_pivot = rotary("A").and_then(|a| a.pivot);
    let u = state.units();
    let shown = |v: [f64; 3]| {
        let d = |x: f64| format!("{:.4}", units::to_display(x, u));
        format!("X {} Y {} Z {} {}", d(v[0]), d(v[1]), d(v[2]), u.suffix())
    };
    ui.separator();
    ui.label(RichText::new(HEADING).strong());
    ui.label(match file_pivot {
        Some(p) => format!("Machine file: A pivot {}", shown(p)),
        None => "Machine file: states no A pivot".to_owned(),
    });
    let Some(name) = ctx else {
        ui.label(RichText::new("Add a setup to state its trunnion mount.").weak());
        return;
    };
    let send = |state: &mut State, pivot, datum| {
        state.pending.push_back(CommandKind::SetupTrunnion { setup: name.to_owned(), pivot, datum });
    };
    let mut on = pivot.is_some();
    if ui.checkbox(&mut on, STATE_OWN).changed() {
        send(state, on.then(|| file_pivot.unwrap_or([0.0; 3])), datum);
    }
    if let Some(p) = pivot
        && let Some(next) = xyz_rows(ui, u, "Trunnion pivot", p)
    {
        send(state, Some(next), datum);
    }
    let was = choice_of(datum);
    let mut pick = was;
    let label = ui.label(DATUM);
    ComboBox::from_id_salt(("setup_trunnion_datum", name))
        .selected_text(DATUM_CHOICES[was])
        .show_ui(ui, |ui| {
            for (i, text) in DATUM_CHOICES.into_iter().enumerate() {
                ui.selectable_value(&mut pick, i, text);
            }
        })
        .response
        .labelled_by(label.id);
    if pick != was {
        let next = match pick {
            1 => Some(WorkDatum::APivot),
            2 => Some(WorkDatum::PartWcs),
            // The stated point starts where the work offset is now.
            3 => Some(WorkDatum::Machine(
                setup_trunnion::effective(&state.world, ctx).ok().flatten().map_or([0.0; 3], |m| m.work_datum),
            )),
            _ => None,
        };
        send(state, pivot, next);
    }
    if let Some(WorkDatum::Machine(v)) = datum
        && let Some(next) = xyz_rows(ui, u, "Work datum", v)
    {
        send(state, pivot, Some(WorkDatum::Machine(next)));
    }
    match setup_trunnion::effective(&state.world, ctx) {
        Ok(Some(m)) => {
            ui.label(RichText::new(format!("The program is written from the work offset at {}.", shown(m.work_datum))).weak());
        }
        Ok(None) => {
            ui.label(RichText::new("This setup states no mount: the machine file's pivot, the work offset on the C platter centre.").weak());
        }
        Err(_) => {
            ui.colored_label(ui.visuals().error_fg_color, "Post refused");
        }
    }
}
