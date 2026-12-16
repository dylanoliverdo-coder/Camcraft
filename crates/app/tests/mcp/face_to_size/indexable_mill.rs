//! #6543: an MCP job creates an indexable face mill from a library body
//! and insert and faces a plate with it; a lead angle the insert cannot
//! give, a bad seat count, a wrong insert and an unknown body are refused
//! by name and leave the document as it was; one undo removes the mill.
//!
//! Provenance: our own fixture over plain facing practice; no vendor
//! material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs).

use serde_json::{Value, json};

const BODY: &str = "builtin:body:face-mill-50-se1204";
const INSERT: &str = "builtin:insert:SEHT120408";

use super::Client;

fn tools(c: &mut Client) -> Vec<Value> {
    c.ok("get_job", json!({}))["tools"].as_array().cloned().unwrap_or_default()
}

fn tool(c: &mut Client, name: &str) -> Value {
    tools(c).into_iter().find(|t| t["name"] == json!(name)).unwrap_or_else(|| panic!("no tool {name}"))
}

fn mill(tool: &str) -> Value {
    json!({ "tool": tool, "body": BODY, "insert": INSERT })
}

#[test]
fn an_mcp_job_creates_a_face_mill_and_faces_a_plate() {
    let mut c = Client::new();
    let made = c.ok("create_indexable_mill", mill("FM50"));
    assert_eq!(made["seats"], json!(5), "the body's own seat count: {made}");
    let t = tool(&mut c, "FM50");
    assert_eq!(t["definition"]["indexable"]["lead_angle_deg"], json!(45.0), "{t}");

    let job = json!({
        "stock": { "dx": 80.0, "dy": 60.0, "dz": 20.0 },
        "top_z": 0.0, "final_z": -1.5, "stepdown": 0.5, "stepover": 30.0,
        "tool": "FM50", "feed": 900.0, "plunge_feed": 250.0,
    });
    c.ok("face_to_size", job);
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");

    // The assembly view judges the same stack the tool was derived from.
    let asm = c.ok("get_tool_assembly", json!({ "tool": "FM50" }));
    assert_eq!(asm["nodes"][0]["component"], json!(BODY), "{asm}");

    // Undo the generate and the face, then the mill: nothing of it stays.
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert!(tools(&mut c).iter().all(|t| t["name"] != json!("FM50")), "one undo removes the mill");
}

#[test]
fn a_90_degree_shoulder_mill_takes_an_explicit_90_and_matches_the_default() {
    let mut c = Client::new();
    let shoulder = json!({ "body": "builtin:body:square-shoulder-25-apmt1135", "insert": "builtin:insert:APMT113508" });
    let mut plain = shoulder.clone();
    plain["tool"] = json!("SH");
    c.ok("create_indexable_mill", plain);
    let mut explicit = shoulder;
    explicit["tool"] = json!("SH90");
    explicit["lead_angle_deg"] = json!(90.0);
    c.ok("create_indexable_mill", explicit);
    let (a, b) = (tool(&mut c, "SH"), tool(&mut c, "SH90"));
    assert_eq!(a["definition"]["indexable"]["lead_angle_deg"], json!(90.0), "{a}");
    assert_eq!(a["definition"]["indexable"], b["definition"]["indexable"], "explicit 90 equals the body's own");
    assert_eq!(a["definition"]["diameter"], b["definition"]["diameter"]);
}

#[test]
fn a_lead_angle_is_stored_and_changes_the_cutting_diameter() {
    let mut c = Client::new();
    let mut a = mill("FM60");
    a["lead_angle_deg"] = json!(60.0);
    c.ok("create_indexable_mill", a);
    let t60 = tool(&mut c, "FM60");
    c.ok("create_indexable_mill", mill("FM45"));
    let t45 = tool(&mut c, "FM45");
    assert_eq!(t60["definition"]["indexable"]["lead_angle_deg"], json!(60.0), "{t60}");
    assert_eq!(t45["definition"]["indexable"]["lead_angle_deg"], json!(45.0), "{t45}");
    let d = |t: &Value| t["definition"]["diameter"].as_f64().expect("diameter");
    assert!(d(&t45) > d(&t60), "45 reaches wider than 60: {} {}", d(&t45), d(&t60));
}

#[test]
fn hostile_requests_are_refused_by_name_and_change_nothing() {
    let mut c = Client::new();
    let before = tools(&mut c).len();
    for bad in [json!(0.0), json!(-5.0), json!(90.5), json!(1e300), json!("45"), json!(true)] {
        let mut a = mill("X");
        a["lead_angle_deg"] = bad.clone();
        let msg = c.refused("create_indexable_mill", a);
        assert!(msg.contains("lead_angle_deg"), "{bad}: {msg}");
    }
    // A round insert has no lead angle.
    let msg = c.refused(
        "create_indexable_mill",
        json!({ "tool": "R", "body": "builtin:body:round-insert-32-rpmt1204", "insert": "builtin:insert:RPMT1204M0-AL", "lead_angle_deg": 45.0 }),
    );
    assert!(msg.contains("round insert has no lead angle"), "{msg}");
    // A square insert at 90 degrees: 90 + 90 = 180, no end edge clearance.
    let msg = c.refused("create_indexable_mill", json!({ "tool": "S", "body": BODY, "insert": INSERT, "lead_angle_deg": 90.0 }));
    assert!(msg.contains("180 or more"), "{msg}");
    // Bad seat counts, wrong insert, unknown body, empty name.
    for seats in [json!(0), json!(-1), json!(33), json!(2.5), json!("4")] {
        let mut a = mill("X");
        a["seats"] = seats.clone();
        let msg = c.refused("create_indexable_mill", a);
        assert!(msg.contains("seats"), "{seats}: {msg}");
    }
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": BODY, "insert": "builtin:insert:APMT113508" }));
    assert!(msg.contains("does not fit"), "{msg}");
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": "no-such-body", "insert": INSERT }));
    assert!(msg.contains("no-such-body"), "{msg}");
    let msg = c.refused("create_indexable_mill", json!({ "tool": "X", "body": INSERT, "insert": INSERT }));
    assert!(msg.contains("no indexable cutter body facts"), "{msg}");
    assert_eq!(tools(&mut c).len(), before, "a refusal changes nothing");
    // A duplicate name is refused too.
    c.ok("create_indexable_mill", mill("FM"));
    let msg = c.refused("create_indexable_mill", mill("FM"));
    assert!(!msg.is_empty());
    assert_eq!(tools(&mut c).len(), before + 1);
}
