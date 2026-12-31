//! The plan-B operation page (#5502, the Contour pilot): one scrolling
//! column between a fixed top and a fixed bottom. Fixed top: the header
//! row with the more-menu, the status band (one state word, one sub line)
//! and the notes that never fold. Scroll: the band's detail list, then the
//! fold groups of the kind (`table`) in program order, each with a one-line summary while
//! folded. Fixed bottom: Close, Apply, Generate. Folding is view state; no
//! command rides it. Every edit still rides `state.pending` and the
//! command methods.
//!
//! Provenance: our own code; no HSMWorks material involved.

use egui::{Label, RichText, ScrollArea, Sense, Ui};

use camcraft_app::model;
use camcraft_app::schema::Operation;

use crate::operation_state::{OperationState, Word};
use crate::operations::unresolved_note;
use crate::start_exit_pick::{self, StartExitAct, act_id, armed_id};
use crate::state::State;

use super::super::colorvision::text_inks;
use super::super::layout::{banner_details, banner_key, list_row};
use super::super::op_tabs::{SEC_GEO, SEC_HEIGHTS, has_section};
use super::super::theme::Tokens;
use super::actions::actions;
use super::table::{self, GroupId, Rows};
use super::{BAND, BAR_RESERVE, band, groups, menu, needs_review_banner, status_text};

/// The text in the band's place when the operation is gone.
pub(crate) const GONE: &str = "The operation is gone";

/// Draw the plan-B page of operation `target`.
pub(super) fn page(ui: &mut Ui, state: &mut State, target: &str, label: &str, live: Option<&Operation>, live_setup: Option<&str>, pal: &Tokens) {
    super::super::holes_page::says::settle_tap_feeds(state);
    let kind = state.op_ui.params.kind();
    let exists = live.is_some();
    // `op_tab` is "the section revealed last": a new value opens its group.
    let want = if has_section(kind, state.op_tab) { state.op_tab } else { SEC_GEO };
    let scroll_to = state.op_groups.sync_tab(kind, want);

    // A. Header row and the rename editor.
    menu::header(ui, state, target, label, live, pal);
    menu::rename_editor(ui, state, target);

    // B. Status band, only for an operation that exists.
    let key = banner_key(ui, "op_status");
    let entity = model::find_by_name(&state.world, target);
    let os = entity.as_ref().filter(|_| exists).map(|e| OperationState::read(state, e));
    let mut details = Vec::new();
    let mut details_open = false;
    match &os {
        Some(os) => {
            let (_, tone, lines) = status_text(state, target);
            let b = band::band(state, target, os, tone, lines);
            // The sub line's own scroll: at most 40 percent of the page, and
            // never so tall that the scroll minimum and the action band
            // (its measured height) leave the card.
            let avail = ui.available_height();
            // 96: the band's word and Details rows, its margins, and the
            // notes under it.
            let room = avail - super::super::layout::band_reserve(ui, BAND, BAR_RESERVE) - 80.0 - 96.0;
            let cap = room.min(avail * 0.4).max(24.0);
            let (open, see_issues) = crate::frame_cost::time("ui/properties.op.status", || band::draw(ui, state, pal, &b, key, cap));
            details_open = open;
            if see_issues {
                state.issues_view.reveal = Some(target.to_owned());
            }
            details = b.details;
            needs_review_banner(ui, state, target);
        }
        None => {
            ui.label(RichText::new(GONE).color(pal.text_dim));
        }
    }

    // C. Notes that never fold.
    let inks = text_inks(ui, &state.session_prefs);
    let unresolved = crate::frame_cost::time("ui/properties.op.unresolved", || {
        unresolved_note(&state.world, live_setup, Some(&state.op_ui.src()), &state.op_ui.params)
    });
    if let Some(note) = &unresolved {
        let r = ui.add(Label::new(RichText::new(note).color(inks.warn)).wrap().sense(Sense::click()));
        if r.on_hover_text("open Heights").clicked() {
            state.op_groups.set_open(kind, SEC_HEIGHTS, true);
            state.op_tab = SEC_HEIGHTS;
        }
    }
    if !start_exit_pick::pick_tab(&state.op_ui.params).is_some_and(|t| state.op_groups.is_open(kind, t)) {
        start_exit_pick::disarm(state);
    }
    let collecting = start_exit_pick::collecting(state);
    if let Some(role) = state.op_ui.start_exit_pick.filter(|_| collecting) {
        list_row(ui, RichText::new(format!("Picking {} - click on the part or stock in the viewport", role.label())).strong());
    } else {
        // Picking on, or no line: a group with no pick control draws none (#7628).
        super::super::geo_page::pick_mode_line(ui, state);
    }

    // D and E. The scroll: the detail list, then the groups.
    // Let the group scroll shrink as the status and notes wrap, so the
    // measured action bar keeps its space even at the minimum window size.
    let max_h = (ui.available_height() - super::super::layout::band_reserve(ui, BAND, BAR_RESERVE)).max(0.0);
    let out = ScrollArea::vertical().id_salt(("op_page_scroll", target)).max_height(max_h).min_scrolled_height(0.0).auto_shrink([false, false]).show(ui, |ui| {
        super::super::layout::keep_scroll_gutter(ui, 120.0);
        if details_open {
            let focus: Vec<Option<[f64; 3]>> = entity
                .as_ref()
                .and_then(|e| model::with_toolpath(&state.world, e, crate::path_lines::warning_focus))
                .unwrap_or_default();
            let links: Vec<bool> = focus.iter().map(Option::is_some).collect();
            if let Some(p) = banner_details(ui, key, &details, &links).and_then(|i| focus.get(i).copied().flatten()) {
                // View state, like every camera move: no command.
                crate::actions::frame_at(state, p);
            }
        }
        ui.ctx().data_mut(|d| {
            d.insert_temp(armed_id(), state.op_ui.start_exit_pick);
            d.insert_temp(act_id(), None::<StartExitAct>);
        });
        let marked = super::super::layout::field_mark::section(ui.ctx());
        let edited = state.page_edits();
        let mut spans: Vec<(usize, std::ops::Range<f32>)> = Vec::new();
        for group in table::page_of(kind).into_iter().flat_map(table::Page::in_order) {
            let (sec, title) = (group.id.section(), group.id.title());
            let open = state.op_groups.is_open(kind, sec);
            let warn = match group.id {
                GroupId::Tool => feeds_warn(os.as_ref()),
                GroupId::Heights => unresolved.clone(),
                _ => None,
            };
            // An edit that a folded group hides is still what Apply lands.
            let edits = if open { 0 } else { edited.iter().filter(|m| m.section == Some(sec)).count() };
            let mut text = (group.summary)(state);
            if edits > 0 {
                text = format!("{edits} not applied \u{b7} {text}");
            }
            let r = groups::header(ui, pal, inks.warn, title, &text, &groups::Marks { warn: warn.as_deref(), field: marked == Some(sec), check: None }, open);
            ui.ctx().accesskit_node_builder(r.id, |b| b.set_label(group.id.name()));
            if scroll_to == Some(sec) {
                // Only as far as it takes to show it: a header already in
                // view does not move (the group above it stays reachable).
                r.scroll_to_me(None);
            } else if state.op_groups.take_reveal(kind, sec) {
                r.scroll_to_me(Some(egui::Align::Min));
            }
            let open = if r.clicked() {
                state.op_groups.set_open(kind, sec, !open);
                if !open {
                    state.op_tab = sec;
                    state.op_groups.mark_seen(kind, sec);
                }
                !open
            } else {
                open
            };
            if open {
                let _span = crate::frame_cost::span("ui/properties.op.group");
                super::super::layout::card(ui, |ui| (group.rows)(ui, state, &Rows { target, live, setup: live_setup, pal }));
                ui.add_space(4.0);
                spans.push((sec, r.rect.top()..ui.cursor().top()));
            }
        }
        super::page_fit::fold_to_fit(ui, state, kind, &spans);
        // #4674: the Pick buttons sit in the groups above, so the act is
        // read after them.
        if let Some(act) = ui.ctx().data(|d| d.get_temp::<Option<StartExitAct>>(act_id())).flatten() {
            match act {
                StartExitAct::Toggle(role) => start_exit_pick::toggle(state, role),
                StartExitAct::ClearIf(role) => {
                    if state.op_ui.start_exit_pick == Some(role) {
                        start_exit_pick::disarm(state);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
    });

    // F. The action band.
    ui.set_max_width((out.inner_rect.width() - 12.0).max(120.0));
    let top = ui.cursor().min.y;
    crate::frame_cost::time("ui/properties.op.actions", || actions(ui, state, target, live));
    super::super::layout::note_band(ui, BAND, ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
}

/// The warn hover of the Feeds group header (#6006): a blocked operation
/// names the state; the reason is in the Issues card, once. Skips a
/// machine misfit (#5489): that is not a tool problem.
pub(crate) fn feeds_warn(os: Option<&OperationState>) -> Option<String> {
    os.filter(|o| o.word == Word::Blocked && !o.misfit).map(|_| format!("{} - see Issues", Word::Blocked.text()))
}
