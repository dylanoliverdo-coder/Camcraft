//! The Setup home (flow slice 7): one Properties page for a setup, with five
//! fold groups in the order of the work - Machine, Stock, Work zero, Tools,
//! Workholding. It is the page of the setup row and the page for no
//! selection. A group hosts the body of the page that it replaces, so each
//! control queues the same undoable command as before; the page itself has no
//! command, only its open groups (`setup_groups`, view state).
//!
//! The headers are the checklist of the setup (flow slice 8): a tick, a ring for
//! what is not set yet, "!" where an Issues row points, a dash for an optional
//! group that is empty, and one line of facts while the group is folded.
//!
//! What a group holds comes from a table by machine kind (`groups_for`), so
//! turning, wire EDM and sheet work can put their own bodies in the same five
//! places later (flow v2, 3.3).
//!
//! The page edits the setup that is mounted, as each setup page did: for a
//! setup that is not the active one it offers to activate it and draws no
//! editor.
//!
//! Provenance: our own page design; no vendor material.

use egui::{ScrollArea, Ui};

use camcraft_app::machine::Kind;
use camcraft_app::{part_in_spindle, setup};

use crate::setup_groups::{HomeGroup, SetupGroups};
use crate::state::{State, UiTarget};

use super::layout;
use super::op_page::groups::{self, Check, Marks};
use super::theme::Tokens;

mod bodies;
pub(super) mod part_turn;
pub(super) mod checklist;
pub(super) mod menu;
pub(super) mod says;
use says::Place;
#[cfg(test)]
pub(super) use menu::MENU_NAME;

/// The body of a group for the setup `ctx` (`None`: the unnamed one).
type Body = fn(&mut Ui, &mut State, Option<&str>);

/// The mark and the summary of a group.
type Fact = fn(&State, Option<&str>) -> (Check, String);

/// All that the page says about a group (`says`).
type Says = fn(&Ui, &mut State, Option<&str>) -> Vec<says::Line>;

/// One group: its place, its title, its line of the checklist, what a daily job needs, and what a job
/// needs now and then, behind "Advanced".
pub(super) struct Group {
    pub id: HomeGroup,
    pub title: &'static str,
    pub fact: Fact,
    says: Says,
    body: Body,
    more: Option<Body>,
}

/// The groups of a machine that cuts chips. The other kinds use them until
/// they have their own (flow v2, 3.3).
static CUTTING: [Group; 5] = [
    Group { id: HomeGroup::Machine, title: "Machine", fact: checklist::machine, says: says::machine, body: bodies::machine, more: Some(bodies::machine_more) },
    Group { id: HomeGroup::Stock, title: "Stock", fact: checklist::stock, says: says::stock, body: bodies::stock, more: Some(bodies::stock_more) },
    Group { id: HomeGroup::WorkZero, title: "Work zero", fact: checklist::work_zero, says: says::work_zero, body: bodies::work_zero, more: Some(bodies::work_zero_more) },
    Group { id: HomeGroup::Tools, title: "Tools", fact: checklist::tools, says: says::tools, body: bodies::tools, more: Some(bodies::tools_more) },
    Group { id: HomeGroup::Workholding, title: "Workholding", fact: checklist::workholding, says: says::workholding, body: bodies::workholding, more: None },
];

/// The five groups for a machine kind. A match without a rest arm: a new kind
/// says which groups it has.
pub(super) fn groups_for(kind: Kind) -> &'static [Group; 5] {
    match kind {
        Kind::Mill | Kind::Lathe | Kind::MillTurn | Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::WireEdm | Kind::SinkerEdm => &CUTTING,
    }
}

/// The words of the fold in a group for what a job needs now and then.
pub(super) const ADVANCED: &str = "Advanced";

/// The accessible name of a group's header.
pub(super) fn group_name(title: &str) -> String {
    format!("{title} group")
}

/// The setup that a target is about: its own, else the active one. `None`: the
/// one setup of a document that names none.
fn setup_of(state: &State, target: &UiTarget) -> Option<String> {
    match target {
        UiTarget::SetupNode(name, _) => Some(name.clone()).filter(|n| !n.is_empty()),
        _ => setup::active(&state.world),
    }
}

/// Open the group of the first question that the setup leaves open, unless the
/// user came for one group.
fn ask(state: &mut State, target: &UiTarget, ctx: Option<&str>) {
    let name = ctx.unwrap_or_default();
    let names = setup::names(&state.world);
    state.setup_groups.retain_setups(|n| n.is_empty() || names.iter().any(|s| s == n));
    let holds = camcraft_app::fixture::tagged(&state.world, ctx).len();
    state.setup_groups.saw_holding(name, holds);
    if !SetupGroups::is_whole(target) {
        return;
    }
    if checklist::machine(state, ctx).0 == Check::Open {
        state.setup_groups.ask(name, HomeGroup::Machine);
    } else if camcraft_app::stock_proposal::of_setup(&state.world, ctx) {
        // Then the stock that waits for its yes.
        state.setup_groups.ask(name, HomeGroup::Stock);
    } else if holds == 0 {
        // With the machine chosen, holding the part is the next step.
        state.setup_groups.ask(name, HomeGroup::Workholding);
    }
}

/// Draw the page for `target`: the setup, or the group that the target names.
pub(super) fn page(ui: &mut Ui, state: &mut State, target: &UiTarget, pal: &Tokens) {
    let pane = ui.available_rect_before_wrap();
    state.sync_setup_ui();
    let name = setup_of(state, target);
    let ctx = name.as_deref();
    state.setup_groups.armed = crate::pick_collectors::current(state).and_then(crate::pick_collectors::Collector::group);
    let to = state.setup_groups.follow(target, ctx.unwrap_or_default());
    ask(state, target, ctx);
    menu::header(ui, state, ctx, pal);
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        // #3390: keep the gap that the scroll bar needs on the right.
        layout::keep_scroll_gutter(ui, 120.0);
        if !super::setup_pages::editable(ui, state, ctx) {
            return;
        }
        if let Some(msg) = state.error_for(crate::state::ErrorScope::Setup).map(str::to_owned) {
            super::error_text::error_text(ui, super::colorvision::text_inks(ui, &state.session_prefs).error, &msg);
        }
        let warn = super::colorvision::text_inks(ui, &state.session_prefs).warn;
        // Where each open group stands this frame (the fold rule below).
        let mut spans: Vec<(crate::setup_groups::HomeGroup, std::ops::Range<f32>)> = Vec::new();
        for group in groups_for(part_in_spindle::work_kind(&state.world, ctx)) {
            let top = ui.cursor().top();
            let open = state.setup_groups.is_open(group.id);
            let (check, summary) = (group.fact)(state, ctx);
            let lines = (group.says)(ui, state, ctx);
            let check = if lines.is_empty() || check == Check::Issue { check } else { Check::Look };
            let r = groups::header(ui, pal, warn, group.title, &summary, &Marks { warn: None, field: false, check: Some(check) }, open);
            // The ribbon and the Browser have a "Stock" and a "Tools" too.
            let name = group_name(group.title);
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(name));
            if to == Some(group.id) {
                r.scroll_to_me(None);
            } else if state.setup_groups.reveal == Some(group.id) {
                state.setup_groups.reveal = None;
                r.scroll_to_me(Some(egui::Align::Min));
            }
            if r.clicked() {
                state.setup_groups.set_open(group.id, !open);
            }
            let open = state.setup_groups.is_open(group.id);
            if open {
                ui.push_id(group.title, |ui| body(ui, state, ctx, group, lines));
                ui.add_space(6.0);
                spans.push((group.id, top..ui.cursor().top()));
            }
        }
        super::setup_home_fit::fold_to_fit(ui, state, &spans);
    });
    // A number in a window over the page is the window's: it ends it itself.
    let typing = super::op_page::keys::typing(ui, pane);
    state.op_page.typing = super::op_page::keys::register(ui, state, pane, typing);
}

/// Tests that draw the body of one group: its lines, as the page has them.
#[cfg(test)]
pub(super) fn said(ui: &mut Ui, state: &mut State, id: HomeGroup) {
    let ctx = setup::active(&state.world);
    for group in CUTTING.iter().filter(|g| g.id == id) {
        let lines = (group.says)(ui, state, ctx.as_deref());
        says::draw(ui, state, &lines, |place| place == Place::Header);
        state.setup_groups.inner = inner(lines);
    }
}

fn inner(lines: Vec<says::Line>) -> Vec<(&'static str, String)> {
    lines.into_iter().filter_map(|l| if let Place::Inner(fold) = l.place { Some((fold, l.text)) } else { None }).collect()
}

fn body(ui: &mut Ui, state: &mut State, ctx: Option<&str>, group: &Group, lines: Vec<says::Line>) {
    let _span = crate::frame_cost::span("ui/properties.setup.group");
    layout::card(ui, |ui| rows(ui, state, ctx, group, lines));
}

fn rows(ui: &mut Ui, state: &mut State, ctx: Option<&str>, group: &Group, lines: Vec<says::Line>) {
    // The reason of the mark stays in the group; under a closed header the mark and the
    // row in Issues say it.
    says::draw(ui, state, &lines, |place| place == Place::Header);
    (group.body)(ui, state, ctx);
    let Some(more) = group.more else { return };
    let open = state.setup_groups.more_open(group.id);
    let r = super::op_page::advanced::header(ui, open);
    let name = format!("{ADVANCED}: {}", group.title);
    r.ctx.accesskit_node_builder(r.id, |b| {
        b.set_label(name);
        b.set_expanded(open);
    });
    if r.on_hover_text(if open { "Fold what a job needs now and then" } else { "Open what a job needs now and then" }).clicked() {
        state.setup_groups.toggle_more(group.id);
    }
    if open {
        state.setup_groups.inner = inner(lines);
        more(ui, state, ctx);
    } else {
        says::draw(ui, state, &lines, |place| matches!(place, Place::Inner(_)));
    }
}
