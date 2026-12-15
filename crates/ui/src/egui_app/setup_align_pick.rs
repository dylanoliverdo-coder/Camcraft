//! The Setups page's part-alignment control (#326): how the part sits on
//! the table in one setup. #738 made the page one flow: every move -
//! this row's preset and "Turn by", then the face, three-point and axis
//! picks below it - starts from where the part sits NOW and is one undo
//! step, so no row silently wipes what another did. "As modelled" is the
//! one reset, named as such. A preset turns about the part's centre;
//! typed angles turn about the setup's WCS origin by default (#606), or
//! the part's centre, by choice - the row says which. Every change queues
//! the undoable `AlignPartToSetup` (`CommandKind::TurnPart`, or
//! `CommandKind::AlignPart` for the reset); nothing here writes the
//! world. The work offset is a separate row (its own picker).
//!
//! Provenance: our own UI over plain shop practice (re-clamping a part
//! face-down or turned); no vendor material consulted.

use egui::Ui;

use super::layout::{kit_choice, kit_menu};

use super::fields::numeric;

use camcraft_app::setup_align::{self, AlignPreset};
use camcraft_app::setup_turn::TurnPivot;

use crate::state::{CommandKind, State};

/// The least width of this page's dropdowns; one grows to fit its text (#6302).
const PICK_W: f32 = 190.0;

/// The words and angles for a stored alignment live in the app (the
/// setup sheet prints the same words); the page reads them from there.
pub(crate) use camcraft_app::setup_align::describe as align_text;

/// The page's flow, said once on the row's header (#738).
const FLOW_TIP: &str = "Align the part in steps, top to bottom: start from a preset or turn it by \
     angles (optional), lay it on a face or on three points, then set its axes in the plane. Each Apply \
     moves the part from where it sits now - nothing below undoes what came before - and is one undo \
     step (Ctrl+Z). \"As modelled\" returns it to its import pose.";

/// One setup row's control: the header with the flow, the preset combo,
/// then the typed turn, then the pivot and Apply on a line of their own
/// (the properties pane is narrow - #330's controls ran off its edge).
pub(super) fn picker(ui: &mut Ui, state: &mut State, setup: &str) {
    let current = setup_align::stored(&state.world, setup);
    let mut queued: Option<CommandKind> = None;
    ui.horizontal(|ui| {
        let lab = ui.label("    Part alignment").on_hover_text(FLOW_TIP);
        let r = kit_menu(ui, ("setup_align", setup), &align_text(current), PICK_W, |ui| {
            for p in AlignPreset::ALL {
                let tip = match p {
                    AlignPreset::AsModelled => "Undo every move: the part back in its import pose.",
                    _ => "Turn the part this way from where it sits now, about its centre.",
                };
                if ui.selectable_label(false, p.label()).on_hover_text(tip).clicked() {
                    queued = Some(match p {
                        AlignPreset::AsModelled => CommandKind::AlignPart {
                            setup: setup.to_owned(),
                            angles: [0.0; 3],
                            pivot: TurnPivot::PartCentre,
                        },
                        _ => CommandKind::TurnPart { setup: setup.to_owned(), angles: p.angles(), pivot: TurnPivot::PartCentre },
                    });
                }
            }
        })
            .on_hover_text(
                "Shows how the part sits now. A choice flips or turns it from there, about the part's \
                 centre - it adds to the face, point and axis moves, never replaces them; \"As modelled\" \
                 clears them all. The stock follows and is rebuilt square to the table; the work offset \
                 is set separately below.",
            );
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
    });
    let id = ui.scope_id().with(("setup_align_draft", setup));
    let (mut draft, mut pivot): ([f64; 3], TurnPivot) =
        ui.data_mut(|d| *d.get_temp_mut_or_insert_with(id, || ([0.0; 3], TurnPivot::default())));
    ui.horizontal(|ui| {
        ui.label("      Turn");
        for (axis, v) in ["X", "Y", "Z"].into_iter().zip(draft.iter_mut()) {
            ui.label(axis);
            // #1119: each field names its axis.
            // #5038: the seam's commit policy - focus without typing writes nothing.
            let r = numeric::add(ui, v, -360.0..=360.0, numeric::Field { suffix: "°", ..numeric::Field::new(1.0) });
            let _ = super::fields::named(r, &format!("Turn {axis}"));
        }
    });
    ui.horizontal(|ui| {
        let lab = ui.label("      about");
        let rows: Vec<_> = TurnPivot::ALL.into_iter().map(|p| (p, p.label().to_owned(), None)).collect();
        let r = kit_choice(ui, ("setup_align_pivot", setup), &mut pivot, &rows, PICK_W)
            .on_hover_text(
                "What stays put as the part turns: the WCS origin keeps the part's point on \
                 the origin there; the part centre keeps the centre of its bounds put.",
            );
        // #1119: the row's label is the combo's accessible name.
        let _ = r.labelled_by(lab.id);
        let tip = match pivot {
            TurnPivot::WcsOrigin => {
                "Turn the part by these angles (X, then Y, then Z) from where it sits now, about the \
                 WCS origin: the part keeps its place relative to the origin."
            }
            TurnPivot::PartCentre => {
                "Turn the part by these angles (X, then Y, then Z) from where it sits now, about the \
                 centre of its bounds."
            }
        };
        if ui.button("Apply").on_hover_text(tip).clicked() {
            queued = Some(CommandKind::TurnPart { setup: setup.to_owned(), angles: draft, pivot });
        }
    });
    if let Some(k) = queued {
        state.pending.push_back(k);
    }
    ui.data_mut(|d| d.insert_temp(id, (draft, pivot)));
}
