//! #7031: a live `generate` call (`camcraft-cli --ui ... call generate`)
//! runs on the window's background worker. The frame that takes the call
//! does not answer it; the window paints with the progress overlay while
//! the call waits; Cancel answers "cancelled" and lands nothing; each other
//! end of the run answers as the synchronous tool does.
//!
//! Gate map: covers ui::mcp_generate, ui::mcp_host, ui::gen_worker, app::mcp::live.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use camcraft_app::commands::{CommandError, GenerateOperation};
use camcraft_app::mcp::{Inbox, Request};
use serde_json::{json, Value};

use super::call;
use super::super::*;
use crate::egui_app::view_notices::CANCEL;

type Outcome = Result<GenerateOperation, CommandError>;

const OP: &str = "Contour1";

/// A seeded window that generates in the background, as the shell does.
fn window() -> (Harness<'static, ShellUi>, mpsc::Sender<Request>) {
    let mut h = shell_harness();
    h.run();
    h.state_mut().state.gen_jobs.background = true;
    let (tx, inbox) = Inbox::channel();
    h.state_mut().state.mcp = Some(inbox);
    (h, tx)
}

fn send(tx: &mpsc::Sender<Request>, id: u64, args: Value) -> Receiver<Option<String>> {
    let (req, rx) = Request::pair(call(id, "generate", args));
    tx.send(req).expect("inbox open");
    rx
}

/// Take the waiting call in one pump, then hold its run as a slow worker
/// would: the run's result comes only through the returned sender.
fn held_call(h: &mut Harness<'static, ShellUi>, tx: &mpsc::Sender<Request>) -> (Receiver<Option<String>>, Sender<Outcome>) {
    let rx = send(tx, 1, json!({ "name": OP }));
    crate::mcp_host::pump(&mut h.state_mut().state);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty), "the frame that takes the call does not generate it");
    assert!(h.state().state.gen_jobs.holds(OP), "the worker runs the call's operation");
    let (worker, result) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with(OP, result);
    (rx, worker)
}

fn reply(rx: &Receiver<Option<String>>) -> Value {
    let line = rx.try_recv().expect("the call has its answer").expect("a reply line");
    serde_json::from_str(&line).expect("json")
}

fn error_text(v: &Value) -> String {
    assert_eq!(v["result"]["isError"], json!(true), "{v}");
    v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

#[test]
fn the_window_paints_while_a_live_generate_waits_and_cancel_answers_cancelled() {
    let (mut h, tx) = window();
    let before = h.state().state.history.done_len();
    let (rx, _worker) = held_call(&mut h, &tx);
    h.run_steps(3);
    let progress = h.state().state.gen_progress().expect("the overlay shows the live call's run");
    assert_eq!(progress.name, OP);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty), "no answer while the worker runs");
    h.get_by_label(CANCEL).click();
    h.run_steps(2);
    let text = error_text(&reply(&rx));
    assert_eq!(
        text,
        format!("generate: {OP} - cancelled in the window before it finished; no new toolpath was written and its old toolpath stays")
    );
    assert_eq!(h.state().state.history.done_len(), before, "a cancelled call lands nothing");
    assert!(!h.state().state.gen_jobs.live.waiting(), "the call is done");
}

type Prep = fn(&mut Harness<'static, ShellUi>, &mpsc::Sender<Request>);

/// `OP` is generated first, so it is Ok.
fn generate_op_first(h: &mut Harness<'static, ShellUi>, _tx: &mpsc::Sender<Request>) {
    let st = &mut h.state_mut().state;
    let first = GenerateOperation::new(&st.world, OP).expect("the seed generates");
    st.history.execute(&st.world, first);
}

/// `OP`'s tool is gone (a raw delete, past the MCP door that guards it):
/// its generation is refused when it stages, on the UI thread, before any
/// worker runs.
fn delete_ops_tool(h: &mut Harness<'static, ShellUi>, _tx: &mpsc::Sender<Request>) {
    let st = &mut h.state_mut().state;
    let gone = camcraft_app::commands::DeleteTool::new(&st.world, "EM-0600-4FL").expect("the seed's tool");
    st.history.execute(&st.world, gone);
}

/// The answer of `args` on a seed made ready by `prep`: on the frame (no
/// worker) and on the worker. Also the History growth of each.
fn both_answers(args: &Value, prep: Prep) -> ((Value, usize), (Value, usize)) {
    let run = |background: bool| {
        let (mut h, tx) = window();
        h.state_mut().state.gen_jobs.background = background;
        prep(&mut h, &tx);
        let before = h.state().state.history.done_len();
        let rx = send(&tx, 1, args.clone());
        let deadline = Instant::now() + Duration::from_secs(60);
        let got = loop {
            h.run_steps(1);
            match rx.try_recv() {
                Ok(line) => break serde_json::from_str::<Value>(&line.expect("a reply line")).expect("json"),
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
                Err(e) => panic!("no answer: {e}"),
            }
        };
        assert_eq!(h.state().state.status, "agent: generate");
        (got, h.state().state.history.done_len() - before)
    };
    (run(false), run(true))
}

#[test]
fn a_live_generate_answers_as_the_synchronous_tool_does() {
    let ((want, want_steps), (got, steps)) = both_answers(&json!({ "name": OP }), generate_op_first);
    assert_eq!(want["result"]["isError"], json!(false), "{want}");
    assert_eq!(want["result"]["structuredContent"]["generated"][0]["name"], json!(OP), "{want}");
    assert_eq!(got, want, "the worker's answer is the synchronous answer");
    assert_eq!((steps, want_steps), (1, 1), "one undoable generation each");
}

#[test]
fn an_unnamed_live_generate_passes_over_ok_operations_as_the_synchronous_tool_does() {
    let ((want, want_steps), (got, steps)) = both_answers(&json!({}), generate_op_first);
    let rows = want["result"]["structuredContent"]["generated"].as_array().cloned().unwrap_or_default();
    assert!(rows.iter().all(|r| r["name"] != json!(OP)), "the Ok operation is passed over: {want}");
    assert_eq!(got, want, "the worker's answer is the synchronous answer");
    assert_eq!(steps, want_steps);
}

#[test]
fn a_refusal_on_the_worker_answers_with_its_refusal_text() {
    let (mut h, tx) = window();
    let (rx, worker) = held_call(&mut h, &tx);
    worker.send(Err(CommandError::Machining("no room for the cutter".into()))).expect("listener");
    h.run_steps(2);
    let text = error_text(&reply(&rx));
    let want = camcraft_app::mcp::LiveGenerate::refusal_text(OP, &CommandError::Machining("no room for the cutter".into()));
    assert_eq!(text, format!("generate: {want}"));
}

#[test]
fn a_result_for_a_changed_operation_is_discarded_and_answered() {
    let (mut h, tx) = window();
    let (rx, worker) = held_call(&mut h, &tx);
    let staged = GenerateOperation::new(&h.state().state.world, OP).expect("the seed generates");
    // The user edits the operation while the worker runs.
    let mut params = {
        let st = &h.state().state;
        let e = camcraft_app::model::find_by_name(&st.world, OP).expect("the seed's op");
        camcraft_app::model::operation_of(&st.world, &e).expect("op").params.clone()
    };
    if let camcraft_app::operation::OpParams::Contour { stepdown, .. } = &mut params {
        *stepdown = 2.5;
    }
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: OP.into(), params });
    h.run_steps(2);
    let before = h.state().state.history.done_len();
    assert!(h.state().state.gen_jobs.live.waiting(), "the call still waits");
    worker.send(Ok(staged)).expect("listener");
    h.run_steps(2);
    let text = error_text(&reply(&rx));
    assert_eq!(text, format!("generate: {OP} - discarded: the operation changed while it generated - generate it again"));
    assert_eq!(h.state().state.history.done_len(), before, "the stale result lands nothing");
}

#[test]
fn a_worker_that_ends_with_no_result_is_answered() {
    let (mut h, tx) = window();
    let (rx, worker) = held_call(&mut h, &tx);
    drop(worker);
    h.run_steps(2);
    assert_eq!(error_text(&reply(&rx)), format!("generate: {OP} - the worker stopped without a result"));
}

#[test]
fn a_second_generate_while_one_waits_is_refused_by_name() {
    let (mut h, tx) = window();
    let (first, _worker) = held_call(&mut h, &tx);
    let second = send(&tx, 2, json!({}));
    crate::mcp_host::pump(&mut h.state_mut().state);
    let v = reply(&second);
    assert_eq!(v["id"], json!(2));
    assert_eq!(error_text(&v), format!("generate: another generate is running ({OP}) - wait for its worker to finish"));
    assert_eq!(first.try_recv(), Err(TryRecvError::Empty), "the first call still waits");
}

#[test]
fn a_window_without_the_worker_answers_on_the_frame() {
    let (mut h, tx) = window();
    h.state_mut().state.gen_jobs.background = false;
    let rx = send(&tx, 1, json!({ "name": OP }));
    crate::mcp_host::pump(&mut h.state_mut().state);
    assert_eq!(reply(&rx)["result"]["isError"], json!(false));
}

#[test]
fn a_refusal_when_an_operation_stages_answers_as_the_synchronous_tool_does() {
    let ((want, want_steps), (got, steps)) = both_answers(&json!({ "name": OP }), delete_ops_tool);
    assert!(error_text(&want).contains("EM-0600-4FL' is gone"), "refused for its tool: {want}");
    assert_eq!(got, want, "the worker's answer is the synchronous answer");
    assert_eq!(steps, want_steps);
}

#[test]
fn a_document_replaced_while_a_call_waits_ends_it_and_generates_nothing() {
    let (mut h, tx) = window();
    // The window's own run is on the worker; the call waits behind it.
    let (_user, user_run) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with(OP, user_run);
    let before = h.state().state.history.done_len();
    let rx = send(&tx, 1, json!({ "name": OP }));
    crate::mcp_host::pump(&mut h.state_mut().state);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty), "the call waits");
    let second = send(&tx, 2, json!({}));
    crate::mcp_host::pump(&mut h.state_mut().state);
    assert_eq!(
        error_text(&reply(&second)),
        format!("generate: another generate is running ({OP}, waiting for the window's own generation) - wait for its worker to finish")
    );
    // New or Open (`abandon_imports`) replaces the document.
    h.state_mut().state.gen_jobs.replace_document();
    h.run_steps(2);
    assert_eq!(
        error_text(&reply(&rx)),
        "generate: cancelled: the window's document was replaced (New or Open) before the call finished; nothing more was generated"
    );
    assert_eq!(h.state().state.history.done_len(), before, "nothing of the call runs after the replace");
    assert!(!h.state().state.gen_jobs.live.waiting());
}
