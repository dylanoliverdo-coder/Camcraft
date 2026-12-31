//! #6570: the Machines window. Machine selection and setup are not a tab
//! of Properties: a non-modal in-app window on the SolidCraft kit's `Window`
//! with two pages. "This setup" holds the machine of one setup (the own /
//! document choice, the library pick, the overview, Load / Edit / Clear, the
//! rotary and trunnion sections); "Library" holds the machine catalogue
//! (`library`). Every change is the command that the Properties page queued
//! before; the window itself is view state, never saved, never undoable.
//! The Browser's Machine node, the Library menu, the Issues card and
//! the gate route open it through `actions::target` / `open_machines_window`.
//! Flow v2 slice 31: the frame, the grouped list and the detail card are the
//! shared library scaffold (`library_view`).
//! Provenance: our own window over the kit `Window` glue (`kit_window`) and
//! the kit's `PageSwitch`;
//! no HSMWorks material involved.

use egui::{Id, Rect, ScrollArea, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::library_view::frame::{self, Frame};
use super::library_view::place;
use crate::state::{SetupPage, State, UiTarget};

pub(super) mod actions;
pub(super) mod detail;
pub(crate) mod library;
pub(super) mod marks;
pub(super) mod rows;
mod rows_filter;

/// The window's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The machine of the window's setup.
    #[default]
    Setup,
    /// The machine catalogue.
    Library,
}

/// The pages' names, in the order of [`Page`].
pub(crate) const PAGES: [&str; 2] = ["This setup", "Library"];

/// The window's title.
pub(crate) const TITLE: &str = "Machines";
/// What the window's ids are salted with.
const HOST: &str = "machines-window";
/// The width of the "This setup" column: kit rows have a label column, and
/// wider than this a value runs far from its label, and at 1280 px it would reach the Properties leaf.
pub(crate) const SETUP_W: f32 = 600.0;

impl State {
    /// Open the Machines window for setup `name` (`""` - the implicit
    /// context) on its "This setup" page. A second call retargets the open
    /// window and keeps its page.
    pub(crate) fn open_machines_window(&mut self, name: &str) {
        if self.machines_pane.window.is_none() {
            self.machines_pane.page = Page::Setup;
        }
        self.machines_pane.window = Some(name.to_owned());
    }

    /// The door of `actions::target`: a setup's Machine node opens the window
    /// for that setup (and nothing else changes). `false` for each other target.
    pub(crate) fn machine_node_opens_window(&mut self, t: &UiTarget) -> bool {
        let UiTarget::SetupNode(name, SetupPage::Machine) = t else { return false };
        self.open_machines_window(name);
        true
    }
}

/// The window's card on a screen of `size`: its outer rect (the shared
/// library frame's). The Post process window has the same one.
pub(crate) use super::library_view::frame::card;

fn window_id() -> Id {
    super::panes::library_menu::window_id(super::panes::library_menu::Library::Machines)
}

/// Draw the window when it is open. The title row's close, the footer's
/// Close, or Escape while it is the top window, closes it; nothing is queued
/// then. The footer's primary action and its file actions belong to the
/// Library page.
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(setup) = state.machines_pane.window.clone() else { return };
    let title = if setup.is_empty() { TITLE.to_owned() } else { format!("{TITLE} - {setup}") };
    let on_library = state.machines_pane.page == Page::Library;
    let gate = if on_library { library::gate(state) } else { Default::default() };
    let frame = Frame { id: window_id(), icon: "settings", title: &title, primary: &gate.label, ready: gate.ready(), close: "Close", large: false };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, body_h| body(ui, s, &setup, body_h),
        |ui, s| {
            if on_library {
                super::kit_window::primary_hint(ui, || gate.hint());
                actions::file_actions(ui, s, HOST);
            }
        },
    );
    if closed || action == Action::Cancel {
        state.machines_pane.window = None;
    } else if action == Action::Ok && on_library {
        library::assign(state);
    }
}

/// The page switch, then the page, in a block `height` tall.
fn body(ui: &mut Ui, state: &mut State, setup: &str, height: f32) {
    let t = Tokens::get();
    let mut page = state.machines_pane.page as usize;
    let (changed, under) = frame::pages(ui, ("machines-pages", "machines_page"), &PAGES, &mut page, height);
    if changed {
        state.machines_pane.page = if page == 0 { Page::Setup } else { Page::Library };
        if page != 0 {
            library::show(state);
        }
    }
    let page = state.machines_pane.page;
    // The setup's long form takes the smaller gap: its last row then fits at 768 px.
    let gap = if page == Page::Library { t.space_12 } else { t.space_4 };
    let below = Rect::from_min_max(pos2(under.left(), under.top() + gap), under.max);
    match page {
        Page::Library => place(ui, "machines-library", below, |ui| library::page(ui, state, HOST, 0.0)),
        Page::Setup => {
            let half = (SETUP_W / 2.0).min(below.width() / 2.0);
            let column = Rect::from_x_y_ranges(below.center().x - half..=below.center().x + half, below.y_range());
            place(ui, "machines-setup", column, |ui| {
                super::kit_window::wrap_text(ui);
                ScrollArea::vertical().id_salt("machines_window_setup").auto_shrink([false, false]).show(ui, |ui| {
                    solidcraft_ui_kit::scope(ui, |ui| super::setup_pages::machine_body(ui, state, (!setup.is_empty()).then_some(setup)));
                });
            });
        }
    }
}
