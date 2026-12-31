//! Each door of the post holds a piece with two materials, writes nothing, and lets the same job
//! through when the two agree.
//! Provenance: our own tests.

use std::path::Path;
use std::process::Command;

use camcraft_app::commands::{History, SetPostOptions, SetSetupMachine};
use camcraft_app::document_copy::Staged;
use camcraft_app::mcp::{ApprovedCall, LiveGate, LiveOptions, Server, answer_live_with};
use camcraft_app::posting::{self, job};
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::{program_time, project, script, setup_sheet};
use serde_json::{Value, json};

use super::doc::*;

type M = Option<camcraft_app::tools::WorkMaterial>;

const HELD: &str = "one piece, two materials: Setup1 says Mild steel, Setup2 says Brass, and Setup2 cuts what Setup1 leaves behind";

/// A Face in each setup, generated. `second`: what Setup2 says.
fn job_with(second: M) -> Doc {
    let mut d = Doc::blocks(&[STEEL, second]);
    d.takes(2);
    d.face(1);
    d.face(2);
    d.generated()
}

fn files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir).expect("a folder").map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned()).collect()
}

/// The same with a copy of Setup1 in the same hold, and nobody picks a source (#9854).
fn copy_with(second: M) -> Doc {
    let mut d = super::same_hold_jobs::copy_in_the_same_hold();
    d.material(2, second);
    assert_eq!(camcraft_app::setup_stock::stored(&d.w, "Setup2"), None);
    d.generated()
}

/// The answer of a tool of the MCP server, as text.
fn called(s: &mut Server, tool: &str, args: &Value) -> String {
    let ask = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
    s.handle(&ask).expect("a response")["result"].to_string()
}

/// The script of the Fanuc post.
fn cps() -> String {
    posting::script_of(&camcraft_app::schema::PostRef::Builtin).expect("the script").1
}

/// The same document, with "One file per setup".
fn several(d: &Doc) -> Doc {
    let mut d = Doc::open(&d.text());
    let options = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&d.w) };
    d.h.execute(&d.w, SetPostOptions::new(&d.w, options).expect("the option"));
    d
}

/// Each door: what it says for the document, with a folder to write in.
type Door = (&'static str, fn(&Doc, &Path) -> Result<(), String>);

const DOORS: [Door; 19] = [
    ("one file", |d, dir| posting::post_setup(&d.w, &dir.join("a.nc")).map(drop)),
    ("one file, not written", |d, _| posting::post_setup_unwritten(&d.w).map(drop)),
    ("one file by a named post", |d, dir| posting::post_script(&d.w, &dir.join("a.nc"), &cps()).map(drop)),
    ("all setups", |d, dir| posting::post_mounts(&d.w, &dir.join("a.nc")).map(drop)),
    ("all setups by a named post", |d, dir| posting::post_mounts_script(&d.w, &dir.join("a.nc"), &cps()).map(drop)),
    ("a file for each setup", |d, dir| posting::post_mounts(&several(d).w, &dir.join("a.nc")).map(drop)),
    ("a file for each setup by a named post", |d, dir| posting::post_mounts_script(&several(d).w, &dir.join("a.nc"), &cps()).map(drop)),
    ("a file for each operation", |d, dir| posting::post_per_op(&d.w, dir, "a").map(drop)),
    ("a file for each operation by a named post", |d, dir| posting::post_per_op_script(&d.w, dir, "a", &cps()).map(drop)),
    ("the hold of the window", |d, _| posting::post_hold(&d.w, false).map(drop)),
    ("the hold of the window, a file for each operation", |d, _| posting::post_hold(&d.w, true).map(drop)),
    ("the background job of the window", |d, dir| {
        let staged = Staged::of(&d.w).expect("a copy");
        match job::check(staged, job::PostRequest::Program(dir.join("a.nc")), None) {
            job::Checked::Passed(_) => Ok(()),
            other => Err(format!("{other:?}")),
        }
    }),
    ("the context of the post editor", |d, _| posting::program_context(&d.w, &cps(), None).map(drop)),
    ("a script", |d, dir| {
        let file = save(d, dir);
        let out = script::run(&format!("cam.load({}); cam.post({{ to: {} }})", json!(file), json!(dir.join("a.nc"))));
        if out.ok { Ok(()) } else { Err(out.errors.join("; ")) }
    }),
    ("the CLI", |d, dir| {
        let (file, nc) = (save(d, dir), dir.join("a.nc"));
        let out = Command::new(env!("CARGO_BIN_EXE_camcraft-cli")).arg("process").arg(file).arg("-o").arg(nc).output().expect("the CLI runs");
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
    }),
    ("MCP post", |d, dir| mcp(d, dir, "post", &json!({ "output": dir.join("a.nc") }))),
    ("MCP preview of a post", |d, dir| mcp(d, dir, "preview_post", &json!({ "source": cps() }))),
    ("MCP verify", |d, dir| mcp(d, dir, "verify", &json!({}))),
    ("a live session", |d, dir| {
        let args = json!({ "output": dir.join("a.nc") });
        let ask = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "post", "arguments": args } });
        // The user approves the write in the window.
        let options = LiveOptions { gate: LiveGate { approved: Some(ApprovedCall::new("post", args)), ..LiveGate::default() }, ..LiveOptions::default() };
        let mut h = History::default();
        let reply = answer_live_with(&d.w, &mut h, None, &ask.to_string(), &options).reply.expect("a reply");
        answer(&reply)
    }),
];

fn save(d: &Doc, dir: &Path) -> String {
    let file = dir.join("job.camproj");
    std::fs::write(&file, d.text()).expect("write");
    file.display().to_string()
}

fn mcp(d: &Doc, dir: &Path, tool: &str, args: &Value) -> Result<(), String> {
    let mut s = Server::new();
    called(&mut s, "open_project", &json!({ "path": save(d, dir) }));
    answer(&called(&mut s, tool, args))
}

fn answer(text: &str) -> Result<(), String> {
    let refused = text.contains("\"isError\":true") || text.contains("\"ok\":false");
    if refused { Err(text.to_owned()) } else { Ok(()) }
}

#[test]
fn each_door_of_the_post_holds_the_job_and_writes_nothing() {
    each_door(&job_with(BRASS), &job_with(STEEL));
}

/// #9854: nobody picked a source for the copy.
#[test]
fn each_door_of_the_post_holds_a_copy_in_the_same_hold() {
    each_door(&copy_with(BRASS), &copy_with(STEEL));
}

fn each_door(held: &Doc, free: &Doc) {
    let mut wrong = Vec::new();
    for (door, post) in DOORS {
        let dir = tempfile::tempdir().expect("a folder");
        match post(held, dir.path()) {
            Err(why) if why.contains(HELD) && why.contains("state Mild steel on the stock of Setup2") => {}
            other => wrong.push(format!("{door}: {other:?}")),
        }
        let written: Vec<String> = files(dir.path()).into_iter().filter(|f| f != "job.camproj").collect();
        if !written.is_empty() {
            wrong.push(format!("{door} wrote {written:?}"));
        }
        let dir = tempfile::tempdir().expect("a folder");
        if let Err(why) = post(free, dir.path()) {
            wrong.push(format!("{door}, the same material: {why}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Two machines: a file for each.
#[test]
fn a_program_of_several_mounts_is_held() {
    let mut d = job_with(BRASS);
    d.h.execute(&d.w, SetSetupMachine::builtin(&d.w, "Setup2", "Tormach 770M").expect("a second machine"));
    let dir = tempfile::tempdir().expect("a folder");
    let d = d.generated_where_it_can();
    let gate = posting::verification_report(&d.w);
    assert!(gate.problems.iter().any(|p| p.contains(HELD)), "{:?}", gate.problems);
    let why = posting::post_mounts(&d.w, &dir.path().join("a.nc")).expect_err("held");
    println!("{why}");
    assert!(files(dir.path()).is_empty());
}

/// The finding of `verify` has a stable name.
#[test]
fn an_agent_reads_the_kind_of_the_hold() {
    let d = job_with(BRASS);
    let dir = tempfile::tempdir().expect("a folder");
    let mut s = Server::new();
    called(&mut s, "open_project", &json!({ "path": save(&d, dir.path()) }));
    let text = called(&mut s, "verify", &json!({}));
    assert!(text.contains("\"gate_kind\":\"one_piece_two_materials\"") && text.contains(HELD), "{text}");
    // The way out that the text names, by the tools.
    for (tool, args) in [("activate_setup", json!({ "name": "Setup1" })), ("activate_setup", json!({ "name": "Setup2" })), ("set_stock_material", json!({ "material": "mild_steel" })), ("generate", json!({}))] {
        assert!(answer(&called(&mut s, tool, &args)).is_ok(), "{tool}");
    }
    let verify = |s: &mut Server| {
        let text = called(s, "verify", &json!({}));
        assert!(text.contains("\"gate\":{"), "the gate ran: {text}");
        text.contains("one_piece_two_materials")
    };
    assert!(!verify(&mut s));
    // The other one.
    for (tool, args) in [("set_stock_material", json!({ "material": "brass" })), ("generate", json!({}))] {
        assert!(answer(&called(&mut s, tool, &args)).is_ok(), "{tool}");
    }
    assert!(verify(&mut s));
    for (tool, args) in [("set_setup_stock_source", json!({ "setup": "Setup2", "source": "own" })), ("generate", json!({}))] {
        assert!(answer(&called(&mut s, tool, &args)).is_ok(), "{tool}");
    }
    assert!(!verify(&mut s));
}

/// A setup sheet and an estimate are no program. They are made on `main` while the gate holds the
/// post for another reason, so also here, and they do not change.
#[test]
fn a_setup_sheet_is_made_while_the_post_is_held() {
    let (held, own) = (job_with(BRASS), {
        let mut d = job_with(BRASS);
        d.own(2);
        d
    });
    assert_eq!(setup_sheet::render_all(&held.w).len(), 2);
    assert_eq!(setup_sheet::render_all(&held.w)[0], setup_sheet::render_all(&own.w)[0]);
    let seconds = program_time::program(&held.w).to_json();
    assert!(seconds.is_object(), "{seconds}");
    // Another hold of the gate, as on `main`: a machine that is too slow.
    let mut slow = job_with(STEEL);
    slow.h.execute(&slow.w, camcraft_app::commands::SetSetupMachine::builtin(&slow.w, "Setup2", "Tormach 770M").expect("a machine"));
    assert!(!posting::verification_report(&slow.w).problems.is_empty());
    assert_eq!(setup_sheet::render_all(&slow.w).len(), 2);
    let _ = project::save_text(&held.w);
}
