//! The post page's program number and comment rows (#258): what every
//! post writes as the program's identity (the O-word, or the program
//! name on Heidenhain and SINUMERIK). Each field edits a draft held in
//! egui's memory (immediate-mode, not undoable) and commits on Enter or
//! focus loss by queueing `SetProgramNumber` / `SetProgramComment` -
//! only when the typed value differs from the document's.
//! Provenance: our own panel (issue #258).

use camcraft_app::posting;
use egui::{TextEdit, Ui};

use crate::state::{CommandKind, State};

/// The shown text of the document's program number: blank for none.
#[must_use]
pub(crate) fn number_text(number: Option<u32>) -> String {
    number.map(|n| n.to_string()).unwrap_or_default()
}

/// The two rows, under the post's Output choice.
pub(super) fn program_rows(ui: &mut Ui, state: &mut State) {
    let info = posting::program_info(&state.world);
    let shown_number = number_text(info.number);
    let shown_comment = info.comment.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        let lab = ui.label("Program number");
        if let Some(text) = field(ui, lab.id, "program_number", &shown_number, 60.0, "1", "O0001 when blank (1 to 9999)") {
            state.pending.push_back(CommandKind::SetProgramNumber(text));
        }
    });
    if let Ok(Some(name)) = posting::posted_program_name(&posting::post_of(&state.world), &info, 1) {
        ui.horizontal(|ui| {
            let lab = ui.label("Program name on control");
            ui.label(egui::RichText::new(name).monospace())
                .on_hover_text("what the post writes after BEGIN PGM and END PGM: the program number, or CAMCRAFT when blank. Not the file name and not the comment. With one file per operation: the first program; later ones count up")
                .labelled_by(lab.id);
        });
    }
    ui.horizontal(|ui| {
        let lab = ui.label("Program comment");
        let hover = "the program's comment - the program name on Heidenhain ISO and SINUMERIK, but not on Heidenhain Klartext; \
                     the machine's name when blank. At most 40 characters, no ( ) % ; *";
        if let Some(text) = field(ui, lab.id, "program_comment", &shown_comment, 180.0, "machine name", hover) {
            state.pending.push_back(CommandKind::SetProgramComment(text));
        }
    });
}

/// One draft field, named by its row's `label` (#1119): `Some(typed)` when a commit (Enter or focus loss)
/// changed the value, else `None`. Unfocused, the field shows the
/// document's value, so an undo is seen at once.
fn field(ui: &mut Ui, label: egui::Id, salt: &str, shown: &str, width: f32, hint: &str, hover: &str) -> Option<String> {
    let id = ui.scope_id().with(salt);
    let mut draft: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.to_owned());
    let resp = ui
        .add(TextEdit::singleline(&mut draft).id(id).desired_width(width).hint_text(hint))
        .on_hover_text(hover)
        // #1119: the row's label is the field's accessible name.
        .labelled_by(label);
    if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, draft));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    (resp.lost_focus() && draft.trim() != shown).then_some(draft)
}
