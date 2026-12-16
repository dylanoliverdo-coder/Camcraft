//! #5859: the read-back of a posted program reaches `post` and `get_readback` as structured findings:
//! a Klartext program is read back, any other post is "not checked", never passed.
//! Provenance: our own tests over the MCP surface and `camcraft_app::posting_readback`.

use crate::Client;
use serde_json::{json, Value};
use std::path::Path;

const KLARTEXT: &str = "Heidenhain Klartext";
const PICOMAX: &str = "Fehlmann Picomax 55 (iTNC 530)";

/// A Face job on `machine` (a built-in name; None keeps the default machine) with `post` selected.
fn client_with_face(dir: &Path, post: &str, machine: Option<&str>) -> Client {
    let mut c = Client::new();
    let block = dir.join("block.stl");
    crate::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    if let Some(m) = machine {
        c.ok("load_machine", json!({ "builtin": m }));
    }
    c.ok("select_post", json!({ "post": post }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    if machine.is_some() {
        // The Picomax spindle turns 9000 rpm at most; the tool is set to a speed it takes.
        c.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "rpm": 6000.0 } }));
    }
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    c
}

fn finding_rules(v: &Value) -> Vec<String> {
    v["findings"].as_array().map(|a| a.iter().filter_map(|r| r["rule"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

#[test]
fn a_klartext_post_reads_back_in_the_post_answer_and_in_get_readback() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client_with_face(dir.path(), KLARTEXT, Some(PICOMAX));
    let out = dir.path().join("job.h");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_ne!(rb["verdict"], json!("not-checked"), "a Klartext program is read: {rb}");
    assert_ne!(rb["verdict"], json!("failed"), "a clean post reads back clean: {rb}");
    let got = c.ok("get_readback", json!({}));
    assert_eq!(got, *rb, "post and get_readback give the same read-back");
    // A rule that did not judge is a finding with a reason, never a pass.
    for f in got["findings"].as_array().expect("findings") {
        assert_eq!(f["severity"], json!("not-checked"), "{f}");
        assert!(f["message"].as_str().is_some_and(|m| !m.is_empty()), "{f}");
        assert!(f["line"].is_null(), "{f}");
    }
}

#[test]
fn a_program_that_read_back_does_not_read_is_not_checked_never_passed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client_with_face(dir.path(), "Fanuc", None);
    let out = dir.path().join("job.nc");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_eq!(rb["verdict"], json!("not-checked"), "{rb}");
    assert_eq!(rb["blocks_post"], json!(false), "{rb}");
    assert_eq!(finding_rules(rb), vec!["read-back".to_owned()], "{rb}");
    assert_eq!(rb["findings"][0]["severity"], json!("not-checked"), "{rb}");
    assert!(rb["findings"][0]["message"].as_str().is_some_and(|m| m.contains("Heidenhain Klartext")), "{rb}");
    assert_eq!(c.ok("get_readback", json!({})), *rb);
}

#[test]
fn explicit_post_overrides_select_the_reader_in_both_directions() {
    let dir = tempfile::tempdir().expect("temp dir");
    // The Picomax needs a manual-change post. Use the default machine for the Fanuc override.
    let mut mounted_klartext = client_with_face(dir.path(), KLARTEXT, None);
    let fanuc = dir.path().join("override.nc");
    let posted = mounted_klartext.ok("post", json!({ "output": fanuc, "post": "Fanuc" }));
    let readback = &posted["readback"];
    assert_eq!(readback["verdict"], json!("not-checked"), "{posted}");
    assert_eq!(finding_rules(readback), ["read-back"], "{posted}");
    assert!(readback["findings"][0]["message"].as_str().is_some_and(|m| m.contains("posted by Fanuc")), "{posted}");
    assert!(std::fs::read_to_string(fanuc).expect("Fanuc file").contains("M30"));

    let mut mounted_fanuc = client_with_face(dir.path(), "Fanuc", Some(PICOMAX));
    let klartext = dir.path().join("override.h");
    let posted = mounted_fanuc.ok("post", json!({ "output": klartext, "post": KLARTEXT }));
    assert!(std::fs::read_to_string(klartext).expect("Klartext file").contains("BEGIN PGM"));
    assert_eq!(posted["readback"]["verdict"], json!("partial"), "{posted}");
}

#[test]
fn suppressed_operations_with_and_without_cache_do_not_enter_the_readback_plan() {
    for cached in [false, true] {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut c = client_with_face(dir.path(), KLARTEXT, Some(PICOMAX));
        let baseline = c.ok("get_readback", json!({}));
        assert_eq!(baseline["verdict"], json!("partial"), "{baseline}");
        let name = "SuppressedFace";
        c.ok("add_operation", json!({
            "kind": "Face", "name": name, "tool": "EM-0400-2FL", "params": { "stepover": 1.0 }
        }));
        if cached {
            let generated = c.ok("generate", json!({ "name": name }));
            assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
        }
        let job = dir.path().join("saved.camproj");
        c.ok("save_project", json!({ "path": job }));
        let mut doc: Value = serde_json::from_slice(&std::fs::read(&job).expect("saved job")).expect("project JSON");
        let op = doc["entities"].as_array_mut().expect("entities").iter_mut()
            .find(|e| e["name"] == name).expect("saved operation");
        let data = &mut op["operation"];
        assert_eq!(!data["cache"].is_null() || !data["cache_gz"].is_null(), cached);
        data["suppressed"] = json!(true);
        std::fs::write(&job, serde_json::to_vec(&doc).expect("project JSON")).expect("suppress operation");
        let mut reopened = Client::new();
        reopened.ok("open_project", json!({ "path": job }));
        let posted = reopened.ok("post", json!({ "output": dir.path().join("posted.h") }));
        assert_eq!(posted["ops"], json!(1), "{posted}");
        assert_eq!(posted["readback"], baseline, "cached={cached}: {posted}");
        assert_eq!(reopened.ok("get_readback", json!({})), baseline, "cached={cached}");
    }
}

fn message_of(rb: &Value, rule: &str) -> Option<String> {
    rb["findings"].as_array()?.iter().find(|f| f["rule"] == json!(rule)).and_then(|f| f["message"].as_str()).map(str::to_owned)
}

// #7029: a skipped rule says why. The job below has stock, so the stock row must not say "no stock".
#[test]
fn a_skipped_stock_check_says_the_stock_is_defined_but_not_given() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut c = client_with_face(dir.path(), KLARTEXT, Some(PICOMAX));
    let out = dir.path().join("job.h");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_eq!(rb["verdict"], json!("partial"), "{rb}");
    assert_eq!(
        message_of(rb, "rapid-in-stock").as_deref(),
        Some("stock check skipped: the setup defines stock, but the read-back is not given it; the stock is not the cause"),
        "{rb}"
    );
    // The Picomax file states a travel on X, Y and Z.
    assert_eq!(
        message_of(rb, "travel-limits").as_deref(),
        Some("travel check skipped: the machine states travel, but the read-back is not given it; the machine is not the cause"),
        "{rb}"
    );
    assert_eq!(c.ok("get_readback", json!({})), *rb);
}

// #7029: a machine that states no travel says that, not the words of the rule. The Picomax file
// without its three `travel` objects is the same machine with no limits.
#[test]
fn a_skipped_travel_check_says_the_machine_has_no_limits() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/fehlmann-picomax55.mch");
    let text = std::fs::read_to_string(file).expect("the Picomax file");
    let mut bare = String::new();
    for line in text.lines() {
        match line.find("\"travel\": {") {
            Some(at) => {
                let end = line[at..].find('}').expect("a closed travel object") + at + 1;
                bare.push_str(&line[..at]);
                bare.push_str(line[end..].trim_start_matches(','));
            }
            None => bare.push_str(line),
        }
        bare.push('\n');
    }
    assert!(!bare.contains("\"travel\""), "all travel objects are gone");
    let path = dir.path().join("picomax-no-travel.mch");
    std::fs::write(&path, bare).expect("write the file");
    let mut c = client_with_face(dir.path(), KLARTEXT, None);
    c.ok("load_machine", json!({ "path": path.display().to_string() }));
    c.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "rpm": 6000.0 } }));
    c.ok("generate", json!({}));
    let out = dir.path().join("job.h");
    let posted = c.ok("post", json!({ "output": out.display().to_string() }));
    let rb = &posted["readback"];
    assert_eq!(
        message_of(rb, "travel-limits").as_deref(),
        Some("travel check skipped: the machine has no limits (no axis states a travel)"),
        "{rb}"
    );
}
