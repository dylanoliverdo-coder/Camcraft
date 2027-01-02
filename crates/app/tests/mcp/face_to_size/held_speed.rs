//! #9636 with #7569: an edit whose speed the machine holds is judged on the tool that lands. The
//! stored `Unknown` row follows an edit of the running numbers (#2015), so the feed of a face to
//! size without a given feed is that of the new row. F560 at the held 10000 rpm is 0.028 mm a
//! tooth, and the table has 0.025 for a 3 mm carbide mill in aluminium. Posted with Fanuc.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::commands (ChangeTool), app::open_feeds.

use serde_json::{json, Value};

use super::Client;

const REFUSED: &str = "F runs 560 at the held 10000 rpm";

fn row(material: &str, rpm: f64, feed: f64) -> Value {
    json!({ "material": material, "rpm": rpm, "feed": feed })
}

/// An `Unknown` row that is stored: it has a stepdown of its own.
fn stored(rpm: f64) -> Value {
    let mut row = row("unknown", rpm, 400.0);
    row["stepdown"] = json!(1.0);
    row
}

fn mill(rpm: f64, rows: Value) -> Value {
    json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0, "width": 0.0,
        "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0, "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum",
        "rpm": rpm, "feed": 400.0, "tool_material": "carbide", "flutes": 2, "cutting_data": rows
    })
}

/// A face to size without a given feed in aluminium, on a machine that holds 10000 rpm.
fn job(rpm: f64, rows: Value) -> Client {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    c.ok("add_setup", json!({ "name": "ONE" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("set_stock_material", json!({ "material": "aluminium_6061" }));
    c.ok("add_tool", json!({ "name": "T", "definition": mill(rpm, rows) }));
    face(&mut c, "F", json!({}));
    c
}

fn face(c: &mut Client, name: &str, given: Value) {
    let mut job = json!({ "name": name, "tool": "T", "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 2.0, "plunge_feed": 10.0 });
    job.as_object_mut().expect("job").extend(given.as_object().expect("feeds").clone());
    c.ok("face_to_size", job);
}

/// The S and F words that are posted, or the refusal of the post.
fn posted(c: &mut Client) -> String {
    c.ok("generate", json!({}));
    let dir = super::tmp_dir("held");
    let out = dir.join("held.nc");
    let (refused, why) = c.call("post", json!({ "output": out.display().to_string(), "post": "Fanuc" }));
    let nc = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    if refused {
        return format!("no program: {why}");
    }
    let mut words: Vec<&str> = Vec::new();
    for w in nc.split_whitespace() {
        let word = w.strip_prefix(['S', 'F']).is_some_and(|n| n.trim_end_matches('.').parse::<f64>().is_ok());
        if word && !words.contains(&w) {
            words.push(w);
        }
    }
    words.join(" ")
}

/// The refusal of the edit, or what it posts.
fn edit(c: &mut Client, patch: Value) -> String {
    let (refused, why) = c.call("edit_tool", json!({ "name": "T", "patch": patch }));
    if refused { why.to_string() } else { format!("taken, and it posts {}", posted(c)) }
}

/// The rows of a tool, and the patch of an edit to S12000 F560.
fn edits() -> [(&'static str, f64, Value, Value); 5] {
    let steel = row("mild_steel", 2000.0, 150.0);
    let numbers = json!({ "rpm": 12_000.0, "feed": 560.0 });
    let echoed = |rpm: f64| json!({ "rpm": 12_000.0, "feed": 560.0, "cutting_data": [row("unknown", rpm, 400.0), steel] });
    [
        ("a stored row, the speed as it was", 12_000.0, json!([stored(12_000.0), steel]), numbers.clone()),
        ("a stored row, a higher speed", 8000.0, json!([stored(8000.0), steel]), numbers),
        ("the row that the editor shows, the speed as it was", 12_000.0, json!([steel]), echoed(12_000.0)),
        ("the row that the editor shows, a higher speed", 8000.0, json!([steel]), echoed(8000.0)),
        // #890: an edit of the table alone. The row of the material is in force.
        ("a new row for the material", 8000.0, json!([steel]), json!({ "cutting_data": [steel, row("aluminium_6061", 12_000.0, 560.0)] })),
    ]
}

#[test]
fn a_held_speed_is_judged_with_the_row_that_lands() {
    let mut wrong = Vec::new();
    for (what, rpm, rows, patch) in edits() {
        let said = edit(&mut job(rpm, rows.clone()), patch.clone());
        if !said.contains(REFUSED) {
            wrong.push(format!("{what}: {said}"));
        }
        // A feed inside the limit goes in, and it is posted.
        let mut lower = patch;
        if lower["feed"].is_null() {
            lower["cutting_data"][1]["feed"] = json!(450.0);
        } else {
            lower["feed"] = json!(450.0);
        }
        let said = edit(&mut job(rpm, rows), lower);
        if said != "taken, and it posts S10000 F10. F450." {
            wrong.push(format!("{what}, F450: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The table has one row, the stored `Unknown` one, of S8000 F300. An edit to F900 is 0.045 mm a
/// tooth at the held speed. A given F900 is refused there too.
#[test]
fn a_table_with_only_a_stored_row_is_judged_with_that_row_as_it_lands() {
    let mut wrong = Vec::new();
    for (given, feed, over) in [(json!({}), 900.0, Some("0.0450")), (json!({}), 560.0, Some("0.0280")), (json!({}), 450.0, None), (json!({ "feed": 900.0 }), 900.0, Some("0.0450"))] {
        let mut row = stored(8000.0);
        row["feed"] = json!(300.0);
        let mut c = job(8000.0, json!([row]));
        c.ok("edit_tool", json!({ "name": "T", "patch": { "feed": 300.0 } }));
        if !given["feed"].is_null() {
            c.ok("edit_operation", json!({ "name": "F", "params": given }));
        }
        let said = edit(&mut c, json!({ "rpm": 12_000.0, "feed": feed }));
        let right = match over {
            Some(chip) => said.contains(&format!("F runs {feed} at the held 10000 rpm")) && said.contains(chip) && said.contains("0.0250"),
            None => said == "taken, and it posts S10000 F10. F450.",
        };
        if !right {
            wrong.push(format!("given {given}, F{feed}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Another row of the tool is held, and this edit lowers the speed of F to 9000: main judged F then
/// too, by the number that stood in its row. It still is: F560 is 0.031 mm a tooth there.
#[test]
fn an_edit_that_main_judged_is_judged() {
    let steel = row("mild_steel", 12_000.0, 60.0);
    let mut c = job(12_000.0, json!([stored(12_000.0), steel]));
    c.ok("add_setup", json!({ "name": "STEEL" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("set_stock_material", json!({ "material": "mild_steel" }));
    face(&mut c, "G", json!({ "feed": 50.0 }));
    let said = edit(&mut c, json!({ "rpm": 9000.0, "feed": 560.0 }));
    assert!(said.contains("F runs ") && said.contains(" at the held 9000 rpm"), "{said}");
}

/// The doors that hold no speed judge the numbers that they land, as they are stated: a row that
/// comes in force with a material, and an import. The post refuses S12000 then, by the machine.
#[test]
fn a_door_that_holds_no_speed_has_no_program() {
    let steel = row("mild_steel", 2000.0, 150.0);
    let rows = json!([stored(8000.0), steel, row("brass", 12_000.0, 560.0)]);
    let no_program = |c: &mut Client, what: &str| {
        let said = posted(c);
        assert!(said.contains("no program") && said.contains("12000") && said.contains("10000"), "{what}: {said}");
    };
    let mut c = job(8000.0, rows.clone());
    c.ok("set_stock_material", json!({ "material": "brass" }));
    no_program(&mut c, "the stock is brass");
    let mut c = job(8000.0, rows.clone());
    c.ok("set_stock_material", json!({ "material": null }));
    c.ok("set_work_material", json!({ "material": "brass" }));
    no_program(&mut c, "the document is brass");
    for mode in ["update", "replace"] {
        let dir = super::tmp_dir("held-lib");
        let at = dir.join("lib.camtools").display().to_string();
        let mut other = Client::new();
        let mut fast = mill(12_000.0, json!([stored(12_000.0), steel]));
        (fast["feed"], fast["cutting_data"][0]["feed"]) = (json!(560.0), json!(560.0));
        other.ok("add_tool", json!({ "name": "T", "definition": fast }));
        other.ok("export_tool_library", json!({ "path": at }));
        let mut c = job(8000.0, json!([stored(8000.0), steel]));
        c.ok("import_tool_library", json!({ "path": at, "mode": mode }));
        no_program(&mut c, mode);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A suggestion is worked out at the speed of the machine, and lands in the row that is in force.
#[test]
fn a_suggestion_is_inside_the_limit_at_the_held_speed() {
    let mut c = job(8000.0, json!([stored(8000.0), row("mild_steel", 2000.0, 150.0)]));
    c.ok("apply_cutting_data", json!({ "operation": "F" }));
    let said = posted(&mut c);
    let word = |of: char| said.split(' ').filter_map(|w| w.strip_prefix(of)?.trim_end_matches('.').parse::<f64>().ok()).fold(0.0, f64::max);
    assert!(word('S') <= 10_000.0 && word('F') > 10.0 && word('F') / (2.0 * word('S')) <= 0.025 + 1e-9, "{said}");
}

/// #9884: a new Contour runs F400 and stores F1200. The edit of its tool is judged at the stored feed, as
/// before the mark: the tool has more operations than this one. A given feed is judged as it stands.
#[test]
fn a_new_operation_is_judged_at_its_stored_feed() {
    let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    for (given, says) in [(json!({}), Some("K has the stored feed 1200 at the held 10000 rpm")), (json!({ "feed": 600.0 }), Some("K runs 600 at the held 10000 rpm")), (json!({ "feed": 400.0 }), None)] {
        let mut c = job(8000.0, json!([]));
        c.ok("delete_operation", json!({ "name": "F" }));
        let mut params = json!({ "top_z": depth(0.0), "bottom_z": depth(-1.0) });
        params.as_object_mut().expect("fields").extend(given.as_object().expect("feeds").clone());
        c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "T", "source": "stock", "name": "K", "params": params }));
        let said = edit(&mut c, json!({ "rpm": 12_000.0 }));
        assert_eq!(says.is_none(), !said.contains("at the held 10000 rpm. The chip load"), "{given}: {said}");
        assert!(says.is_none_or(|s| said.contains(s)), "{given}: {said}");
    }
}

/// A Face is judged as it runs (#9636). A plunge feed over the limit that the user gave keeps the refusal
/// that the stored feed had.
#[test]
fn a_given_plunge_feed_of_a_face_keeps_the_refusal() {
    let depth = |v: f64| json!({ "reference": "top_of_stock", "offset": v });
    let alu = |rpm: f64| json!([row("unknown", 8000.0, 400.0), row("aluminium_6061", rpm, 300.0)]);
    // The last one stores F300, the number of its row: the edit went in before the marks, and does now.
    for (plunge, rows, patch, refused) in [
        (900.0, json!([]), json!({ "rpm": 12_000.0 }), true),
        (300.0, json!([]), json!({ "rpm": 12_000.0 }), false),
        (900.0, alu(8000.0), json!({ "cutting_data": alu(12_000.0) }), false),
    ] {
        let mut c = job(8000.0, rows);
        c.ok("delete_operation", json!({ "name": "F" }));
        c.ok("add_operation", json!({ "kind": "Face", "tool": "T", "source": "stock", "name": "K", "params": { "cut_z": depth(-1.0), "plunge_feed": plunge } }));
        let said = edit(&mut c, patch);
        assert_eq!(said.contains("K plunges at 900 at the held 10000 rpm"), refused, "F{plunge}: {said}");
    }
}

/// An edit that lowers the feed of the tool too is judged on the tool that lands: the plunge feed is the one
/// over the limit then, and the line says so.
#[test]
fn the_refusal_names_the_plunge_feed_of_the_tool_that_lands() {
    let mut c = job(8000.0, json!([]));
    c.ok("delete_operation", json!({ "name": "F" }));
    c.ok("edit_tool", json!({ "name": "T", "patch": { "feed": 1000.0 } }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "T", "source": "stock", "name": "K", "params": { "cut_z": { "reference": "top_of_stock", "offset": -1.0 }, "plunge_feed": 900.0 } }));
    let said = edit(&mut c, json!({ "rpm": 12_000.0, "feed": 400.0 }));
    assert!(said.contains("K plunges at 900 at the held 10000 rpm"), "{said}");
}
