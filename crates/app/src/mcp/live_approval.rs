//! The approval request of a live call that the gate refuses (#7033): a
//! caller outside the window (`camcraft-cli --ui`, an MCP client) asks for a
//! file write or another gated step, the window shows one request with the
//! exact tool, the resolved paths and the arguments, and the operator
//! approves or refuses it there. The caller is told what is open and
//! repeats the same call afterwards.
//!
//! The law, pinned by tests: only [`LiveApproval::approve`] (the window's
//! button) grants, and only for the request that the window drew in an
//! earlier frame; an approval covers one call with the same tool and the
//! same arguments, once, for one document, for [`LIFETIME`]; a refused,
//! expired, replayed or changed call runs nothing; while one request waits,
//! another gated call is refused and never replaces it.
//!
//! Provenance: our own state machine over the gate of `live.rs` (#1942).
//! Clean-room, public sources only.

use super::live::{is_live_refused, requires_approval, ApprovedCall};
use super::live_approval_paths::describe;
use super::tool_err;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long a request, or the approval of one, stays valid.
pub const LIFETIME: Duration = Duration::from_secs(300);

/// What the window knows when it decides one call.
#[derive(Clone, Copy, Debug)]
pub struct Window<'a> {
    /// The open document's file, `None` while it is not saved yet.
    pub document: Option<&'a Path>,
    /// The window's working folder: a relative path opens against it.
    pub base: Option<&'a Path>,
    /// False while another prompt covers the approval prompt.
    pub can_ask: bool,
}

/// One call that waits for, or got, the operator's answer.
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    serial: u64,
    tool: String,
    arguments: Value,
    document: Option<PathBuf>,
    asked: Instant,
    lines: Vec<String>,
    destination: Option<String>,
}

impl ApprovalRequest {
    fn same_call(&self, tool: &str, args: &Value) -> bool {
        self.tool == tool && self.arguments == *args
    }

    fn live(&self, document: Option<&Path>, now: Instant) -> bool {
        now.saturating_duration_since(self.asked) <= LIFETIME && self.document.as_deref() == document
    }

    /// The number that binds the window's click to this request.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The tool the caller asks to run.
    #[must_use]
    pub fn tool(&self) -> &str {
        &self.tool
    }

    /// The first destination, absolute, as the tool will open it.
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.destination.as_deref()
    }

    /// The lines the window shows: operation, each path, document, arguments.
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

/// What the window does with one wire line.
#[derive(Debug)]
pub enum Verdict {
    /// Run the line; the approval, if any, is the one the operator gave.
    Run(Option<ApprovedCall>),
    /// Answer the line now with this reply; nothing runs.
    Answer(Option<String>),
}

/// The pending request, the operator's grant and refusal of one call.
#[derive(Debug, Default)]
pub struct LiveApproval {
    pending: Option<ApprovalRequest>,
    granted: Option<ApprovalRequest>,
    refused: Option<ApprovalRequest>,
    next_serial: u64,
    drawn: Option<u64>,
}

impl LiveApproval {
    /// The request that waits for the operator, if any.
    #[must_use]
    pub fn pending(&self) -> Option<&ApprovalRequest> {
        self.pending.as_ref()
    }

    /// The window draws request `serial` this frame. True when it drew the
    /// same request in an earlier frame, so the operator has seen it and a
    /// click of this frame is meant for it.
    pub fn drawn(&mut self, serial: u64) -> bool {
        self.drawn.replace(serial) == Some(serial)
    }

    /// The operator approves request `serial`. It covers that one call. A
    /// request that is not pending, too old, or of another document is not
    /// granted (false).
    pub fn approve(&mut self, serial: u64, document: Option<&Path>, now: Instant) -> bool {
        if !self.pending.as_ref().is_some_and(|r| r.serial == serial && r.live(document, now)) {
            return false;
        }
        let Some(mut request) = self.pending.take() else { return false };
        request.asked = now;
        self.granted = Some(request);
        true
    }

    /// The operator refuses request `serial`. Nothing runs.
    pub fn refuse(&mut self, serial: u64, now: Instant) {
        if !self.pending.as_ref().is_some_and(|r| r.serial == serial) {
            return;
        }
        if let Some(mut request) = self.pending.take() {
            request.asked = now;
            self.refused = Some(request);
        }
    }

    /// Drop each request that is old, or that belongs to another document.
    /// The window calls it each frame before it draws the prompt.
    pub fn expire(&mut self, document: Option<&Path>, now: Instant) {
        for slot in [&mut self.pending, &mut self.granted, &mut self.refused] {
            if slot.as_ref().is_some_and(|r| !r.live(document, now)) {
                *slot = None;
            }
        }
    }

    /// The window opened or started another document: no request, grant or
    /// refusal of the old one applies to it, even when both are unsaved.
    pub fn new_document(&mut self) {
        self.pending = None;
        self.granted = None;
        self.refused = None;
    }

    /// Decide one wire line from a caller outside the window. A call that
    /// needs no approval runs as before; a gated call runs only with the
    /// operator's grant, and otherwise opens (or keeps) one request.
    pub fn gate(&mut self, line: &str, window: &Window<'_>, now: Instant) -> Verdict {
        let Some((id, tool, args)) = gated_call(line) else {
            return Verdict::Run(None);
        };
        self.expire(window.document, now);
        if self.granted.as_ref().is_some_and(|r| r.same_call(&tool, &args)) {
            self.granted = None;
            return Verdict::Run(Some(ApprovedCall::new(&tool, args)));
        }
        let text = self.answer(&tool, args, window, now);
        let reply = json!({ "jsonrpc": "2.0", "id": id, "result": tool_err(&text) }).to_string();
        Verdict::Answer(Some(reply))
    }

    fn answer(&mut self, tool: &str, args: Value, window: &Window<'_>, now: Instant) -> String {
        if self.refused.as_ref().is_some_and(|r| r.same_call(tool, &args)) {
            self.refused = None;
            return format!(
                "{tool}: the operator refused this request in the window. Nothing was written. \
                 Send the call again to ask again."
            );
        }
        if let Some(open) = &self.pending {
            if open.same_call(tool, &args) {
                return pending_text(tool, open.target());
            }
            return format!(
                "{tool}: refused, another approval request ({}) waits in the window. Nothing was \
                 written. Send this call again after the operator answers that request.",
                open.tool
            );
        }
        if !window.can_ask {
            return format!(
                "{tool}: approval unavailable. Another prompt in the window waits for the operator, \
                 so no approval request is pending. Nothing was written. Ask the operator to {}, or \
                 send this call again after that prompt is answered.",
                menu_action(tool)
            );
        }
        let shown = match describe(tool, &args, window.base) {
            Ok(shown) => shown,
            Err(why) => return format!("{tool}: refused, {why} No approval request is pending. Nothing was written."),
        };
        let mut lines = shown.lines;
        let document = window.document.map(Path::to_path_buf);
        let doc_line = document
            .as_ref()
            .map_or_else(|| "Document: not saved yet".to_owned(), |d| format!("Document: {}", d.display()));
        let at = lines.len().saturating_sub(1);
        lines.insert(at, doc_line);
        self.next_serial = self.next_serial.wrapping_add(1);
        let text = pending_text(tool, shown.destination.as_deref());
        self.pending = Some(ApprovalRequest {
            serial: self.next_serial,
            tool: tool.to_owned(),
            arguments: args,
            document,
            asked: now,
            lines,
            destination: shown.destination,
        });
        text
    }
}

/// The id, tool and arguments of a well-formed `tools/call` request that
/// needs approval. A notification (no id) or a malformed line is left to
/// the server, which runs nothing for it.
fn gated_call(line: &str) -> Option<(Value, String, Value)> {
    let msg: Value = serde_json::from_str(line.trim()).ok()?;
    if msg.get("jsonrpc") != Some(&json!("2.0")) || msg.get("method").and_then(Value::as_str) != Some("tools/call") {
        return None;
    }
    let id = msg.get("id").filter(|id| id.is_string() || id.is_number())?.clone();
    let params = msg.get("params")?;
    let tool = params.get("name")?.as_str()?.to_owned();
    let args = params.get("arguments").cloned().filter(|a| !a.is_null()).unwrap_or_else(|| json!({}));
    if is_live_refused(&tool) || requires_approval(&tool, &args).is_none() {
        return None;
    }
    Some((id, tool, args))
}

/// The window's own way to do what the call asks.
fn menu_action(tool: &str) -> &'static str {
    match tool {
        "save_project" => "use File > Save As in the window",
        "post" => "post the program from the window",
        _ => "use the matching command in the window's menus",
    }
}

fn pending_text(tool: &str, target: Option<&str>) -> String {
    let target = target.map_or_else(String::new, |t| format!(" for the path {t}"));
    format!(
        "{tool}: approval pending. The window asks the operator to approve this call{target}. \
         Nothing was written. After the operator answers in the window, send this same call again. \
         The request ends after {} minutes.",
        LIFETIME.as_secs() / 60
    )
}

#[cfg(test)]
#[path = "live_approval_tests.rs"]
mod tests;
