//! #3892 (U1 of #3663): the tool library window. It replaces the old
//! "Tool library" dock tab: a non-modal in-app `egui::Window` that can stay
//! open beside the viewport while Properties shows its own subject. Each
//! door (the ribbon's Tools cell, the View menu, the gate route) opens it
//! through `actions::target` with the empty tool name.
//! #3893 (U2), flow v2 slice 36: a tool opens in the window's one editor
//! (`tool_editor`), in the place of the detail card beside the list. One
//! Apply lands the draft through `ChangeTool` (the number through
//! `SetToolNumber`, a picked holder through `SetToolHolder`), and leaving the
//! editor applies it too (`leave`). The window's draft is its own
//! (`ToolLibraryView::editor`), so Properties' draft never mixes with it.
//! #3894 (U3): the editor shows the tool above its tabs - an orbitable 3D
//! model (the default) or a to-scale side view with dimension lines
//! (`preview`). Display only.
//! #3895 (U4): the Tool tab's assembly group sets the holder, the gauge
//! length and the stick-out from the window's own holder draft; Apply
//! holder is the one undoable `SetToolBody::library`.
//! #3896 (U5): the Recipes tab shows the cutting data per material with
//! the surface speed and the feed per tooth. "Suggest" and "Copy from
//! tool" fill the window's draft only; the same Apply lands it.
//! #3897 (U6): a "Cutting tools | Holders" switch heads the window; the
//! Holders page lists the built-in holders by taper and opens one in a
//! read-only holder view (`holders`, `holder_view`).
//! #3898 (U7): the tools list has a "My library" source (`components`)
//! with the component library and the document's component table; a
//! document component opens in the component editor (`component_edit`),
//! which stands in for the page; the Holders page lists the user holders
//! of the document; the Tool tab's assembly group has the tool's
//! component stack (`stack`). Each document change is one undoable
//! command.
//! #4334 (U8): one frame around the pages (`frame`): a header with the
//! way back, the name and the Cutting tools | Holders tabs, and one footer
//! with a hint and the page's buttons (Close; Duplicate, Cancel, Apply).
//! #4335 (U9): the tool list has one header row and one search box
//! (`list_header`, `search`).
//! #4338 (U12): the Holders page has one header row with a search, and a
//! user holder opens in the holder form (`holder_form`): each field an
//! input, the drawing, the tools that use it; Apply is one undoable
//! `EditDocumentComponent` that derives each of those tools again.
//! #4339: "Convert to components…" opens a preview in place of the tool
//! list (`convert`); its ticked rows convert in one undo step.
//! #7697: the tool editor's Delete asks first and queues the same
//! `CommandKind::DeleteTool` that Properties' page queues, so the window
//! is one door to a document tool - open, edit and delete - and the
//! Browser no longer lists the tools.
//! Provenance: our own window, after the tool shape window pattern
//! (`pages::tool_shape_editor_window`) and the egui `Window` docs; no
//! HSMWorks material involved.

pub(crate) mod assembly_group;
pub(crate) mod categories;
pub(crate) mod component_edit;
pub(crate) mod components;
pub(crate) mod convert;
mod delete_prompt;
mod details_tab;
pub(crate) mod frame;
pub(crate) mod holder_drawing;
pub(crate) mod holder_form;
/// #3908: display only - private to this window, so no law can read it.
mod flutes;
pub(crate) mod holder_shelf;
pub(crate) mod holder_view;
pub(crate) mod help;
pub(crate) mod holders;
pub(crate) mod indexable_mill;
pub(crate) mod list;
pub(crate) mod item_actions;
pub(crate) mod leave;
mod list_rows;
pub(crate) mod shelf_rows;
pub(crate) mod tool_card;
pub(crate) mod model;
mod model_mesh;
pub(crate) mod library_diff;
pub(crate) mod pick;
pub(crate) mod my_tools;
pub(crate) mod preview;
pub(crate) mod recipes_actions;
pub(crate) mod recipes_derived;
pub(crate) mod recipes_fill;
pub(crate) mod recipes_held;
pub(crate) mod recipes_speeds;
pub(crate) mod recipes_tab;
pub(crate) mod remove_unused;
pub(crate) mod search;
pub(crate) mod side_view;
pub(crate) mod stack;
/// #4451: display only - in `crates/ui`, so no law can read it. #4452:
/// the Properties side preview (`tool_preview`) draws the teeth too.
pub(crate) mod thread_form;
pub(crate) mod tool_editor;
pub(crate) mod tool_tab;
pub(crate) mod whole;
/// #5958: the frame on the kit `Window`.
mod window;
pub(crate) use window::tool_library_window;
#[cfg(test)]
pub(crate) use window::PAGES;

use egui::Ui;

use crate::state::{LibraryPage, State, ToolLeave, ToolSource};

/// The window's title, and its AccessKit name.
pub(crate) const TITLE: &str = "Tool library";
/// #3897: the label of the holders' page in the page switch.
pub(crate) const HOLDERS_PAGE: &str = "Holders";

/// The page the window shows: the component editor stands in for the
/// page while it is open (#3898).
fn page(ui: &mut Ui, state: &mut State) {
    let Some(page) = state.tool_library.as_ref().map(|v| v.page) else {
        return;
    };
    if let Some(d) = state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()) {
        // The holder form has a page of its own (`holder_form::page`).
        if d.shape.is_none() {
            component_edit::draw(ui, state);
        }
        return;
    }
    match page {
        LibraryPage::Tools => tools_page(ui, state),
        // The Holders page is a list page of the window (`holder_shelf`).
        LibraryPage::Holders => {}
    }
}

/// Do what the frame was asked. No way out drops an edit without a word
/// (#8275, review of #8822): leaving the tool editor applies its draft or
/// stays (`leave`), from each page that stands over it too; the form of a
/// holder or a component stays until Apply, Revert or Cancel.
fn act(state: &mut State, face: &frame::Face, ask: frame::Ask) {
    use frame::{Ask, Face};
    match (ask, face) {
        // A draft of a holder is neither lost nor written on the way out.
        (Ask::Back | Ask::Close | Ask::Page(_) | Ask::Source(_), Face::UserHolder | Face::Component(_)) if component_edit::changed(state) => {
            let (what, how) = if *face == Face::UserHolder { ("holder", "Revert") } else { ("component", "Cancel") };
            state.refuse(crate::state::ErrorScope::Tool, format!("the {what} has changes that are not applied: Apply or {how} first"));
        }
        // The page was opened from the tool editor: its draft stands.
        (Ask::Source(source), Face::List(LibraryPage::Holders, _) | Face::Whole(_) | Face::UserHolder | Face::Component(_)) if open_tool(state) => {
            component_edit::close(state);
            if source == ToolSource::Document { state.show_library_page(LibraryPage::Tools) } else { leave::ask(state, ToolLeave::Source(source)) }
        }
        (Ask::Page(p), Face::Tool { .. }) => leave::ask(state, ToolLeave::Page(p)),
        (Ask::Source(source), Face::Tool { .. }) => leave::ask(state, ToolLeave::Source(source)),
        (Ask::Page(p), _) => {
            state.show_library_page(p);
            component_edit::close(state);
        }
        (Ask::Source(source), _) => {
            state.show_library_page(LibraryPage::Tools);
            state.close_tool_in_library();
            if let Some(v) = state.tool_library.as_mut() {
                v.component_edit = None;
                v.convert = None;
                v.source = source;
            }
        }
        (Ask::Revert, Face::UserHolder) => holder_form::revert(state),
        (Ask::Close, _) => leave::ask(state, ToolLeave::Window),
        (Ask::Back | Ask::Cancel, Face::Component(_) | Face::UserHolder) => component_edit::close(state),
        (Ask::Back | Ask::Cancel, Face::Whole(_)) => {
            if let Some(v) = state.tool_library.as_mut() {
                v.shelf.whole = None;
            }
        }
        // Cancel on a new tool drops its draft: that is what it says.
        (Ask::Back | Ask::Cancel, Face::Tool { .. }) if state.library_draft_is_new() => state.close_tool_in_library(),
        (Ask::Back | Ask::Cancel, Face::Tool { .. }) => leave::ask(state, ToolLeave::Editor),
        // The component list: back to the tools that can be added.
        (Ask::Back, Face::List(..)) => {
            if let Some(v) = state.tool_library.as_mut() {
                v.source = ToolSource::Catalog;
            }
        }
        (Ask::Cancel, Face::List(..)) => {}
        (Ask::Apply, Face::Component(_)) => component_edit::apply(state),
        (Ask::Apply, Face::UserHolder) => holder_form::apply(state),
        (Ask::Apply, Face::Tool { .. }) if state.library_draft_is_new() => leave::add(state),
        (Ask::Apply, Face::Tool { .. }) => leave::apply(state),
        (Ask::Revert, Face::Tool { .. }) => leave::revert(state),
        (Ask::Apply | Ask::Revert, _) => {}
    }
}

fn open_tool(state: &State) -> bool {
    state.tool_library.as_ref().is_some_and(|v| v.open_tool().is_some())
}

/// #7697: ask before deleting the tool the editor shows. The question names
/// it (`delete_prompt::show_tool`), and it is only asked while the document
/// owns the name - never for a catalog entry or a tool another door removed.
fn ask_tool_delete(state: &mut State, name: &str) {
    if !owns_tool(state, name) {
        return;
    }
    if let Some(v) = state.tool_library.as_mut() {
        v.tool_delete_ask = Some(name.to_owned());
    }
}

/// #7697: true when the document owns a tool of that name - the same test
/// the library list's Document rows make (`State::tool_names`) and the
/// Browser's menus made, so a catalog name, a library component or a name
/// that is gone is never offered a delete.
#[must_use]
pub(super) fn owns_tool(state: &State, name: &str) -> bool {
    camcraft_app::model::find_by_name(&state.world, name)
        .is_some_and(|e| camcraft_app::model::is_tool(&state.world, &e))
}

/// The component list or the convert preview: the pages of the tools that
/// are no list page of the scaffold.
fn tools_page(ui: &mut Ui, state: &mut State) {
    if state.tool_library.as_ref().is_some_and(|v| v.convert.is_some()) {
        convert::draw(ui, state);
    } else {
        components::draw(ui, state);
    }
}
