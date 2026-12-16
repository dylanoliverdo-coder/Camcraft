//! The Machines pane (issue #287, first slice): a dockable, read-only
//! browser of every machine definition the app can name - the shipped
//! library and the document's own `.mch` file - with each machine's
//! grouped properties and its validation, refusal by refusal.
//!
//! Provenance: the workflow is specced from the issue (list, inspect,
//! validate machine configurations); every word and widget here is
//! ours. The catalogue, the sheet and the rules live in the app layer
//! (`camcraft_app::machine::library` / `validate`): this pane only draws
//! what they answer - it reads no file itself.
//!
//! View state only: which row is selected and the cached catalogue are
//! ephemeral like the dock (never a command, never saved). #383 adds
//! the file editor (`machine_file_editor`): New blank, New from
//! template and Edit open a machine FILE for editing, saved with its
//! own confirmation - still no command, no history. The one document
//! change the pane makes is "Use for this setup" (#384): it only queues
//! `CommandKind::UseCatalogueMachine`, routed like every machine verb
//! (#343): the undoable `SetSetupMachine` when the active setup owns its
//! machine, else `LoadMachine`; a refused or already-mounted machine
//! leaves the button disabled with the reason beside it.

use std::path::{Path, PathBuf};

use egui::{RichText, ScrollArea, Ui};

use camcraft_app::machine::draft::MachineDraft;
use camcraft_app::machine::library::{self, MachineEntry, MachineSource};
use camcraft_app::machine::{store, Kind};

use super::machine_file_editor::{self as file_editor, MachineFileEditor};

use super::colorvision::text_inks;
use super::layout::{button, button_enabled, button_enabled_fill, group_open, list_row, list_row_wrapped, prop_grid};
use super::theme::Tokens;
use crate::state::{CommandKind, State};
use crate::shortcut_keys::chord;

/// The pane's view state.
#[derive(Default)]
pub struct MachinesPane {
    /// The catalogue as last read; `None` = read it on the next draw.
    pub list: Option<Vec<MachineEntry>>,
    /// The document's machine path the catalogue was read for - a new
    /// mount re-reads it (the document's file is one of the entries).
    pub listed_for: String,
    /// The selected row, an index into `list`.
    pub selected: Option<usize>,
    /// The user machines folder: `None` = not resolved yet (resolved
    /// once, `store::user_dir`); `Some(None)` = there is none. Tests
    /// point it at a temp folder.
    pub user_dir: Option<Option<PathBuf>>,
    /// The machine file open in the editor, if any.
    pub editor: Option<MachineFileEditor>,
    /// The kind filter (#816): `None` = "All", else an index into
    /// `KINDS`. Filters the list and picks the kind New blank starts;
    /// under "All" New blank is disabled.
    pub kind_filter: Option<usize>,
    /// The last machine file that did not open (#6300): its name and the
    /// reason. The pane says only "Cannot open"; the reason is a row of
    /// the Issues card. Dropped on a new pick, a good open and a re-read,
    /// so it holds one entry at most.
    pub open_error: Option<(String, String)>,
}

/// The kinds New blank offers, in the combo's order.
const KINDS: [Kind; 8] = [
    Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma,
    Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm,
];

mod order;
pub(crate) use order::display_order;
#[cfg(test)]
pub(crate) use order::natural_cmp;

/// The dropdown's first entry: no filter, New blank shut.
pub(crate) const ALL_KINDS: &str = "All";

/// Does the entry show under the kind filter? A machine whose file
/// states no kind shows only under "All".
pub(crate) fn matches_filter(e: &MachineEntry, want: Option<Kind>) -> bool {
    want.is_none_or(|k| e.kind == Some(k))
}

/// A list row's words: name, then kind, axes and units - unique per
/// entry in practice, and what a test finds the row by.
pub(crate) fn row_label(e: &MachineEntry) -> String {
    let kind = e.kind.map_or("?", |k| k.word());
    let mut axes: String = e.axes.concat();
    axes.push_str(&e.rotaries.concat());
    if axes.is_empty() {
        axes.push('?');
    }
    let mark = if e.is_valid() { "" } else { "  [refused]" };
    let session = session_suffix(&e.source);
    format!("{}  ({kind}, {axes}, {}){session}{mark}", e.name, e.units)
}

pub(super) fn session_suffix(source: &MachineSource) -> &'static str {
    match source {
        MachineSource::File(path) if camcraft_app::session_files::has_machine(path) => " (this session)",
        _ => "",
    }
}

/// The validation heading for an entry.
pub(crate) fn verdict(e: &MachineEntry) -> String {
    match e.refusals.len() {
        0 => "Validation: passes".to_owned(),
        1 => "Validation: 1 refusal".to_owned(),
        n => format!("Validation: {n} refusals"),
    }
}

/// Where the machine file dialog ("Load other") starts (#2358): the
/// user machines folder when it exists, else `None` - the dialog's own
/// default.
pub(crate) fn dialog_start(user_dir: Option<&Path>) -> Option<&Path> {
    user_dir.filter(|d| d.is_dir())
}

/// The user machines folder, resolved once (`store::user_dir`) and kept
/// on the pane; tests point it at a temp folder.
pub(crate) fn user_dir(state: &mut State) -> Option<PathBuf> {
    state.machines_pane.user_dir.get_or_insert_with(store::user_dir).clone()
}

/// Make sure the catalogue is current: read once, and again when the
/// document mounts a different machine. The Setup page's library list
/// reads the same catalogue (#2358).
pub(crate) fn refresh(state: &mut State) {
    let (path, _) = camcraft_app::machine::of(&state.world);
    let dir = user_dir(state);
    let p = &mut state.machines_pane;
    if p.list.is_none() || p.listed_for != path {
        let list = library::enumerate_with(&state.world, dir.as_deref());
        if p.selected.is_some_and(|i| i >= list.len()) {
            p.selected = None;
        }
        p.list = Some(list);
        p.listed_for = path;
        p.open_error = None;
    }
}

/// The one word the pane keeps for a machine file that did not open (#6300);
/// the reason is a row of the Issues card (`issues_card::machine_reasons`).
pub(crate) const OPEN_FAILED: &str = "Cannot open - see Issues";

/// The words under a refused machine that cannot be assigned (#6300).
pub(crate) const CANNOT_ASSIGN: &str = "Cannot assign - fails validation";

/// Under a refused machine that is only viewed: its refusals open in the editor.
pub(crate) const VIEWED_HINT: &str = "Edit machine shows each refusal in Issues";

/// The pane's assign button label (a test finds it by these words).
pub(crate) const USE_FOR_SETUP: &str = "Use for this setup";

pub(crate) fn draw(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    refresh(state);
    let inks = text_inks(ui, &state.session_prefs);
    let mounted = camcraft_app::machine::of(&state.world).0;
    let mut assign = None;
    let p = &mut state.machines_pane;
    let Some(list) = p.list.as_ref() else { return };
    let mut reread = false;
    let want = p.kind_filter.and_then(|i| KINDS.get(i)).copied();
    let shown = list.iter().filter(|e| matches_filter(e, want)).count();
    ui.horizontal(|ui| {
        let count = if want.is_some() {
            format!("{shown} of {} machines", list.len())
        } else {
            format!("{} machines", list.len())
        };
        list_row(ui, RichText::new(count).color(pal.text_dim));
        if button(ui, "Refresh")
            .on_hover_text("Read the machine files again")
            .clicked()
        {
            // #2380: read the shipped folders again, then the catalogue.
            camcraft_app::posting::rescan();
            reread = true;
        }
    });
    let picked = p.selected.and_then(|i| list.get(i)).map(|e| e.source.clone());
    let mut open: Option<Result<MachineDraft, String>> = None;
    if p.editor.is_none() {
        ui.horizontal_wrapped(|ui| {
            let cb = egui::ComboBox::from_id_salt("machines-new-kind")
                .selected_text(want.map_or(ALL_KINDS, |k| k.word()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.kind_filter, None, ALL_KINDS);
                    for (i, k) in KINDS.iter().enumerate() {
                        ui.selectable_value(&mut p.kind_filter, Some(i), k.word());
                    }
                });
            super::fields::named(cb.response, "Filter machines by kind");
            // A blank file needs a kind: shut under "All", accent-filled
            // once a kind is picked, its label then in the on-accent ink
            // (#5546: 4.5:1 on the accent fill; disabled stays plain).
            let label = RichText::new("New blank");
            let label = if want.is_some() { label.color(super::theme::on_accent(pal)) } else { label };
            if button_enabled_fill(ui, want.is_some(), label, want.is_some().then_some(pal.accent_fill()))
                .on_hover_text("A new machine file with the keys its kind requires")
                .on_disabled_hover_text("Pick a kind first")
                .clicked()
                && let Some(kind) = want
            {
                open = Some(Ok(MachineDraft::blank(kind)));
            }
            let has = picked.is_some();
            if button_enabled(ui, has, "New from template")
                .on_hover_text("A new machine file copied from the selected machine")
                .on_disabled_hover_text("Select a machine to copy")
                .clicked()
                && let Some(src) = &picked
            {
                open = Some(MachineDraft::from_template(src).map_err(|r| r.to_string()));
            }
            if button_enabled(ui, has, "Edit machine")
                .on_hover_text("Edit the selected machine file (a shipped one saves as a copy)")
                .on_disabled_hover_text("Select a machine to edit")
                .clicked()
                && let Some(src) = &picked
            {
                open = Some(MachineDraft::open(src).map_err(|r| r.to_string()));
            }
        });
    }
    match open {
        Some(Ok(d)) => {
            p.open_error = None;
            p.editor = Some(MachineFileEditor::new(d));
        }
        Some(Err(e)) => {
            let name = picked.as_ref().map_or_else(String::new, |s| s.label());
            p.open_error = Some((name, e));
        }
        None => {}
    }
    if p.open_error.is_some() {
        list_row(ui, RichText::new(OPEN_FAILED).color(inks.error));
    }
    ui.separator();
    let mut chose = None;
    ScrollArea::vertical()
        .id_salt("machines-list")
        .max_height((ui.available_height() * 0.4).max(80.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if shown == 0 {
                list_row(ui, RichText::new("No machines of this kind.").color(pal.text_dim));
            }
            for i in display_order(list, want) {
                let Some(e) = list.get(i) else { continue };
                let r = ui
                    .selectable_label(p.selected == Some(i), row_label(e))
                    .on_hover_text(e.source.label());
                if r.clicked() {
                    chose = Some(i);
                }
                if r.double_clicked() && e.assign_block(&state.world).is_none() {
                    assign = Some(e.source.clone());
                }
            }
        });
    if let Some(i) = chose {
        p.selected = Some(i);
        p.open_error = None;
    }
    // A selection the filter hides is dropped, so no hidden row stays
    // the target of Edit / Use for this setup.
    if p.selected
        .and_then(|i| list.get(i))
        .is_some_and(|e| !matches_filter(e, want))
    {
        p.selected = None;
    }
    // Assignment stays outside both scroll areas. Read the current pick,
    // including a row selected during this frame, for its refusal reason.
    if let Some(e) = p.selected.and_then(|i| list.get(i)) {
        if e.source.mount_path() != mounted {
            list_row_wrapped(ui, RichText::new(format!(
                "Selected: {} - not yet this setup's machine", e.name
            )).color(pal.text_dim));
        }
        let why = e.assign_block(&state.world);
        let r = button_enabled(ui, why.is_none(), USE_FOR_SETUP);
        match &why {
            None => {
                if r.on_hover_text(format!("Make this the setup's machine ({} undoes it)", chord("Z"))).clicked() {
                    assign = Some(e.source.clone());
                }
            }
            Some(why) => {
                // A refused machine says only that (#6300): its refusals are
                // rows of the Issues card. "Already the setup's machine" is a
                // state, not a refusal, and stays in words.
                let words =
                    if e.refusals.is_empty() { format!("Cannot assign: {why}") } else { CANNOT_ASSIGN.to_owned() };
                r.on_disabled_hover_text(&words);
                list_row_wrapped(ui, RichText::new(words).color(pal.text_dim));
            }
        }
    }
    if let Some(source) = assign {
        state.pending.push_back(CommandKind::UseCatalogueMachine(source));
    }
    ui.separator();
    if let Some(ed) = p.editor.as_mut() {
        let dir = p.user_dir.clone().flatten();
        // Full width like the list: shrunk to its content, the editor
        // kept last frame's width and clipped the axis chain's rows.
        let out = ScrollArea::vertical()
            .id_salt("machines-editor")
            .auto_shrink([false, true])
            .show(ui, |ui| file_editor::draw(ui, ed, dir.as_deref(), pal, inks.error))
            .inner;
        if out.close {
            p.editor = None;
        }
        if let Some(saved) = out.saved {
            // Re-read the catalogue and select the file just written.
            let world_list = library::enumerate_with(&state.world, dir.as_deref());
            let p = &mut state.machines_pane;
            p.selected = world_list
                .iter()
                .position(|e| matches!(&e.source, MachineSource::File(f) if *f == saved));
            p.list = Some(world_list);
        } else if reread {
            p.list = None;
        }
        return;
    }
    let Some(e) = p.selected.and_then(|i| list.get(i)) else {
        list_row(ui, RichText::new("Select a machine to see its properties.").color(pal.text_dim));
        if reread {
            p.list = None;
        }
        return;
    };
    ScrollArea::vertical().id_salt("machines-detail").auto_shrink([false, true]).show(ui, |ui| {
        list_row_wrapped(ui, RichText::new(&e.name).strong());
        list_row_wrapped(ui, RichText::new(e.source.label()).small().color(pal.text_dim));
        let ink = if e.is_valid() { pal.accent } else { inks.error };
        list_row(ui, RichText::new(verdict(e)).color(ink).strong());
        // The refusals are rows of the Issues card only for the machine in use
        // or open in the editor (#6300); a machine only viewed raises no issue.
        if !e.refusals.is_empty() {
            let hint = if e.source.mount_path() == mounted { "See Issues" } else { VIEWED_HINT };
            list_row(ui, RichText::new(hint).color(pal.text_dim));
        }
        ui.add_space(4.0);
        for g in &e.groups {
            group_open(ui, &g.title, None, true, |ui| {
                prop_grid(ui, &format!("machine-{}", g.title), |ui| {
                    for (label, value) in &g.rows {
                        list_row(ui, label);
                        list_row_wrapped(ui, value);
                        ui.end_row();
                    }
                });
            });
        }
    });
    if reread {
        p.list = None;
    }
}
