//! #3892 (U1 of #3663): the tool library window. It replaces the old
//! "Tool library" dock tab: a non-modal in-app `egui::Window` that can stay
//! open beside the viewport while Properties shows its own subject. Each
//! door (the ribbon's Tools cell, the View menu, the gate route) opens it
//! through `actions::target` with the empty tool name.
//! #3893 (U2): a tool opens in the window's editor. The list folds into a
//! rail on the left; the editor has a Tool tab and a Details tab, and one
//! Apply lands the draft through `ChangeTool` (and the tool number through
//! `SetToolNumber`, as in Properties). The window's draft is its own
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
//! read-only holder view (`holders`, `holder_view`). The editor stands as
//! in the #3663 mock-up: the tabs and their rows on the left, the preview
//! on the right. The window opens wide enough for the Recipes table and
//! the preview side by side, as far as the screen permits ([`width`]).
//! On a narrow window the rail folds and the preview keeps a least width
//! ([`rail_w`], [`columns`]), so the side drawing always has room.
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
pub(crate) mod holder_view;
pub(crate) mod help;
pub(crate) mod holders;
pub(crate) mod indexable_mill;
pub(crate) mod list;
pub(crate) mod list_header;
mod list_rows;
pub(crate) mod model;
pub(crate) mod preview;
pub(crate) mod rail;
pub(crate) mod recipes_actions;
pub(crate) mod recipes_derived;
pub(crate) mod recipes_fill;
pub(crate) mod recipes_held;
pub(crate) mod recipes_speeds;
pub(crate) mod recipes_tab;
pub(crate) mod search;
pub(crate) mod side_view;
pub(crate) mod stack;
/// #4451: display only - in `crates/ui`, so no law can read it. #4452:
/// the Properties side preview (`tool_preview`) draws the teeth too.
pub(crate) mod thread_form;
pub(crate) mod thumbs;
pub(crate) mod tool_tab;
/// #5958: the frame on the kit `Window`.
mod window;
pub(crate) use window::tool_library_window;
#[cfg(test)]
pub(crate) use window::page_height;

use egui::Ui;

use crate::actions;
use crate::state::{LibraryPage, State, ToolEditorTab, UiTarget};

/// The window's title, and its AccessKit name.
pub(crate) const TITLE: &str = "Tool library";
/// #3897: the labels of the page switch at the head of the window.
pub(crate) const TOOLS_PAGE: &str = "Cutting tools";
pub(crate) const HOLDERS_PAGE: &str = "Holders";

/// The rail's width when a tool is open.
const RAIL_W: f32 = 170.0;
/// #3897: the editor's two columns - the tabs' rows (wide enough for the
/// Recipes table without a horizontal scroll bar) and the preview.
pub(crate) const PARAMS_W: f32 = 780.0;
pub(crate) const PREVIEW_W: f32 = 320.0;
/// The window's width that shows the rail, the rows and the preview side
/// by side (with the separators and the window's margins).
pub(crate) const WIDE_W: f32 = RAIL_W + PARAMS_W + PREVIEW_W + 60.0;
/// #3943 review: on a narrow window the rail folds to this width, and the
/// preview keeps [`PREVIEW_MIN`] while the rows keep [`ROWS_MIN`], so the
/// side drawing always has room (`side_view::MIN_DRAW`).
const RAIL_NARROW: f32 = 120.0;
pub(crate) const PREVIEW_MIN: f32 = 250.0;
const ROWS_MIN: f32 = 280.0;
/// The gap between the rows and the preview (the separator and spacing).
const COL_GAP: f32 = 24.0;

/// The rail's width on a tools page `avail` wide.
#[must_use]
pub(crate) fn rail_w(avail: f32) -> f32 {
    if avail < RAIL_W + ROWS_MIN + PREVIEW_MIN + COL_GAP + 16.0 { RAIL_NARROW } else { RAIL_W }
}

/// The rows' and the preview's widths in an editor `avail` wide: the
/// preview takes 40 % up to [`PREVIEW_W`], and never less than
/// [`PREVIEW_MIN`] while the rows keep [`ROWS_MIN`].
#[must_use]
pub(crate) fn columns(avail: f32) -> (f32, f32) {
    let floor = PREVIEW_MIN.min(avail - ROWS_MIN - COL_GAP).max(160.0);
    let preview = PREVIEW_W.min(avail * 0.4).max(floor);
    ((avail - preview - COL_GAP).max(200.0), preview)
}
/// The gap between the window and the screen's edge.
const MARGIN: f32 = 8.0;

/// #3897: the window's width and left edge on a `screen`: [`WIDE_W`] when
/// it fits left of the Properties pane, else as wide as that space
/// permits. The window then covers the browser, never Properties.
#[must_use]
pub(crate) fn width(screen: egui::Rect) -> (f32, f32) {
    // #5229: the default Properties card has a width in points, at the
    // right edge of the window.
    let right = screen.right() - super::workspace::PROPERTIES_ROOM - MARGIN;
    let room = (right - screen.left() - MARGIN).max(320.0);
    let w = WIDE_W.min(room);
    (w, (right - w).max(screen.left() + MARGIN))
}

/// The page the window shows: the component editor stands in for the
/// page while it is open (#3898).
fn page(ui: &mut Ui, state: &mut State) {
    let Some(page) = state.tool_library.as_ref().map(|v| v.page) else {
        return;
    };
    if let Some(d) = state.tool_library.as_ref().and_then(|v| v.component_edit.as_ref()) {
        if d.shape.is_some() {
            holder_form::draw(ui, state);
        } else {
            component_edit::draw(ui, state);
        }
        return;
    }
    match page {
        LibraryPage::Tools => tools_page(ui, state),
        LibraryPage::Holders => {
            if state.tool_library.as_ref().is_some_and(|v| v.holders.open.is_some()) {
                holder_view::draw(ui, state);
            } else {
                holders::draw(ui, state);
            }
        }
    }
}

/// Do what the frame was asked. Back and Cancel drop an unapplied draft,
/// as the old way back did; Apply queues the same commands as before.
fn act(state: &mut State, face: &frame::Face, ask: frame::Ask) {
    use frame::{Ask, Face};
    match (ask, face) {
        (Ask::Page(p), _) => {
            state.show_library_page(p);
            if let Some(v) = state.tool_library.as_mut() {
                v.component_edit = None;
            }
        }
        (Ask::Close, _) => state.close_tool_library(),
        (Ask::Back | Ask::Cancel, Face::Component(_) | Face::UserHolder { .. }) => component_edit::close(state),
        (Ask::Back | Ask::Cancel, Face::Tool { .. }) => state.close_tool_in_library(),
        (Ask::Back | Ask::Cancel, Face::Holder(_)) => state.open_holder_in_library(None),
        (Ask::Back | Ask::Cancel, Face::List(..)) => {}
        (Ask::Apply, Face::Component(_)) => component_edit::apply(state),
        (Ask::Apply, Face::UserHolder { .. }) => holder_form::apply(state),
        (Ask::Duplicate, Face::UserHolder { .. }) => holder_form::duplicate(state),
        (Ask::Duplicate, Face::Tool { name, .. }) => state.pending.push_back(crate::state::CommandKind::DuplicateTool(name.clone())),
        (Ask::Duplicate, _) => {}
        (Ask::Apply, Face::Tool { .. }) => apply_tool(state),
        (Ask::Apply, _) => {}
    }
}

/// One Apply queues the draft (`ChangeTool`, or `ReshapeTool` when a drawn
/// cutter rides it) and, when the number changed, `SetToolNumber` - the
/// same commands as Properties' Apply. A typed name lands last, and only
/// if all earlier steps succeed.
fn apply_tool(state: &mut State) {
    let rename = state.library_rename();
    let apply_fields = rename.is_none() || state.library_fields_changed();
    let apply = state.with_library_draft(|state, _| {
        use crate::state::CommandKind;

        let name = state.tool_ui.name.clone();
        let mut steps = Vec::new();
        if apply_fields {
            steps.push(state.apply_tool_numbers(&name));
            steps.extend(super::tool_settings::number_if_changed(state, &name));
        }
        if let Some((from, to)) = rename {
            steps.push(CommandKind::RenameTool { from, to });
        }
        CommandKind::ApplyLibraryTool { name, steps }
    });
    state.pending.extend(apply);
}

/// The full list, or the rail beside the editor when a tool is open.
fn tools_page(ui: &mut Ui, state: &mut State) {
    if state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none() {
        if state.tool_library.as_ref().is_some_and(|v| v.convert.is_some()) {
            convert::draw(ui, state);
        } else {
            list::draw(ui, state);
        }
        return;
    }
    let rail = rail_w(ui.available_width());
    let pick = ui
        .horizontal_top(|ui| {
            let pick = ui
                .vertical(|ui| {
                    ui.set_width(rail);
                    rail::draw(ui, state)
                })
                .inner;
            ui.separator();
            ui.vertical(|ui| editor(ui, state));
            pick
        })
        .inner;
    rail::apply(state, pick);
}

/// What the editor asks for after its draft is put back.
enum After {
    None,
    /// The open tool left the document (deleted or renamed).
    Gone,
    /// "Edit tool shape" on this tool.
    Shape(String),
}

/// (#3897) Two columns: the Tool, Recipes and Details tabs with their rows
/// on the left, the preview on the right. The draft is swapped into
/// `tool_ui` only while it is drawn (`with_library_draft`).
fn editor(ui: &mut Ui, state: &mut State) {
    let changed = state.library_draft_changed();
    let after = state
        .with_library_draft(|state, face| {
            if !state.tool_ui.exists {
                return After::Gone;
            }
            let name = state.tool_ui.name.clone();
            // #3895: the holder draft follows the tool before the preview
            // draws it (a turning tool has none).
            if crate::state::is_spun_kind(state.tool_ui.tool_kind()) {
                state.sync_tool_profile_ui();
            }
            // #4334: the name heads the window (the frame's header), and
            // Apply stands in the shared footer, under this panel.
            let footer_h = 8.0;
            // Bounded by the screen, not only by the room left: a column
            // as tall as the room would let the window grow each frame.
            let screen_h = ui.ctx().viewport_rect().height();
            let col_h = (ui.available_height() - footer_h).min(screen_h * 0.7 - 150.0).max(160.0);
            let (rows_w, preview_w) = columns(ui.available_width());
            let mut shape = false;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(rows_w);
                    ui.set_max_height(col_h);
                    shape = tabs(ui, state, &mut face.tab, col_h, &help::regeneration_note(state, &name, changed));
                });
                // A plain separator would take the whole height left in
                // the window and push Apply out of it: this one is col_h.
                ui.add_sized([8.0, col_h], egui::Separator::default().vertical());
                ui.vertical(|ui| {
                    ui.set_width(preview_w);
                    preview::draw(ui, state, face, egui::Vec2::new(preview_w, col_h));
                });
            });
            if shape { After::Shape(name) } else { After::None }
        })
        .unwrap_or(After::None);
    match after {
        After::None => {}
        After::Gone => state.close_tool_in_library(),
        After::Shape(name) => open_shape(state, &name),
    }
}

/// The tab row and the chosen tab's rows in a scroll area of `col_h`.
/// Gives whether "Edit tool shape" was clicked.
fn tabs(ui: &mut Ui, state: &mut State, tab: &mut ToolEditorTab, col_h: f32, note: &str) -> bool {
    let mut shape = false;
    ui.horizontal(|ui| {
        ui.selectable_value(tab, ToolEditorTab::Tool, "Tool").on_hover_text("type, geometry and the rows the tool's kind reads");
        ui.selectable_value(tab, ToolEditorTab::Recipes, recipes_tab::TAB)
            .on_hover_text("speeds and feeds for each workpiece material");
        ui.selectable_value(tab, ToolEditorTab::Details, "Details")
            .on_hover_text("material group, catalog facts and the tool number");
    });
    ui.separator();
    help::show(ui, note);
    // Each tab keeps its own scroll offset: the taller Recipes rows (#6137)
    // do not inherit the Tool tab's offset, and a tab shows where it was left.
    let salt = match *tab {
        ToolEditorTab::Tool => 0_u8,
        ToolEditorTab::Recipes => 1,
        ToolEditorTab::Details => 2,
    };
    egui::ScrollArea::vertical()
        .id_salt(("tool_library_editor", salt))
        .auto_shrink([false, false])
        .max_height((col_h - 44.0).max(80.0))
        .show(ui, |ui| {
            // egui 0.37's scroll bar takes clicks over the right edge of the
            // content: keep the flush-right check boxes clear of it (#3384).
            crate::egui_app::layout::keep_scroll_gutter(ui, 120.0);
            match *tab {
                ToolEditorTab::Tool => shape = tool_tab::draw(ui, state),
                ToolEditorTab::Recipes => recipes_tab::draw(ui, state),
                ToolEditorTab::Details => details_tab::draw(ui, state),
            }
        });
    shape
}

/// "Edit tool shape": the shape window edits through Properties' draft
/// (`tool_ui`), so when Properties shows another tool, it follows this one
/// first. Otherwise the two windows would show two tools in one draft.
fn open_shape(state: &mut State, name: &str) {
    if matches!(&state.ui_target, UiTarget::Tool(n) if !n.is_empty() && n != name) {
        actions::target(state, UiTarget::Tool(name.to_owned()));
    }
    actions::open_tool_shape_editor(state, name);
}
