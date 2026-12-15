//! #4590: the sheet job report read from the document. An operation row
//! has the exact cut and rapid lengths, motion time, pierces, pierce
//! delays and cycle time of its path (a hand-built path, and the
//! recorded plasma golden, whose own pierce delay wins). Over MCP, a
//! generated waterjet profile reports its two pierces at the stated
//! pierce time, in JSON, CSV and HTML, the same each time; a bad setup
//! or format is refused by name. A stale path is marked stale until it
//! is generated again; a suppressed operation is left out, as the post
//! leaves it out (#110).
//! Part of the `mcp` suite (AGENTS.md "New tests join a directory
//! suite"); its Gate map names app::sheet_report,
//! app::mcp::sheet_report_tools and app::tool_list.
//! Provenance: our own tests; the holed plate and the waterjet machine
//! follow mcp_waterjet.rs.

use super::pocket_support;

use camcraft_app::cl::text::from_text;
use camcraft_app::cl::{MoveKind, PathBuilder};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::mcp::Server;
use camcraft_app::sheet_report::{op_row, Format};
use camcraft_app::tool_list::RAPID_MM_S;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const PLASMA: &str = include_str!("../golden/plasma_plate_with_holes.cl");

const WATERJET: &str = r#"{"general":{"model":"Waterjet test","kind":"waterjet"},"kinematics":{"default":{"parts":[{"name":"X","type":"linear","travel":{"min":-100,"max":360}},{"name":"Y","type":"linear","travel":{"min":-150,"max":150}},{"name":"Z","type":"linear","travel":{"min":-20,"max":60}},{"name":"nozzle","type":"head"}]}},"controller":{"synced_configuration":{"parts":{"X":{"coordinate":0,"max_normal_speed":1000},"Y":{"coordinate":1,"max_normal_speed":700},"Z":{"coordinate":2,"max_normal_speed":500}}}}}"#;

#[test]
fn an_operation_row_has_the_exact_lengths_times_and_pierces_of_its_path() {
    let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 0.0), None); // 5 mm rapid
    b.push(MoveKind::Feed, Point3::new(100.0, 0.0, 0.0), Some(1000.0)); // 100 mm, 6 s
    b.push(MoveKind::Rapid, Point3::new(100.0, 0.0, 5.0), None); // 5 mm
    b.push(MoveKind::Rapid, Point3::new(100.0, 40.0, 5.0), None); // 40 mm
    b.push(MoveKind::Rapid, Point3::new(100.0, 40.0, 0.0), None); // 5 mm
    b.push(MoveKind::Feed, Point3::new(130.0, 40.0, 0.0), Some(600.0)); // 30 mm, 3 s
    let path = b.finish();
    let row = op_row("Cut1", "Waterjet Profile", "Nozzle", Some(&path), 1.5);
    assert!(row.generated);
    assert_eq!(row.pierces, 2);
    assert!((row.cut_mm - 130.0).abs() < 1e-9, "{}", row.cut_mm);
    assert!((row.rapid_mm - 55.0).abs() < 1e-9, "{}", row.rapid_mm);
    let motion = 9.0 + 55.0 / RAPID_MM_S;
    assert!((row.motion_s - motion).abs() < 1e-9, "{} vs {motion}", row.motion_s);
    assert!((row.delay_s() - 3.0).abs() < 1e-12, "two pierces of 1.5 s");
    assert!((row.cycle_s() - (motion + 3.0)).abs() < 1e-9);
    let none = op_row("Cut2", "Waterjet Profile", "Nozzle", None, 1.5);
    assert!(!none.generated && none.pierces == 0 && none.cycle_s() == 0.0, "no path, all zero: {none:?}");
}

#[test]
fn the_recorded_plasma_path_reports_five_pierces_at_its_own_pierce_delay() {
    let path = from_text(PLASMA).expect("the plasma golden reads");
    let row = op_row("Plasma1", "Plasma Profile", "Torch", Some(&path), 9.0);
    assert_eq!(row.pierces, 5, "five torch spans");
    assert_eq!(row.pierce_s, 0.5, "the record's DELAY500 wins over the stated 9 s");
    assert!((row.delay_s() - 2.5).abs() < 1e-12);
    assert!(row.cut_mm > 0.0 && row.rapid_mm > 0.0 && row.motion_s > 0.0, "{row:?}");
}

#[test]
fn the_file_format_follows_the_extension() {
    assert_eq!(Format::of_path(Path::new("job.html")), Format::Html);
    assert_eq!(Format::of_path(Path::new("job.JSON")), Format::Json);
    assert_eq!(Format::of_path(Path::new("job.csv")), Format::Csv);
    assert_eq!(Format::of_path(Path::new("job")), Format::Csv, "no extension: CSV");
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let reply = self
            .server
            .handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } }))
            .expect("a request gets a response");
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let err = result["isError"] == json!(true);
        (err, if err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }
}

fn tmp_dir(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("camcraft-sheet-report-4590-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("temp directory");
    path
}

/// A 40 x 40 x 5 mm plate with a 10 x 10 mm through hole.
fn holed_plate() -> Mesh {
    let ring = |h: f64, z: f64| [Point3::new(-h, -h, z), Point3::new(h, -h, z), Point3::new(h, h, z), Point3::new(-h, h, z)];
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let mut facets = Vec::new();
    for (z, up) in [(5.0, true), (0.0, false)] {
        let (outer, inner) = (ring(20.0, z), ring(5.0, z));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if up { quad(outer[i], outer[j], inner[j], inner[i]) } else { quad(outer[i], inner[i], inner[j], outer[j]) });
        }
    }
    for (radius, outward) in [(20.0, true), (5.0, false)] {
        let (lo, hi) = (ring(radius, 0.0), ring(radius, 5.0));
        for i in 0..4 {
            let j = (i + 1) % 4;
            facets.extend(if outward { quad(lo[i], lo[j], hi[j], hi[i]) } else { quad(lo[i], hi[i], hi[j], lo[j]) });
        }
    }
    Mesh::from_facets(facets)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("a number: {v}"))
}

/// A client with the waterjet machine, the nozzle, the plate and the
/// waterjet profile Jet1 (2.5 s pierce time), not generated yet.
fn waterjet_client(dir: &Path) -> Client {
    let mch = dir.join("wj.mch");
    std::fs::write(&mch, WATERJET).expect("write mch");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&holed_plate(), &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("load_machine", json!({ "path": mch }));
    c.ok("add_tool", json!({ "catalog": "PT-KERF-150", "name": "T0" }));
    let mut def = c.ok("get_job", json!({}))["tools"][0]["definition"].clone();
    def["kind"] = json!("waterjet");
    def["diameter"] = json!(0.8);
    c.ok("add_tool", json!({ "name": "Nozzle", "definition": def }));
    c.ok("import_model", json!({ "path": stl, "name": "plate" }));
    c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet1", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0, "pierce_time": 2.5 }
    }));
    c
}

#[test]
fn a_generated_waterjet_profile_reports_its_pierces_and_delays_over_mcp() {
    let dir = tmp_dir("generated");
    let mut c = waterjet_client(&dir);
    // Before the generate: the row is listed, all zero.
    let before = c.ok("get_sheet_report", json!({}));
    assert_eq!(before["operations"][0]["generated"], json!(false), "{before}");
    assert_eq!(before["totals"]["pierces"], json!(0), "{before}");
    let generated = c.ok("generate", json!({ "name": "Jet1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");

    let report = c.ok("get_sheet_report", json!({}));
    let op = &report["operations"][0];
    assert_eq!(op["name"], json!("Jet1"), "{report}");
    assert_eq!(op["kind"], json!("Waterjet Profile"));
    assert_eq!(op["generated"], json!(true));
    assert_eq!(op["stale"], json!(false), "a fresh path: {report}");
    assert_eq!(op["pierces"], json!(2), "the hole and the outline: {report}");
    assert_eq!(num(&op["pierce_s"]), 2.5);
    assert_eq!(num(&op["delay_s"]), 5.0);
    assert!(num(&op["cut_mm"]) > 4.0 * 40.0, "at least the outline: {op}");
    assert!((num(&op["cycle_s"]) - num(&op["motion_s"]) - 5.0).abs() <= 0.11, "cycle = motion + delays: {op}");
    assert_eq!(report["totals"]["pierces"], json!(2));
    assert_eq!(report["nest"], Value::Null, "the document holds no nest");
    assert_eq!(c.ok("get_sheet_report", json!({})), report, "the same report twice");

    let csv = c.ok("get_sheet_report", json!({ "format": "csv" }));
    assert_eq!(csv["format"], json!("csv"));
    let text = csv["text"].as_str().expect("csv text");
    assert!(text.starts_with("Field,Value\r\n"), "{text}");
    assert!(text.contains("\r\nPierces,2\r\n"), "{text}");
    assert!(text.contains("\r\nJet1,Waterjet Profile,Nozzle,yes,2,"), "{text}");
    let html = c.ok("get_sheet_report", json!({ "format": "html" }));
    assert!(html["text"].as_str().is_some_and(|t| t.starts_with("<!doctype html>") && t.contains("<td>Jet1</td>")), "{html}");

    let (err, why) = c.call("get_sheet_report", json!({ "setup": "Nope" }));
    assert!(err && why.as_str().is_some_and(|w| w.contains("no setup named 'Nope'")), "{why}");
    let (err, why) = c.call("get_sheet_report", json!({ "format": "pdf" }));
    assert!(err && why.as_str().is_some_and(|w| w.contains("\"format\" is \"json\", \"csv\" or \"html\"")), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_path_is_marked_stale_until_it_is_generated_again() {
    let dir = tmp_dir("stale");
    let mut c = waterjet_client(&dir);
    c.ok("generate", json!({ "name": "Jet1" }));
    let fresh = c.ok("get_sheet_report", json!({}));
    c.ok("edit_operation", json!({ "name": "Jet1", "params": { "feed": 1000.0 } }));
    let report = c.ok("get_sheet_report", json!({}));
    let op = &report["operations"][0];
    assert_eq!(op["generated"], json!(true), "the old path is still on record: {report}");
    assert_eq!(op["stale"], json!(true), "but it is marked stale: {report}");
    assert_eq!(op["motion_s"], fresh["operations"][0]["motion_s"], "its numbers are the old path's");
    assert_eq!(report["totals"]["pierces"], json!(2), "still counted, as the tool list counts it");
    let csv = c.ok("get_sheet_report", json!({ "format": "csv" }));
    let text = csv["text"].as_str().expect("csv text");
    assert!(text.contains("\r\nStale paths,Jet1\r\n") && text.contains("\r\nJet1,Waterjet Profile,Nozzle,stale,2,"), "{text}");
    c.ok("generate", json!({ "name": "Jet1" }));
    let again = c.ok("get_sheet_report", json!({}));
    assert_eq!(again["operations"][0]["stale"], json!(false), "generated again: current: {again}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sets `suppressed` on the operation entity named `name` of a project file.
fn suppress_in_file(path: &Path, name: &str) {
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("saved")).expect("project json");
    fn walk(v: &mut Value, name: &str) -> bool {
        match v {
            Value::Object(m) if m.get("name") == Some(&json!(name)) && m.get("operation").is_some_and(Value::is_object) => {
                m["operation"]["suppressed"] = json!(true);
                true
            }
            Value::Object(m) => m.values_mut().any(|c| walk(c, name)),
            Value::Array(a) => a.iter_mut().any(|c| walk(c, name)),
            _ => false,
        }
    }
    assert!(walk(&mut doc, name), "an operation entity named {name}");
    std::fs::write(path, serde_json::to_string_pretty(&doc).expect("json")).expect("write project");
}

#[test]
fn a_suppressed_operation_is_left_out_of_the_report_as_the_post_leaves_it_out() {
    let dir = tmp_dir("suppressed");
    let mut c = waterjet_client(&dir);
    c.ok("add_operation", json!({
        "kind": "Waterjet Profile", "name": "Jet2", "tool": "Nozzle", "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "feed": 250.0, "pierce_time": 2.5 }
    }));
    c.ok("generate", json!({}));
    let both = c.ok("get_sheet_report", json!({}));
    assert_eq!(both["totals"]["pierces"], json!(4), "two profiles, two pierces each: {both}");
    let path = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    suppress_in_file(&path, "Jet2");
    let mut d = Client { server: Server::new(), next: 1 };
    d.ok("open_project", json!({ "path": path.display().to_string() }));
    let report = d.ok("get_sheet_report", json!({}));
    let names: Vec<&Value> = report["operations"].as_array().expect("rows").iter().map(|o| &o["name"]).collect();
    assert_eq!(names, [&json!("Jet1")], "Jet2 is not in the program: {report}");
    assert_eq!(report["totals"]["pierces"], json!(2), "{report}");
    assert_eq!(report["totals"]["cycle_s"], both["operations"][0]["cycle_s"], "only Jet1's time: {report}");
    let _ = std::fs::remove_dir_all(&dir);
}
