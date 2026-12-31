//! #5958 (part 3), flow v2 slice 34a: the tool library window on the shared
//! library frame (`library_view::frame`), with three pages: "This document",
//! "Library" and "Holders". A list page has its item actions and Close in
//! the footer, and the Library page the primary "Add to document". While an
//! editor or a shipped item is open (a tool, a holder, a component) it takes
//! the whole window: the page switch and the list come back with "‹ List"
//! (`whole`, `frame`).
//! An editor keeps CamCraft's style: it is a dense form with columns and
//! scroll areas of a fixed height, made for that row height.
//! Provenance: our own window over the shared library frame (flow v2 design
//! 2.1); no HSMWorks material involved.

use egui::{Align, Id, Layout, Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::{HOLDERS_PAGE, TITLE, act, frame, holder_shelf, item_actions, list, page};
use crate::egui_app::library_view::frame::{self as library_frame, Frame};
use crate::egui_app::library_view::{item_menu, place};
use crate::state::{LibraryPage, State, ToolSource};

/// The pages' names. The first two are the tools, by source.
pub(crate) const PAGES: [&str; 3] = ["This document", "Library", HOLDERS_PAGE];
const ADD_HOVER: &str = "Put this tool into the document (one undo step)";
const APPLY_HOVER: &str = "Write the draft to the tool; the editor stays open";
const APPLY_HOLDER: &str = "Write the draft to the holder and derive each tool that uses it again (one undo step)";
const DOCUMENT: usize = 0;
const LIBRARY: usize = 1;
const HOLDERS: usize = 2;

/// Whether `face` is a list page on the shared scaffold.
fn on_shelf(face: &frame::Face, state: &State) -> bool {
    let plain = state.tool_library.as_ref().is_some_and(|v| v.convert.is_none());
    match face {
        frame::Face::List(LibraryPage::Holders, _) => true,
        frame::Face::Tool { .. } | frame::Face::Whole(_) | frame::Face::UserHolder => true,
        frame::Face::List(LibraryPage::Tools, source) => plain && *source != ToolSource::Library,
        _ => false,
    }
}

/// Draw the window when it is open (`state.tool_library` is `Some`). Escape
/// and Close end a list page. An open item goes back to its list with "‹ List",
/// and with Escape while it holds no draft: leaving the tool editor applies the
/// draft (`leave`), and a press of Escape must not write. Closing is view state,
/// nothing is queued.
pub(crate) fn tool_library_window(ctx: &egui::Context, state: &mut State) {
    crate::egui_app::layout::shelf_popup::sync(ctx, state);
    if state.tool_library.is_none() {
        state.tool_list.typing = false;
        return;
    }
    // A command or a call that waits for a field ends the field: it gives its number to
    // the draft as this frame draws, and the command runs after that.
    let field = ctx.memory(|m| m.focused()).filter(|f| egui::TextEdit::load_state(ctx, *f).is_some());
    let waiting = std::mem::take(&mut state.tool_list.waiting);
    let waits = !waiting.is_empty() || !state.op_page.held_calls.is_empty();
    state.tool_list.typing = field.is_some() && !waits;
    if let Some(field) = field.filter(|_| waits) {
        ctx.memory_mut(|m| m.surrender_focus(field));
        ctx.request_repaint();
    }
    // The tool editor's draft follows the document before the header and
    // the footer read it (a cheap swap; the rows read it again later).
    let gone = !state.library_draft_is_new() && state.with_library_draft(|state, _| !state.tool_ui.exists).unwrap_or(false);
    if gone {
        state.close_tool_in_library();
    }
    super::leave::settle(state);
    if let Some(face) = frame::face(state) {
        show(ctx, state, &face);
    }
    super::delete_prompt::show(ctx, state);
    super::delete_prompt::show_tool(ctx, state);
    super::my_tools::confirms(ctx, state);
    super::remove_unused::confirms(ctx, state);
    super::pick::confirm(ctx, state);
    super::indexable_mill::window(ctx, state);
    state.pending.extend(waiting);
}

/// The window around the page `face`; then what was asked.
fn show(ctx: &egui::Context, state: &mut State, face: &frame::Face) {
    let shelf = on_shelf(face, state);
    let editing = matches!(face, frame::Face::Tool { .. });
    let form = matches!(face, frame::Face::UserHolder);
    let whole = if let frame::Face::Whole(page) = face { Some(*page) } else { None };
    let ends = !face.has_back() || whole.is_some();
    let holders = matches!(face, frame::Face::List(LibraryPage::Holders, _) | frame::Face::Whole(LibraryPage::Holders));
    let source = state.tool_library.as_ref().map(|v| v.source).unwrap_or_default();
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let leaves = face.has_back() && clean(state, face) && !typed(ctx);
    let fresh = editing && state.library_draft_is_new();
    let (primary, why) = if fresh {
        (frame::ADD_TOOL.to_owned(), super::leave::new_refusal(state))
    } else if form {
        (frame::APPLY.to_owned(), super::holder_form::gate(state))
    } else if editing {
        (frame::APPLY.to_owned(), super::leave::tool_refusal(state))
    } else if shelf && !holders && (source == ToolSource::Catalog || state.tool_use().is_some()) { list::gate(state) } else { (String::new(), None) };
    // The window names the operation that it was opened for; its accessible
    // name stays the title row's words.
    let title = state.tool_use().map_or_else(|| TITLE.to_owned(), |(_, words)| format!("{TITLE} - {words}"));
    let window = Frame {
        id: super::super::panes::library_menu::window_id(super::super::panes::library_menu::Library::Tools),
        icon: "settings",
        title: &title,
        primary: &primary,
        ready: why.is_none(),
        close: if fresh { frame::CANCEL } else if editing || form { "" } else if ends { "Close" } else { "" },
        large: true,
    };
    let (mut head, mut foot, mut revert) = (None, None, false);
    let (closed, action) = library_frame::window(
        ctx,
        &window,
        state,
        |ui, s, height| head = body(ui, s, height),
        |ui, s| {
            // Revert first, from the right: the line of the draft beside it
            // is cut in a narrow window, never the button.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if form || (editing && !fresh) {
                    revert = crate::egui_app::layout::button(ui, frame::REVERT).on_hover_text("Drop the draft; the page stays").clicked();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if let Some(page) = whole {
                        super::whole::actions(ui, s, page);
                        if !primary.is_empty() {
                            item_menu::reason(ui, why.as_deref());
                        }
                    } else if form {
                        crate::egui_app::kit_window::primary_hint(ui, || why.clone().unwrap_or_else(|| APPLY_HOLDER.to_owned()));
                        super::holder_form::actions(ui, s);
                    } else if holders {
                        holder_shelf::item_actions(ui, s);
                    } else if shelf {
                        if !primary.is_empty() {
                            crate::egui_app::kit_window::primary_hint(ui, || why.clone().unwrap_or_else(|| if editing && !fresh { APPLY_HOVER } else { ADD_HOVER }.to_owned()));
                        }
                        item_actions::draw(ui, s, source, editing);
                        item_menu::reason(ui, why.as_deref());
                    } else if let Some((face, draft)) = footer_face(s) {
                        host_style(ui);
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        foot = frame::footer(ui, &face, &draft);
                    }
                });
            });
        },
    );
    let ask = match action {
        _ if closed => Some(frame::Ask::Close),
        Action::Cancel if escape && face.has_back() => leaves.then_some(frame::Ask::Back),
        Action::Cancel if editing => Some(frame::Ask::Cancel),
        Action::Cancel if ends => Some(frame::Ask::Close),
        _ if revert => Some(frame::Ask::Revert),
        Action::Ok if editing || form => Some(frame::Ask::Apply),
        _ => head.or(foot),
    };
    if action == Action::Ok && shelf && !editing && !form {
        list::add(state);
    }
    if let Some(ask) = ask {
        act(state, face, ask);
    }
}

/// Whether leaving `face` loses and writes nothing.
fn clean(state: &mut State, face: &frame::Face) -> bool {
    match face {
        frame::Face::Tool { .. } => !state.library_draft_is_new() && state.unapplied_drafts().is_empty(),
        // `act` keeps a changed form of a holder or a component, and says why.
        _ => true,
    }
}

/// Whether a text field had the keyboard in the last frame: Escape ends the
/// typing first (egui takes the focus away before the frame draws).
fn typed(ctx: &egui::Context) -> bool {
    let id = Id::unique("tool-library-typing");
    let now = ctx.memory(|m| m.focused()).is_some_and(|f| egui::TextEdit::load_state(ctx, f).is_some());
    ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(id), now))
}

/// The kit window draws its body and footer in the kit's control style
/// (28 pt rows). An editor page is a dense form with columns and scroll
/// areas of a fixed height: in the kit's rows it outgrew them, and rows,
/// menus and Apply buttons fell out of their scroll areas, where they take
/// no clicks (the cause of the part 2 failures). So an editor and its footer
/// row keep CamCraft's own style.
pub(super) fn host_style(ui: &mut Ui) {
    ui.set_style(ui.ctx().global_style());
}

/// The face and the draft facts that the footer reads.
fn footer_face(state: &mut State) -> Option<(frame::Face, frame::Draft)> {
    let face = frame::face(state)?;
    Some((face, frame::Draft { changed: super::component_edit::changed(state) }))
}

/// The page switch, then the page, in a block `height` tall. Gives what the
/// switch or the editor's header asks for.
fn body(ui: &mut Ui, state: &mut State, height: f32) -> Option<frame::Ask> {
    // #8935: the number fields belong to the tool or the holder that is open.
    let (id, name) = crate::egui_app::pages::page_id::in_library(state);
    crate::egui_app::fields::owner::owned(ui, &id, &name, |ui| faces(ui, state, height))
}

fn faces(ui: &mut Ui, state: &mut State, height: f32) -> Option<frame::Ask> {
    // A new frame: the pages below post the reasons that they draw (#6300).
    let v = state.tool_library.as_mut()?;
    v.begin_reasons();
    let face = frame::face(state)?;
    if face.has_back() {
        let (room, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
        return place(ui, "tool-library-open", room, |ui| match &face {
            frame::Face::Tool { .. } => super::tool_editor::page(ui, state).then_some(frame::Ask::Back),
            frame::Face::UserHolder => super::holder_form::page(ui, state).then_some(frame::Ask::Back),
            frame::Face::Whole(page) => super::whole::draw(ui, state, *page).then_some(frame::Ask::Back),
            _ => {
                host_style(ui);
                editor(ui, state, &face)
            }
        });
    }
    let v = state.tool_library.as_ref()?;
    let mut at = match (v.page, v.source) {
        (LibraryPage::Holders, _) => HOLDERS,
        (LibraryPage::Tools, ToolSource::Document) => DOCUMENT,
        (LibraryPage::Tools, _) => LIBRARY,
    };
    let (changed, under) = library_frame::pages(ui, ("tool-library-pages", "tool_library_page"), &PAGES, &mut at, height);
    let ask = changed.then_some(match at {
        HOLDERS => frame::Ask::Page(LibraryPage::Holders),
        LIBRARY => frame::Ask::Source(ToolSource::Catalog),
        _ => frame::Ask::Source(ToolSource::Document),
    });
    let below = Rect::from_min_max(pos2(under.left(), under.top() + Tokens::get().space_12), under.max);
    if on_shelf(&face, state) {
        let holders = matches!(face, frame::Face::List(LibraryPage::Holders, _));
        place(ui, "tool-library-list", below, |ui| if holders { holder_shelf::draw(ui, state) } else { list::draw(ui, state) });
        return ask;
    }
    let head = place(ui, "tool-library-editor", below, |ui| {
        host_style(ui);
        editor(ui, state, &face)
    });
    ask.or(head)
}

/// An editor's header row, then its page. Gives the header's ask.
fn editor(ui: &mut Ui, state: &mut State, face: &frame::Face) -> Option<frame::Ask> {
    let size = ui.available_size();
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.set_min_size(size);
        let band = egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 4));
        // The convert preview has a heading and a way back of its own.
        let plain = !face.has_back() && state.tool_library.as_ref().is_some_and(|v| v.convert.is_some());
        let head = (!plain).then(|| egui::Panel::top("tool_library_head").frame(band).show(ui, |ui| frame::header(ui, face)).inner).flatten();
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, 6))).show(ui, |ui| page(ui, state));
        head
    })
    .inner
}
