//! Help and the nonmodal start-page tip (#3030).
//! Provenance: our own UI over the shared MCP tips and per-user prefs.

use camcraft_app::mcp::tips::{self, Tip};
use egui::Ui;

use super::{browser_open, layout};
use crate::state::State;

// #5232: the Help door is the application bar's Help menu (panes/app_bar.rs).

fn entry(ui: &mut Ui, state: &mut State, tip: &Tip) {
    let os = if ui.ctx().os().is_mac() {
        "macos"
    } else {
        "linux"
    };
    let tip = tip.for_os(os);
    ui.strong(&tip.title);
    layout::list_row(ui, &tip.text);
    if let Some(url) = &tip.guide_link {
        let id = egui::Id::unique(("tip-guide", &tip.id));
        if layout::button(ui, format!("Show me: {}", tip.title))
            .on_hover_text(url)
            .clicked()
        {
            browser_open::open(ui, state.browser_build, "tip-guide", id, url);
        }
        match browser_open::take_result(ui.ctx(), id) {
            Some(Err(why)) => {
                state.fail("Tips", "Guide not opened", why.clone());
                ui.ctx().data_mut(|d| d.insert_temp(id.with("error"), why));
            }
            Some(Ok(())) => {
                state.clear_reason("Tips");
                ui.ctx().data_mut(|d| d.remove::<String>(id.with("error")));
            }
            None => {}
        }
        if ui.ctx().data(|d| d.get_temp::<String>(id.with("error"))).is_some() {
            // #6300: the word here; the reason is a row of the Issues card.
            layout::list_row(ui, crate::status_reasons::word_line("Guide not opened"));
        }
    }
}

/// A user-requested, closable window; never a modal or an automatic popup.
pub(super) fn window(ctx: &egui::Context, state: &mut State) {
    shortcuts_window(ctx, state);
    if !state.tips_open {
        return;
    }
    let _span = crate::frame_cost::span("ui/tips");
    // #5958: the kit's window; its body scrolls, its title row closes it.
    let closed = super::kit_window::closable(ctx, egui::Id::unique("help-tips"), ("help", "Tips"), 500.0, |ui| {
        match tips::all() {
            Ok(tips) => {
                for tip in tips {
                    ui.push_id(&tip.id, |ui| entry(ui, state, tip));
                    ui.separator();
                }
            }
            Err(why) => {
                // The word here; the reason is a row of the Issues card.
                if state.issues_view.reasons.get("Tips").is_none_or(|r| r != why) {
                    state.fail("Tips", "Tips unavailable", why.to_string());
                }
                layout::list_row(ui, crate::status_reasons::word_line("Tips unavailable"));
            }
        }
        layout::list_row(
            ui,
            "This preference hides only the start-screen tip. Help > Tips stays available.",
        );
        preference(ui, state);
    });
    if closed {
        state.tips_open = false;
    }
}

fn shortcuts_window(ctx: &egui::Context, state: &mut State) {
    if !state.shortcuts_open {
        return;
    }
    let closed = super::kit_window::closable(
        ctx,
        egui::Id::unique("help-shortcuts"),
        ("help", "Keyboard shortcuts"),
        380.0,
        |ui| {
            for row in super::panes::TABLE {
                if let Some(key) = row.key {
                    let name = row.menu_label.unwrap_or(row.label);
                    ui.horizontal(|ui| {
                        ui.label(name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(key.hint());
                        });
                    });
                }
            }
        },
    );
    if closed {
        state.shortcuts_open = false;
    }
}

fn preference(ui: &mut Ui, state: &mut State) {
    let mut hide = !state.show_start_tip;
    if layout::check_row(ui, "Don't show again", &mut hide).changed() {
        state.show_start_tip = !hide;
        state.persist_prefs();
    }
}

/// The tip of the day for the start page's hint line (#5961): the kit's
/// page has no slot for a card, so the tip is one line of text. The
/// opt-out and the guide link stay in Help > Tips. The line is built once
/// for each day and platform and read from the context's cache on each
/// other frame (the frame-cost rule); a tips file that is not read gives
/// the short hint "Tips unavailable" and one log line, never the reason.
pub(super) fn start_tip_text(state: &State, ctx: &egui::Context) -> Option<std::sync::Arc<str>> {
    if !state.show_start_tip
        || state.gen_jobs.busy()
        || state.import_in_progress()
        || state.ai_chat.is_running()
        || crate::play_precalc::holds_playhead(state)
    {
        return None;
    }
    let _span = crate::frame_cost::span("ui/start-tip");
    let mac = ctx.os().is_mac();
    // One stable selection per UTC day, without random state.
    #[cfg(not(target_arch = "wasm32"))]
    let day = camcraft_app::update_check::current_unix_secs().unwrap_or(0) / 86_400;
    // Browser builds have no system clock syscall; keep the first tip.
    #[cfg(target_arch = "wasm32")]
    let day = 0;
    let id = egui::Id::NULL.with("start-tip-text");
    type Cached = (u64, bool, Option<std::sync::Arc<str>>);
    if let Some((d, m, text)) = ctx.data(|data| data.get_temp::<Cached>(id))
        && d == day
        && m == mac
    {
        return text;
    }
    let text: Option<std::sync::Arc<str>> = match tips::all() {
        Ok([]) => None,
        Ok(all) => {
            let tip = all[(day % all.len() as u64) as usize].for_os(if mac { "macos" } else { "linux" });
            Some(format!("Tip of the day: {}. {}", tip.title, tip.text).into())
        }
        Err(why) => {
            diag_warn!("{why}");
            Some("Tips unavailable".into())
        }
    };
    ctx.data_mut(|data| data.insert_temp::<Cached>(id, (day, mac, text.clone())));
    text
}
