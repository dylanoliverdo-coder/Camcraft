//! #4334 (U8 of #3663): the frame of the tool library's editors. A header
//! with the way back to the list and the name (the tool, the holder or the
//! component), and the editor's footer: a hint on the left; Duplicate,
//! Cancel, Apply and (#7697) Delete on the tool editor. Flow v2 slice 34a:
//! the pages stand under the shared library frame's page switch, and a list
//! page has the item actions and Close in its footer (`window`).
//! #4338 (U12): a user holder in the holder form has Duplicate, Cancel and
//! Apply too, and the hint says how many tools Apply updates.
//! Provenance: our own dialog frame after the #3663 mock-ups and the egui
//! panel docs; no HSMWorks material involved.
//! #5958: the kit `Window` draws the title and the close button above
//! this header row, and this footer row stands in its footer band
//! (`window`).

use crate::egui_app::layout::button;
use egui::{Align, Layout, RichText, Ui};

use crate::state::{LibraryPage, State, ToolSource};

/// The way back from an editor to its list.
pub(crate) const BACK: &str = "‹ List";
/// The footer's button on a list page (the kit's own).
#[cfg(test)]
pub(crate) const CLOSE: &str = "Close";
/// #5958: the kit title row's close button: its AccessKit name is the
/// kit's `ui.close` word (`layout::kit_text`).
#[cfg(test)]
pub(crate) const CLOSE_WINDOW: &str = crate::egui_app::layout::KIT_CLOSE;
pub(crate) const DUPLICATE: &str = "Duplicate";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const APPLY: &str = "Apply";
/// Flow v2 slice 36: the tool editor's own footer words (the kit's buttons).
/// The way out of the tool editor is the way back to its list.
#[cfg(test)]
pub(crate) const CLOSE_EDITOR: &str = BACK;
pub(crate) const REVERT: &str = "Revert";
/// Slice 36b: the primary of a new tool's draft.
pub(crate) const ADD_TOOL: &str = "Add tool";
/// The footer hints.
pub(crate) const HINT_LIBRARY: &str = "Click a document component to edit it.";
pub(crate) const HINT_COMPONENT: &str = "Apply component changes each tool built from it in one undo step.";
pub(crate) const HINT_USER_HOLDER: &str = "Apply updates each tool that uses the holder. It is one undo step.";
/// The `frame_cost` names of the header and the footer (crates/ui/AGENTS.md "Frame cost").
pub(crate) const HEADER_SPAN: &str = "ui/tool_library.header";
pub(crate) const FOOTER_SPAN: &str = "ui/tool_library.footer";
/// Why the tool editor's Duplicate is disabled: the draft has unapplied
/// edits, which the copy would not carry (#4340).
pub(crate) const DUPLICATE_DIRTY: &str = "the draft has unapplied changes: Apply or Revert them first";
/// #4506: the same, naming each draft that holds unapplied edits.
pub(crate) fn duplicate_dirty(drafts: &[&str]) -> String {
    if drafts.is_empty() {
        return DUPLICATE_DIRTY.to_owned();
    }
    format!("unapplied changes in {}: Apply or Revert them first", drafts.join(", "))
}

/// What the window shows; the header and the footer follow it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Face {
    /// A list page: the tools (from a source) or the holders.
    List(LibraryPage, ToolSource),
    /// The tool editor, by the tool's name.
    Tool { name: String },
    /// The component editor, by the draft's name.
    Component(String),
    /// #4338: a user holder in the holder form.
    UserHolder,
    /// A shipped holder, or a tool of the Library page, open read-only.
    Whole(LibraryPage),
}

impl Face {
    /// An editor is open: the header offers the way back.
    pub(crate) fn has_back(&self) -> bool {
        !matches!(self, Face::List(..))
    }
}

/// What the user asked of the frame this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Page(LibraryPage),
    /// Flow v2 slice 34a: a tool page of the window, by its source.
    Source(ToolSource),
    Back,
    Close,
    Cancel,
    Apply,
    /// Flow v2 slice 36: drop each draft of the open tool; the editor stays.
    Revert,
}

/// The face of the open window, or `None` when it is closed.
#[must_use]
pub(crate) fn face(state: &State) -> Option<Face> {
    let v = state.tool_library.as_ref()?;
    if let Some(d) = &v.component_edit {
        return Some(if d.shape.is_some() { Face::UserHolder } else { Face::Component(d.name.clone()) });
    }
    let picked = match v.page {
        LibraryPage::Holders => v.holders.open.is_some(),
        LibraryPage::Tools => v.editor.is_none() && v.source == ToolSource::Catalog && v.shelf.library.selected.is_some(),
    };
    if picked && v.shelf.whole.is_some() {
        return Some(Face::Whole(v.page));
    }
    Some(match v.page {
        LibraryPage::Tools => match &v.editor {
            Some(e) => Face::Tool { name: e.draft.name.clone() },
            None => Face::List(LibraryPage::Tools, v.source),
        },
        LibraryPage::Holders => Face::List(LibraryPage::Holders, v.source),
    })
}

/// The header row of an editor (and of the component list): the way back and
/// the name. The other list pages have none: the kit window names them.
pub(crate) fn header(ui: &mut Ui, face: &Face) -> Option<Ask> {
    let _s = crate::frame_cost::span(HEADER_SPAN);
    let mut ask = None;
    ui.horizontal(|ui| {
        if face.has_back() && button(ui, BACK).on_hover_text("back to the list; a change that is not applied keeps this page open").clicked() {
            ask = Some(Ask::Back);
        }
        match face {
            Face::List(..) => {
                if button(ui, BACK).on_hover_text("back to the tools").clicked() {
                    ask = Some(Ask::Back);
                }
                ui.label(title(ui, super::item_actions::COMPONENTS.trim_end_matches('…')));
            }
            // These have a heading of their own (`whole::head`).
            Face::Tool { .. } | Face::Whole(_) | Face::UserHolder => {}
            Face::Component(name) => {
                ui.label(title(ui, name));
                ui.weak("component");
            }
        }
    });
    ask
}

/// What the footer reads that the frame cannot: whether the component
/// draft differs.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    pub changed: bool,
}

/// The footer row in the kit's footer band: the hint on the left and the
/// face's buttons on the right.
pub(crate) fn footer(ui: &mut Ui, face: &Face, draft: &Draft) -> Option<Ask> {
    let component_changed = draft.changed;
    let _s = crate::frame_cost::span(FOOTER_SPAN);
    let mut ask = None;
    ui.horizontal(|ui| {
        ui.weak(hint(face));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match face {
            // The kit's own buttons stand at the right of these pages.
            Face::List(..) | Face::Tool { .. } | Face::Whole(_) | Face::UserHolder => {}
            Face::Component(_) => {
                if primary(ui, super::component_edit::APPLY, component_changed)
                    .on_hover_text("write this draft to the component and each tool built from it (one undo step)")
                    .on_disabled_hover_text("the draft does not differ from the component")
                    .clicked()
                {
                    ask = Some(Ask::Apply);
                }
                if button(ui, CANCEL).on_hover_text("drop the unapplied draft and go back to the list").clicked() {
                    ask = Some(Ask::Cancel);
                }
            }
        });
    });
    ask
}

/// The footer's hint for `face`.
#[must_use]
pub(crate) fn hint(face: &Face) -> &'static str {
    match face {
        Face::List(..) => HINT_LIBRARY,
        Face::Tool { .. } | Face::Whole(_) => "",
        Face::Component(_) => HINT_COMPONENT,
        Face::UserHolder => HINT_USER_HOLDER,
    }
}

/// The header's title: a little larger than the body text, in the body
/// ink (the theme's strong ink is not readable on every window fill).
fn title(ui: &Ui, text: &str) -> RichText {
    RichText::new(text).size(15.0).color(ui.visuals().text_color())
}

/// The primary button: filled with the theme's accent while enabled.
fn primary(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    // #655: the SolidCraft kit's primary button while enabled.
    if enabled {
        super::super::layout::kit_primary(ui, true, label)
    } else {
        super::super::layout::kit_button(ui, false, false, label)
    }
}
