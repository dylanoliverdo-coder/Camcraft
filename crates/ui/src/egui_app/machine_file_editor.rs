//! The Machines pane's file editor (issue #383): one machine file as a
//! property grid in collapsible groups, each field's key in its tooltip
//! and its refusals under it; Save / Save As with their own
//! confirmation; the save blocked while any refusal stands.
//!
//! Provenance: the workflow is specced from the issue (new from
//! template, new blank, edit, Save / Save As to the user machines
//! folder, validation blocks the save); every word and widget is ours.
//! The draft, the grid, the rules and the write live in the app layer
//! (`camcraft_app::machine::{draft, fields, store, validate}`): this
//! file draws what they answer and calls them on a click.
//!
//! Editing a machine FILE is a save with its own confirmation, not a
//! document edit: nothing here queues a command or touches the history
//! (#287 rules). The editor's state is view state like the pane's. It
//! is not the Setup pane's machine window (`machine_editor`), which
//! edits the MOUNTED machine through the undoable `EditMachineApply`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::{RichText, TextEdit, Ui};

use camcraft_app::machine::draft::MachineDraft;
use camcraft_app::machine::fields;
use camcraft_app::machine::store::SaveError;

use super::layout::{button, button_enabled, group_open, list_row, list_row_wrapped, prop_grid, text_field};
use super::machine_axis_chain::{self as axis_chain, AxisForm};
use super::theme::Tokens;

/// The confirmation step a save is waiting on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// Save over the file the draft came from.
    Save(PathBuf),
    /// Pick a file name in the user machines folder.
    SaveAs,
    /// Save As found the name taken: replace it?
    Replace(String),
    /// Close with unsaved edits?
    Discard,
}

/// One machine open in the editor.
pub struct MachineFileEditor {
    pub draft: MachineDraft,
    /// The typed text per field pointer, so a half-typed number (`1.`)
    /// stays as typed while the file holds what it reads as.
    pub buffers: HashMap<String, String>,
    /// The Save As file name being typed.
    pub save_as_name: String,
    /// The new coolant's name being typed.
    pub new_coolant: String,
    /// The new coolant's M code being typed (#869): added with its name,
    /// never codeless.
    pub new_coolant_code: String,
    /// The "add axis" form (#2756).
    pub axis_form: AxisForm,
    pub prompt: Option<Prompt>,
    /// The last save's outcome: (it worked, the words).
    pub status: Option<(bool, String)>,
    /// The draft's refusals as the last frame drew them (#6300): rows of
    /// the Issues card. Replaced each frame, so it never outgrows the
    /// draft's refusals; gone with the editor.
    pub reasons: Vec<String>,
    /// Why the last save did not write (#6300): the editor says only
    /// "Save failed"; this is the Issues card row.
    pub save_error: Option<String>,
    /// Fields typed into in this editor (#6300): only they keep the short
    /// refusal line; a loaded value's refusal is a word plus an Issues row.
    pub typed: std::collections::HashSet<String>,
}

/// What a frame of the editor asks of the pane.
#[derive(Default)]
pub struct EditorOut {
    /// A file was written: re-read the catalogue and select it.
    pub saved: Option<PathBuf>,
    /// The editor closed.
    pub close: bool,
}

impl MachineFileEditor {
    #[must_use]
    pub fn new(draft: MachineDraft) -> Self {
        let save_as_name = draft.suggested_name();
        Self {
            draft,
            buffers: HashMap::new(),
            save_as_name,
            new_coolant: String::new(),
            new_coolant_code: String::new(),
            axis_form: AxisForm::default(),
            prompt: None,
            status: None,
            reasons: Vec::new(),
            save_error: None,
            typed: Default::default(),
        }
    }
}

/// The verdict line for the draft.
pub(crate) fn verdict(n: usize) -> String {
    match n {
        0 => "Validation: passes".to_owned(),
        1 => "Validation: 1 refusal - save blocked".to_owned(),
        n => format!("Validation: {n} refusals - save blocked"),
    }
}

fn saved_words(p: &Path) -> String {
    format!("Saved {}", p.display())
}

/// Run one save and turn its answer into the editor's state.
fn finish(ed: &mut MachineFileEditor, out: &mut EditorOut, r: Result<PathBuf, SaveError>) {
    ed.prompt = None;
    match r {
        Ok(p) => {
            ed.save_error = None;
            ed.status = Some((true, saved_words(&p)));
            out.saved = Some(p);
        }
        Err(SaveError::Exists(p)) => {
            ed.prompt = Some(Prompt::Replace(p.display().to_string()));
        }
        Err(e) => {
            ed.status = Some((false, SAVE_FAILED.to_owned()));
            ed.save_error = Some(e.to_string());
        }
    }
}

/// What a field shows when the refusal is of a value the file already held.
pub(crate) const LOADED_REFUSED: &str = "Refused - see Issues";

/// The one word the editor shows for a save that wrote nothing (#6300).
pub(crate) const SAVE_FAILED: &str = "Save failed - see Issues";

fn prompt(ui: &mut Ui, ed: &mut MachineFileEditor, dir: Option<&Path>, out: &mut EditorOut, pal: &Tokens) {
    let Some(p) = ed.prompt.clone() else { return };
    ui.group(|ui| match p {
        Prompt::Save(path) => {
            list_row_wrapped(ui, format!("Write {}?", path.display()));
            ui.horizontal(|ui| {
                if button(ui, "Write file").clicked() {
                    let r = ed.draft.save();
                    finish(ed, out, r);
                }
                if button(ui, "Cancel").clicked() {
                    ed.prompt = None;
                }
            });
        }
        Prompt::SaveAs => {
            let where_ = dir.map_or_else(|| "no user machines folder".to_owned(), |d| d.display().to_string());
            list_row_wrapped(ui, RichText::new(format!("Save to {where_}")).color(pal.text_dim));
            ui.horizontal(|ui| {
                let l = list_row(ui, "File name");
                text_field(ui, TextEdit::singleline(&mut ed.save_as_name).desired_width(160.0))
                    .labelled_by(l.id)
                    .on_hover_text("A plain name; .mch is added");
            });
            ui.horizontal(|ui| {
                if button(ui, "Write file").clicked() {
                    let name = ed.save_as_name.clone();
                    let r = ed.draft.save_as(dir, &name, false);
                    finish(ed, out, r);
                }
                if button(ui, "Cancel").clicked() {
                    ed.prompt = None;
                }
            });
        }
        Prompt::Replace(path) => {
            list_row_wrapped(ui, format!("{path} exists. Replace it?"));
            ui.horizontal(|ui| {
                if button(ui, "Replace file").clicked() {
                    let name = ed.save_as_name.clone();
                    let r = ed.draft.save_as(dir, &name, true);
                    finish(ed, out, r);
                }
                if button(ui, "Cancel").clicked() {
                    ed.prompt = Some(Prompt::SaveAs);
                }
            });
        }
        Prompt::Discard => {
            list_row(ui, "Discard the unsaved edits?");
            ui.horizontal(|ui| {
                if button(ui, "Discard edits").clicked() {
                    out.close = true;
                }
                if button(ui, "Keep editing").clicked() {
                    ed.prompt = None;
                }
            });
        }
    });
}

/// The pick that leaves a dropdown field's key unstated.
const NONE: &str = "(none)";

/// #2374: a field with a fixed list (the machine's post) is a dropdown;
/// "(none)" is the empty text, so the key goes out of the file.
fn choice(ui: &mut Ui, buf: &mut String, choices: &[String], id: &str) -> egui::Response {
    let shown = if buf.is_empty() { NONE.to_owned() } else { buf.clone() };
    let mut changed = false;
    let mut r = egui::ComboBox::from_id_salt(id)
        .selected_text(shown)
        .width(140.0)
        .show_ui(ui, |ui| {
            changed |= ui.selectable_value(buf, String::new(), NONE).changed();
            for c in choices {
                changed |= ui.selectable_value(buf, c.clone(), c.as_str()).changed();
            }
        })
        .response;
    if changed {
        r.mark_changed();
    }
    r
}

/// Draw the editor. `dir` is the user machines folder Save As writes to.
pub(crate) fn draw(ui: &mut Ui, ed: &mut MachineFileEditor, dir: Option<&Path>, pal: &Tokens, error: egui::Color32) -> EditorOut {
    let mut out = EditorOut::default();
    let refusals = ed.draft.refusals();
    let groups = ed.draft.groups();

    let title = if ed.draft.model().is_empty() { "(no model)".to_owned() } else { ed.draft.model() };
    list_row_wrapped(ui, RichText::new(format!("Editing {title}{}", if ed.draft.dirty { " *" } else { "" })).strong());
    let at = match (&ed.draft.path, ed.draft.read_only) {
        (_, true) => "Shipped machine - read-only; Save As writes your own copy".to_owned(),
        (Some(p), false) => p.display().to_string(),
        (None, false) => "Not saved yet".to_owned(),
    };
    list_row_wrapped(ui, RichText::new(at).small().color(pal.text_dim));

    ui.horizontal_wrapped(|ui| {
        let blocked = !refusals.is_empty();
        let save = button_enabled(ui, !blocked, "Save machine")
            .on_hover_text("Write this machine file (asks first)")
            .on_disabled_hover_text("Save blocked - see Issues");
        if save.clicked() {
            ed.prompt = Some(match (&ed.draft.path, ed.draft.read_only) {
                (Some(p), false) => Prompt::Save(p.clone()),
                _ => Prompt::SaveAs,
            });
        }
        let save_as = button_enabled(ui, !blocked, "Save machine as...")
            .on_hover_text("Write a copy to your machines folder")
            .on_disabled_hover_text("Save blocked - see Issues");
        if save_as.clicked() {
            ed.prompt = Some(Prompt::SaveAs);
        }
        if button(ui, "Close editor").on_hover_text("Leave the editor").clicked() {
            if ed.draft.dirty {
                ed.prompt = Some(Prompt::Discard);
            } else {
                out.close = true;
            }
        }
    });
    prompt(ui, ed, dir, &mut out, pal);
    if let Some((ok, words)) = &ed.status {
        let ink = if *ok { pal.accent } else { error };
        list_row_wrapped(ui, RichText::new(words.as_str()).color(ink));
    }

    let ink = if refusals.is_empty() { pal.accent } else { error };
    list_row(ui, RichText::new(verdict(refusals.len())).color(ink).strong());
    // A refusal about an axis itself shows at its row in the chain. The
    // chain's rows, notes and keys are built once per edit (#2238).
    let chain = crate::frame_cost::time("ui/machines.editor.axis_chain.view", || ed.draft.chain_view());
    // A refusal that sits at no field is a row of the Issues card only
    // (#6300); the ones at a field or an axis row stay there, as the one
    // line for the value being typed.
    ed.reasons = refusals.iter().map(ToString::to_string).collect();
    if fields::unplaced(&groups, &refusals).into_iter().any(|r| !chain.at_a_row(&r.key)) {
        list_row(ui, RichText::new("See Issues").color(pal.text_dim));
    }
    ui.add_space(4.0);

    let chain_edit = crate::frame_cost::time("ui/machines.editor.axis_chain", || {
        axis_chain::draw(ui, &chain, &mut ed.axis_form, &refusals, pal, error)
    });

    let mut edits: Vec<(String, fields::FieldKind, String)> = Vec::new();
    let mut add_coolant = false;
    let mut remove_coolant: Option<String> = None;
    for g in &groups {
        group_open(ui, &g.title, None, true, |ui| {
            if g.fields.is_empty() {
                list_row(ui, RichText::new("none stated").color(pal.text_dim));
            }
            prop_grid(ui, &format!("machine-edit-{}", g.title), |ui| {
                for f in &g.fields {
                    let tip = format!("Key: {}", f.key);
                    let l = list_row(ui, &f.label).on_hover_text(&tip);
                    let buf = ed.buffers.entry(f.pointer.clone()).or_insert_with(|| f.value.clone());
                    // The id comes from the key, not the field's place in the
                    // frame: a refusal row that comes or goes above the field
                    // must not take its focus mid-word.
                    let r = if f.choices.is_empty() {
                        let id = ("machine-field", &f.pointer);
                        text_field(ui, TextEdit::singleline(buf).id_salt(id).desired_width(140.0).hint_text("not stated"))
                    } else {
                        choice(ui, buf, &f.choices, &f.pointer)
                    };
                    let r = r.labelled_by(l.id).on_hover_text(&tip);
                    if r.changed() {
                        ed.typed.insert(f.pointer.clone());
                        edits.push((f.pointer.clone(), f.kind, buf.clone()));
                    }
                    ui.end_row();
                    let mine = f.refusals(&refusals);
                    if !mine.is_empty() && !ed.typed.contains(&f.pointer) {
                        list_row(ui, "");
                        list_row(ui, RichText::new(LOADED_REFUSED).color(error));
                        ui.end_row();
                    } else {
                        for refusal in mine {
                            list_row(ui, "");
                            super::error_text::error_text(ui, error, &refusal.to_string());
                            ui.end_row();
                        }
                    }
                }
            });
            if g.title == "Coolant codes" {
                // One remove per coolant (#869), the seeded Flood included;
                // wrapped so a narrow pane never clips a button.
                ui.horizontal_wrapped(|ui| {
                    for f in &g.fields {
                        let words = format!("Remove {}", f.label.trim_end_matches(" code"));
                        if button(ui, words).on_hover_text("Remove this coolant from the machine").clicked() {
                            remove_coolant = Some(f.pointer.clone());
                        }
                    }
                });
                // A new coolant is added with its code, never without.
                prop_grid(ui, "machine-edit-new-coolant", |ui| {
                    let l = list_row(ui, "New coolant");
                    text_field(ui, TextEdit::singleline(&mut ed.new_coolant).desired_width(100.0).hint_text("Air"))
                        .labelled_by(l.id);
                    ui.end_row();
                    let c = list_row(ui, "New coolant code");
                    text_field(ui, TextEdit::singleline(&mut ed.new_coolant_code).desired_width(100.0).hint_text("M7"))
                        .labelled_by(c.id);
                    ui.end_row();
                });
                if button(ui, "Add coolant").on_hover_text("Add a coolant and its M code to the tool station").clicked() {
                    add_coolant = true;
                }
            }
        });
    }
    for (pointer, kind, text) in edits {
        if let Err(e) = ed.draft.set(&pointer, kind, &text) {
            ed.status = Some((false, e));
        }
    }
    if add_coolant {
        // Kept as typed on a refusal, so a missing code is the only fix.
        match ed.draft.add_coolant(&ed.new_coolant, &ed.new_coolant_code) {
            Ok(()) => {
                ed.new_coolant.clear();
                ed.new_coolant_code.clear();
            }
            Err(e) => ed.status = Some((false, e)),
        }
    }
    if let Some(pointer) = remove_coolant {
        match ed.draft.remove_coolant(&pointer) {
            // The list's indices shifted: re-seed every buffer from the file.
            Ok(()) => {
                ed.buffers.clear();
                ed.typed.clear();
            }
            Err(e) => ed.status = Some((false, e)),
        }
    }
    // Last, so this frame's fields wrote to the pointers they drew.
    if let Some(edit) = chain_edit {
        match axis_chain::apply(&mut ed.draft, &mut ed.axis_form, edit) {
            // The parts' pointers shifted: re-seed every buffer from the file.
            Ok(()) => {
                ed.buffers.clear();
                ed.typed.clear();
            }
            Err(e) => ed.status = Some((false, e)),
        }
    }
    out
}
