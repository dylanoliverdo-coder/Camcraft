//! The GUI's live MCP host (#183): each frame, the agent's waiting calls
//! are answered on the UI thread against the window's own document and
//! History through `camcraft_app::mcp::answer_live`, so the browser
//! shows an agent's step and Ctrl+Z undoes it like any user step.
//! Provenance: our own code over our own app seam; no HSMWorks material.

use crate::state::State;

/// Answer every waiting request. Safe to call every frame; never blocks
/// (each agent waits for its answer, so there is rarely more than one).
pub fn pump(state: &mut State) {
    let waiting: Vec<_> = state
        .mcp
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in waiting {
        answer_request(state, request, false);
    }
    // #3751: `camcraft-cli --ui` calls take the same door as an agent's.
    // The link file follows the open project, for `--window <project>`.
    if let Some(link) = state.ui_link.as_mut() {
        link.note_project(state.project_path.as_deref());
    }
    let link_waiting: Vec<_> = state
        .ui_link
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in link_waiting {
        answer_request(state, request, false);
    }
    let ai_waiting: Vec<_> = state
        .ai_mcp_inbox
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in ai_waiting {
        if state.ai_chat.accepts_mcp_requests() {
            answer_request(state, request, true);
        }
        // Dropping a stale request disconnects its reply channel without executing it.
    }
}

fn answer_request(state: &mut State, request: camcraft_app::mcp::Request, track_ai_turn: bool) {
    let before_entries = state.history.done_entry_ids();
    let before_revision = state.history.revision();
    let before_groups = camcraft_app::model_group::groups(&state.world);
    // #7033: a gated call from the CLI or an MCP client opens a request in
    // the window and runs only after the operator's click there.
    let approved = if track_ai_turn {
        state.ai_chat.take_approved_call()
    } else {
        let base = std::env::current_dir().ok();
        let window = camcraft_app::mcp::ApprovalWindow {
            document: state.project_path.as_deref(),
            base: base.as_deref(),
            can_ask: crate::egui_app::kit_prompt::live_approval::can_ask(state),
        };
        match state.live_approval.gate(request.line(), &window, std::time::Instant::now()) {
            camcraft_app::mcp::Verdict::Run(approved) => approved,
            camcraft_app::mcp::Verdict::Answer(reply) => {
                if state.live_approval.pending().is_some() {
                    *state.status = "agent: a call waits for your approval".to_owned();
                }
                request.answer(reply);
                return;
            }
        }
    };
    let options = camcraft_app::mcp::LiveOptions {
        gate: camcraft_app::mcp::LiveGate {
            approved,
            auto_approve_non_critical: false,
        },
        selection: Some(state.selection_context()),
        read_only: state.project_read_only,
        // #3608: an agent's save over the window's file meets the window's stamp.
        doc_stamp: state.save_guard.stamp.clone(),
    };
    // #7031: a generate call of the CLI or an agent runs on the worker and
    // is answered when it ends; the AI chat's turn stays synchronous.
    let request = if track_ai_turn {
        request
    } else {
        match crate::mcp_generate::take(state, request, &options) {
            Some(request) => request,
            None => return,
        }
    };
    let answer = camcraft_app::mcp::answer_live_with(
        &state.world,
        &mut state.history,
        state.project_path.as_deref(),
        request.line(),
        &options,
    );
    if track_ai_turn {
        state.ai_chat.note_mcp_execution(&before_entries, &state.history);
    }
    // #6892: a tool may have changed the document, and a moved history
    // revision says that it did. Every view keyed on the document version
    // refetches, the same as after an undo.
    if answer.tool.is_some() || state.history.revision() != before_revision {
        state.doc_version += 1;
    }
    if let Some(tool) = &answer.tool {
        *state.status = format!("agent: {tool}");
    }
    if before_groups != camcraft_app::model_group::groups(&state.world) {
        state.note_external_model_group_change();
    }
    // #3608: after an agent's save over the window's file, the window keeps
    // the new stamp, so its own next Save does not ask about our own write.
    if let Some(stamp) = answer.doc_stamp.filter(|s| state.project_path.as_deref() == Some(s.path())) {
        state.save_guard.stamp = Some(stamp);
    }
    request.answer(answer.reply);
}

/// The status strip's note while the server listens, so the user can
/// see the window is open to an agent.
#[must_use]
pub fn badge(state: &State) -> Option<String> {
    state.mcp.as_ref()?.addr().map(|addr| format!("MCP listening on {addr}"))
}
