//! #9464, #9469: the rows of a PathPilot tool table that the format cannot
//! state whole, through `import_tool_library` to the posted program. A tap
//! row lands with its pitch not set, and no operation and no post takes it
//! until the user states the pitch. A spot drill row lands as a spot drill,
//! and the answer names a point angle that is a guess.
//! Provenance: our own tests over made-up tables of the documented PathPilot
//! columns; the cone depth is plain trigonometry.

use crate::{tmp_dir, write_bored_disc_stl, Client};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const HEAD: &str = "Mill Tool Table,2026-01-01 00:00:00 - v1,This must be the first row - do not edit\n\
Tool number,Description,Z offset,Diameter,Z offset wear,Diameter wear,Max RPM\n";

fn table(dir: &Path, name: &str, rows: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("{HEAD}{rows}")).expect("write the table");
    path
}

fn import(c: &mut Client, path: &Path, mode: &str) -> Value {
    c.ok("import_tool_library", json!({ "path": path.display().to_string(), "format": "pathpilot", "units": "mm", "mode": mode }))
}

fn client() -> Client {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c
}

fn definition(c: &mut Client, name: &str) -> Value {
    let job = c.ok("get_job", json!({}));
    let tools = job["tools"].as_array().expect("tools");
    tools.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no '{name}': {job}"))["definition"].clone()
}

fn notes(answer: &Value) -> Vec<String> {
    answer["notes"].as_array().expect("notes").iter().map(|n| n.as_str().expect("a note").to_owned()).collect()
}

/// The disc with its 6 mm blind bore (floor Z4, mouth Z10) in a block.
fn disc(c: &mut Client, dir: &Path) {
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 10.0 } }));
}

fn hole_op(c: &mut Client, name: &str, tool: &str, params: Value) {
    c.ok("add_operation", json!({ "kind": "drill", "tool": tool, "source": "disc", "name": name }));
    c.ok("detect_holes", json!({ "name": name }));
    c.ok("edit_operation", json!({ "name": name, "params": params }));
}

const TAP_ROWS: &str = "1,5.8 mm drill,0.0,5.8,0.0,0.0,0.0\n2,M7 tap,0.0,7.0,0.0,0.0,0.0\n";

#[test]
fn a_tap_row_lands_with_its_pitch_not_set_beside_the_other_tools() {
    let dir = tmp_dir("pathpilot-tap");
    // The table of the issue.
    let csv = table(&dir, "tap.csv", "1,5 mm drill,0.0,5.0,0.0,0.0,0.0\n2,M4 tap,0.0,4.0,0.0,0.0,0.0\n");
    let mut c = client();
    let answer = import(&mut c, &csv, "add");
    assert_eq!(answer["added"], json!(["5 mm drill", "M4 tap"]), "{answer}");
    let said = notes(&answer);
    assert_eq!(said.len(), 1, "only the tap has a note: {said:?}");
    assert!(said[0].contains("'M4 tap'") && said[0].contains("pitch"), "{said:?}");
    assert!(answer["summary"].as_str().is_some_and(|s| s.contains(&said[0])), "the status line says it too: {answer}");
    let tap = definition(&mut c, "M4 tap");
    assert_eq!((tap["kind"].clone(), tap["pitch"].clone()), (json!("tap"), json!(0.0)), "{tap}");

    // Save and open keep the tap as it is, held by name; undo and redo too.
    let file = dir.join("tap.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut back = client();
    let opened = back.ok("open_project", json!({ "path": file.display().to_string() })).to_string();
    assert!(opened.contains("M4 tap") && opened.contains("held"), "{opened}");
    assert_eq!(definition(&mut back, "M4 tap"), tap);
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["tools"], json!([]), "one undo takes the import back");
    c.ok("redo", json!({}));
    assert_eq!(definition(&mut c, "M4 tap"), tap);

    // An edit of another number does not make up a pitch.
    let why = c.refused("edit_tool", json!({ "name": "M4 tap", "patch": { "rpm": 500.0 } }));
    assert!(why.contains("M4 tap") && why.contains("pitch"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_operation_and_no_post_takes_a_tap_until_its_pitch_is_stated() {
    let dir = tmp_dir("pathpilot-tap-post");
    let csv = table(&dir, "tap.csv", TAP_ROWS);
    let nc = dir.join("tap.nc");
    let post = json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" });
    let mut c = client();
    disc(&mut c, &dir);
    import(&mut c, &csv, "add");
    hole_op(&mut c, "D1", "5.8 mm drill", json!({ "bottom_z": 4.0 }));
    c.ok("generate", json!({ "name": "D1" }));

    for cycle in ["auto", "tap", "floating_tap", "bore"] {
        let why = c.refused(
            "add_operation",
            json!({ "kind": "drill", "tool": "M7 tap", "source": "disc", "name": "T0", "params": { "cycle": cycle } }),
        );
        assert!(why.contains("'M7 tap'") && why.contains("pitch"), "{cycle}: {why}");
    }

    // The user states the pitch: the tap cuts, and feeds at pitch x speed.
    c.ok("edit_tool", json!({ "name": "M7 tap", "patch": { "pitch": 1.25, "rpm": 500.0 } }));
    hole_op(&mut c, "T1", "M7 tap", json!({ "bottom_z": 6.0 }));
    c.ok("generate", json!({}));
    c.ok("post", post.clone());
    let text = std::fs::read_to_string(&nc).expect("program");
    assert!(text.contains("G84") && text.contains("F625"), "{text}");
    std::fs::remove_file(&nc).expect("remove");

    // The table again, over the stated pitch: the path in the cache is that
    // of the old pitch, and neither it nor a new one leaves.
    let answer = import(&mut c, &csv, "update");
    assert!(notes(&answer).iter().any(|n| n.contains("'M7 tap'")), "{answer}");
    // The drill ahead reads the thread that it is paired with.
    c.ok("generate", json!({ "name": "D1" }));
    for (verb, args) in [("generate", json!({ "name": "T1" })), ("post", post.clone())] {
        let why = c.refused(verb, args);
        assert!(why.contains("T1") && why.contains("'M7 tap'") && why.contains("pitch"), "{verb}: {why}");
    }
    assert!(!nc.exists(), "no program is written");

    // Saved and opened, it is refused the same way.
    let file = dir.join("tap.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));
    let mut back = client();
    back.ok("open_project", json!({ "path": file.display().to_string() }));
    for (verb, args) in [("generate", json!({ "name": "T1" })), ("post", post.clone())] {
        let why = back.refused(verb, args);
        assert!(why.contains("'M7 tap'") && why.contains("pitch"), "{verb}: {why}");
    }
    back.ok("edit_tool", json!({ "name": "M7 tap", "patch": { "pitch": 1.25, "rpm": 500.0 } }));
    back.ok("generate", json!({}));
    back.ok("post", post);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tap_without_a_pitch_names_no_tapped_hole() {
    let dir = tmp_dir("pathpilot-tap-groups");
    let mut c = client();
    disc(&mut c, &dir);
    // As wide as the plain 6 mm bore: with no pitch, its core is its diameter.
    import(&mut c, &table(&dir, "tap.csv", "1,6 mm drill,0.0,6.0,0.0,0.0,0.0\n2,M6 tap,0.0,6.0,0.0,0.0,0.0\n"), "add");
    let scan = c.ok("detect_holes", json!({ "model": "disc" })).to_string().to_lowercase();
    assert!(!scan.contains("tap"), "a plain bore stays a drilled hole: {scan}");

    let _ = std::fs::remove_dir_all(&dir);
}

const SPOT_ROWS: &str = "1,12 mm Spot Drill,0.0,12.0,0.0,0.0,0.0\n\
2,12 mm spotting drill 90 deg,0.0,12.0,0.0,0.0,0.0\n\
3,5 mm drill,0.0,5.0,0.0,0.0,0.0\n";

#[test]
fn spot_drill_rows_land_as_spot_drills_and_a_guessed_angle_is_named() {
    let dir = tmp_dir("pathpilot-spot");
    let csv = table(&dir, "spot.csv", SPOT_ROWS);
    let mut c = client();
    disc(&mut c, &dir);
    let answer = import(&mut c, &csv, "add");
    let mut read = |name: &str| {
        let d = definition(&mut c, name);
        (d["kind"].as_str().expect("kind").to_owned(), d["tip_angle"].as_f64().expect("angle"))
    };
    assert_eq!(read("12 mm Spot Drill"), ("spot_drill".into(), 120.0));
    assert_eq!(read("12 mm spotting drill 90 deg"), ("spot_drill".into(), 90.0));
    assert_eq!(read("5 mm drill"), ("drill".into(), 118.0));
    let said = notes(&answer);
    assert_eq!(said.len(), 1, "only the angle that the table does not state: {said:?}");
    assert!(said[0].contains("'12 mm Spot Drill'") && said[0].contains("120") && said[0].contains("guess"), "{said:?}");

    // The posted depth of a 3 mm mouth from the Z10 top: 1.5 / tan(half the angle).
    for (op, tool, angle) in [("S1", "12 mm Spot Drill", 120.0_f64), ("S2", "12 mm spotting drill 90 deg", 90.0)] {
        hole_op(&mut c, op, tool, json!({ "cycle": { "spot_to": { "mouth": 3.0 } } }));
        c.ok("generate", json!({ "name": op }));
        let nc = dir.join(format!("{op}.nc"));
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
        let text = std::fs::read_to_string(&nc).expect("program");
        let cycle = text.lines().find(|l| l.contains("G81") || l.contains("G82")).unwrap_or_else(|| panic!("no spot: {text}"));
        let z: f64 = cycle.split_whitespace().find_map(|w| w.strip_prefix('Z')).and_then(|z| z.parse().ok()).expect("a Z word");
        let want = 10.0 - 1.5 / (angle.to_radians() / 2.0).tan();
        assert!((z - want).abs() < 1e-3, "{op}: Z{z}, not Z{want:.3}: {cycle}");
        c.ok("delete_operation", json!({ "name": op }));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `main` writes this library for a thread mill, and the reader refuses it:
/// a tap follows the same rule, and the way on is to state the pitch.
fn library_without_a_pitch(row: &str, name: &str) {
    let dir = tmp_dir(&format!("pathpilot-library-{}", name.replace(' ', "-")));
    let lib = dir.join("shop.camtools");
    let at = json!({ "path": lib.display().to_string() });
    let mut c = client();
    import(&mut c, &table(&dir, "row.csv", row), "add");
    c.ok("export_tool_library", at.clone());
    let why = client().refused("import_tool_library", at.clone());
    assert!(why.contains(name) && why.contains("pitch"), "{why}");
    c.ok("edit_tool", json!({ "name": name, "patch": { "pitch": 1.0 } }));
    c.ok("export_tool_library", at.clone());
    let answer = client().ok("import_tool_library", at);
    assert_eq!(answer["added"], json!([name]), "{answer}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_library_with_a_thread_mill_without_a_pitch_is_written_and_not_read() {
    library_without_a_pitch("2,M6 thread mill,0.0,4.5,0.0,0.0,0.0\n", "M6 thread mill");
}

#[test]
fn a_library_with_a_tap_without_a_pitch_follows_the_thread_mill() {
    library_without_a_pitch("2,M6 tap,0.0,6.0,0.0,0.0,0.0\n", "M6 tap");
}

/// A document from before #9469: its "Spot Drill" is of the kind drill.
fn older_spot_drill(dir: &Path) -> (Value, String) {
    let mut c = client();
    import(&mut c, &table(dir, "drill.csv", "1,12 mm drill,0.0,12.0,0.0,0.0,0.0\n"), "add");
    let drill = definition(&mut c, "12 mm drill");
    c.ok("add_tool", json!({ "name": "12 mm Spot Drill", "definition": drill }));
    let out = dir.join("out.csv");
    let answer = c.ok("export_tool_library", json!({ "path": out.display().to_string(), "format": "pathpilot", "units": "mm" }));
    (answer, std::fs::read_to_string(out).expect("the table"))
}

#[test]
fn an_older_spot_drill_of_the_kind_drill_exports_the_table_of_before() {
    let dir = tmp_dir("pathpilot-older-spot");
    let (answer, text) = older_spot_drill(&dir);
    let rows: Vec<&str> = text.split("\r\n").skip(2).collect();
    assert_eq!(
        rows,
        [
            "1,12 mm drill,0.0000000,12.0000000,0.0000000,0.0000000,0.0",
            "2,12 mm Spot Drill,0.0000000,12.0000000,0.0000000,0.0000000,0.0",
            ""
        ],
        "{answer}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_export_names_a_tool_that_reads_back_as_another_kind() {
    let dir = tmp_dir("pathpilot-older-spot-note");
    let (answer, _) = older_spot_drill(&dir);
    let said = notes(&answer);
    assert_eq!(said.len(), 1, "only the spot drill: {said:?}");
    assert!(said[0].contains("'12 mm Spot Drill'") && said[0].contains("spot"), "{said:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tap_drill_row_lands_as_a_drill_that_drills() {
    let dir = tmp_dir("pathpilot-tap-drill");
    let mut c = client();
    disc(&mut c, &dir);
    let csv = table(&dir, "td.csv", "1,M7 tap drill,0.0,5.8,0.0,0.0,0.0\n2,M7 tap,0.0,7.0,0.0,0.0,0.0\n");
    let said = notes(&import(&mut c, &csv, "add"));
    assert!(said.len() == 1 && said[0].contains("'M7 tap'"), "{said:?}");
    assert_eq!(definition(&mut c, "M7 tap drill")["kind"], "drill");
    assert_eq!(definition(&mut c, "M7 tap")["kind"], "tap");
    hole_op(&mut c, "D1", "M7 tap drill", json!({ "bottom_z": 4.0 }));
    c.ok("generate", json!({ "name": "D1" }));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A left-hand tap cuts with M4: on the row of a right-hand one it breaks.
#[test]
fn a_left_hand_tap_row_posts_the_left_hand_cycle() {
    let dir = tmp_dir("pathpilot-left-hand");
    for (tap, cycle, spindle, other) in [("M7 LH tap", "G74", "M4", "G84"), ("M7 tap L-hand", "G74", "M4", "G84"), ("M7 tap", "G84", "M3", "G74")] {
        let mut c = client();
        disc(&mut c, &dir);
        import(&mut c, &table(&dir, "tap.csv", &format!("1,5.8 mm drill,0,5.8,0,0,0\n2,{tap},0,7,0,0,0\n")), "add");
        let why = c.refused("add_operation", json!({ "kind": "drill", "tool": tap, "source": "disc", "name": "T0" }));
        assert!(why.contains("pitch"), "{why}");
        c.ok("edit_tool", json!({ "name": tap, "patch": { "pitch": 1.25, "rpm": 500.0 } }));
        hole_op(&mut c, "D1", "5.8 mm drill", json!({ "bottom_z": 4.0 }));
        hole_op(&mut c, "T1", tap, json!({ "bottom_z": 6.0, "cycle": "tap" }));
        c.ok("generate", json!({}));
        let nc = dir.join("tap.nc");
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Haas" }));
        let text = std::fs::read_to_string(&nc).expect("program");
        let has = |word: &str| text.lines().any(|l| l.split_whitespace().any(|w| w == word));
        assert!(has(cycle) && !has(other) && text.lines().any(|l| l.starts_with("S500") && l.ends_with(spindle)), "{tap}: {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The jobs of a name that speaks of a spot drill and is another tool.
#[test]
fn a_tap_or_a_drill_that_names_a_spot_drill_is_not_one() {
    let dir = tmp_dir("pathpilot-spot-first");
    let mut c = client();
    disc(&mut c, &dir);
    let csv = table(&dir, "t.csv", "1,M8 tap (spot drill first),0,8,0,0,0\n2,\"5.5mm drill, spot drill first\",0,5.5,0,0,0\n");
    import(&mut c, &csv, "add");
    let spot = json!({ "cycle": { "spot_to": { "mouth": 5.0 } } });
    let tap = "M8 tap (spot drill first)";
    let why = c.refused("add_operation", json!({ "kind": "drill", "tool": tap, "source": "disc", "name": "S", "params": spot }));
    assert!(why.contains(tap) && why.contains("pitch"), "{why}");
    hole_op(&mut c, "D", "5.5mm drill, spot drill first", json!({ "bottom_z": 4.0 }));
    c.ok("generate", json!({}));
    let nc = dir.join("d.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
    let text = std::fs::read_to_string(&nc).expect("program");
    assert!(text.split_whitespace().any(|w| w == "Z4"), "drilled to the floor: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `main` exports this table to a Hurco library, with the row as a drill.
#[test]
fn a_table_with_a_spot_drill_row_exports_to_a_hurco_library() {
    let dir = tmp_dir("pathpilot-spot-hurco");
    let mut c = client();
    import(&mut c, &table(&dir, "spot.csv", SPOT_ROWS), "add");
    let out = dir.join("out.TCM");
    c.ok("export_tool_library", json!({ "path": out.display().to_string() }));
    let text = std::fs::read_to_string(&out).expect("the library");
    assert_eq!(text.matches("<ToolType>11</ToolType>").count(), 3, "three drills: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tap_that_lands_under_a_new_name_is_named_so_in_its_note() {
    let dir = tmp_dir("pathpilot-tap-renamed");
    let mut c = client();
    import(&mut c, &table(&dir, "a.csv", "1,M6 tap,0,6,0,0,0\n"), "add");
    // The same row again lands no tool, and has no note.
    let again = import(&mut c, &table(&dir, "a2.csv", "1,M6 tap,0,6,0,0,0\n3,5 mm drill,0,5,0,0,0\n"), "add");
    assert_eq!((&again["skipped"], &again["notes"]), (&json!(["M6 tap"]), &json!([])), "{again}");
    let answer = import(&mut c, &table(&dir, "b.csv", "2,M6 tap,0,6.1,0,0,0\n"), "add");
    let said = notes(&answer);
    assert!(said.len() == 1 && said[0].contains("'M6 tap (2)'") && said[0].contains("pitch"), "{answer}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Half of 140 degrees is no point angle: read as one it spots 2.142 mm
/// deep for a mouth of 3 mm, and not 0.546. An included angle is read.
#[test]
fn a_half_angle_in_the_name_never_sets_the_posted_depth() {
    let dir = tmp_dir("pathpilot-half-angle");
    let mut c = client();
    disc(&mut c, &dir);
    let csv = "1,spot drill 70 deg each side,0,12,0,0,0\n2,spot drill 140 deg included (70 per side),0,12,0,0,0\n3,spot drill 2x70 deg,0,12,0,0,0\n";
    let said = notes(&import(&mut c, &table(&dir, "half.csv", csv), "add"));
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("each side") && said[1].contains("2x70") && said.iter().all(|n| n.contains("(70)") && n.contains("guess")), "{said:?}");
    for (op, tool, z) in [("S1", "spot drill 70 deg each side", 9.134), ("S2", "spot drill 140 deg included (70 per side)", 9.454), ("S3", "spot drill 2x70 deg", 9.134)] {
        hole_op(&mut c, op, tool, json!({ "cycle": { "spot_to": { "mouth": 3.0 } } }));
        c.ok("generate", json!({ "name": op }));
        let nc = dir.join(format!("{op}.nc"));
        c.ok("post", json!({ "output": nc.display().to_string(), "post": "Tormach PathPilot" }));
        let text = std::fs::read_to_string(&nc).expect("program");
        assert!(text.split_whitespace().any(|w| w == format!("Z{z}")), "{tool}: not Z{z}: {text}");
        c.ok("delete_operation", json!({ "name": op }));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
