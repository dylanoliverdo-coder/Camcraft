//! #7222: cutting time by operation. `get_job` and `post` return
//! `program_time` (each operation's cutting and rapid time, feed length
//! and share; the totals with the tool changes apart; what is and is not
//! counted), and the program summary (`cam.report`) and the setup sheet
//! print the same numbers. The numbers match a hand count of the posted
//! G-code of a self-made two-tool part.
//! Gate map: camcraft_app::program_time, camcraft_app::op_time,
//! camcraft_app::mcp::job (get_job), camcraft_app::mcp::post_tools
//! (post), camcraft_app::script::report, camcraft_app::setup_sheet.
//! Provenance: our own test. The hand count reads RS-274 words (G0/G1,
//! G2/G3 with I J, the G73/G81/G82 drill cycles with R, Z, F, P in ms,
//! G98/G99) and applies the estimate's stated law: time = length / feed,
//! rapids at the stated rate.

use crate::{tmp_dir, write_bored_disc_stl, Client};
use camcraft_app::program_time::NOT_COUNTED;
use camcraft_app::setup_sheet::{minutes, mm};
use camcraft_app::tool_list::{RAPID_MM_S, TOOL_CHANGE_S};
use serde_json::{json, Value};

/// One operation's hand count from the posted program.
#[derive(Debug, Default)]
struct Count {
    feed_mm: f64,
    feed_s: f64,
    dwell_s: f64,
    rapid_mm: f64,
}

fn word(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace().find_map(|w| w.strip_prefix(letter).and_then(|v| v.parse().ok()))
}

fn has(line: &str, w: &str) -> bool {
    line.split_whitespace().any(|t| t == w)
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

/// The length of a G2 (`cw`) or G3 arc in the XY plane from `a` to `b`
/// about `a + (i, j)`, with its Z change (helix).
fn arc_len(a: [f64; 3], b: [f64; 3], i: f64, j: f64, cw: bool) -> f64 {
    let (cx, cy) = (a[0] + i, a[1] + j);
    let r = (i * i + j * j).sqrt();
    let a0 = (a[1] - cy).atan2(a[0] - cx);
    let a1 = (b[1] - cy).atan2(b[0] - cx);
    let tau = 2.0 * std::f64::consts::PI;
    let mut sweep = if cw { a0 - a1 } else { a1 - a0 }.rem_euclid(tau);
    if sweep < 1e-9 {
        sweep = tau;
    }
    ((r * sweep).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

/// The hand count of each `(OPERATION: name ...)` section. A section
/// counts from the first point where X, Y and Z are all known (the move
/// that brings the tool there from the last operation is a move between
/// operations); G28 and G53 lines are moves to the change position.
fn hand_count(text: &str) -> Vec<(String, Count)> {
    let mut out: Vec<(String, Count)> = Vec::new();
    let (mut x, mut y, mut z): (Option<f64>, Option<f64>, Option<f64>) = (None, None, None);
    let (mut modal, mut feed, mut retract_r) = (0u8, 0.0f64, true);
    let mut cycle: Option<(f64, f64, f64)> = None; // (R, Z, P s)
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("(OPERATION: ") {
            let name = rest.split(" - ").next().unwrap_or_default().to_owned();
            out.push((name, Count::default()));
            (x, y, z) = (None, None, None);
            continue;
        }
        let Some((_, c)) = out.last_mut() else { continue };
        if line.contains("G28") || line.contains("G53") {
            (x, y, z) = (None, None, None);
            continue;
        }
        feed = word(line, 'F').unwrap_or(feed);
        if has(line, "G98") {
            retract_r = false;
        }
        if has(line, "G99") {
            retract_r = true;
        }
        if has(line, "G80") {
            cycle = None;
            continue;
        }
        for (g, m) in [("G00", 0u8), ("G01", 1), ("G02", 2), ("G03", 3)] {
            if has(line, g) {
                modal = m;
            }
        }
        for g in ["G73", "G81", "G82"] {
            if has(line, g) {
                let (r, bottom) = (word(line, 'R').expect("R"), word(line, 'Z').expect("Z"));
                if g == "G73" {
                    assert!(word(line, 'Q').is_some_and(|q| q >= r - bottom), "one peck only: {line}");
                }
                cycle = Some((r, bottom, word(line, 'P').map_or(0.0, |ms| ms / 1000.0)));
            }
        }
        assert!(!["G74", "G76", "G83", "G84", "G85", "G86"].iter().any(|g| has(line, g)), "not hand-counted: {line}");
        let known = match (x, y, z) {
            (Some(a), Some(b), Some(d)) => Some([a, b, d]),
            _ => None,
        };
        if let Some((r, bottom, dwell)) = cycle {
            // A hole: rapid over to it, down to R, feed to the bottom,
            // dwell, rapid back to R (G99) or to the start level (G98).
            if word(line, 'X').is_none() && word(line, 'Y').is_none() {
                continue;
            }
            let from = known.expect("a hole from a known point");
            let to = [word(line, 'X').unwrap_or(from[0]), word(line, 'Y').unwrap_or(from[1]), from[2]];
            c.rapid_mm += dist(from, to) + (from[2] - r).max(0.0);
            c.feed_mm += r - bottom;
            c.feed_s += 60.0 * (r - bottom) / feed + dwell;
            c.dwell_s += dwell;
            let back = if retract_r { r } else { from[2].max(r) };
            c.rapid_mm += back - bottom;
            (x, y, z) = (Some(to[0]), Some(to[1]), Some(back));
            continue;
        }
        let (nx, ny, nz) = (word(line, 'X').or(x), word(line, 'Y').or(y), word(line, 'Z').or(z));
        if let (Some(a), (Some(bx), Some(by), Some(bz))) = (known, (nx, ny, nz)) {
            let b = [bx, by, bz];
            let l = match modal {
                2 | 3 => arc_len(a, b, word(line, 'I').unwrap_or(0.0), word(line, 'J').unwrap_or(0.0), modal == 2),
                _ => dist(a, b),
            };
            if modal == 0 {
                c.rapid_mm += l;
            } else {
                c.feed_mm += l;
                c.feed_s += 60.0 * l / feed;
            }
        }
        (x, y, z) = (nx, ny, nz);
    }
    out
}

/// A self-made part: a 20 mm disc with a 6 mm bore, faced and contoured
/// with one end mill, its bore spotted with a drill that dwells - three
/// tool loads. Returns the client, the posted text and the post answer.
fn part(dir: &std::path::Path) -> (Client, String, Value) {
    let stl = dir.join("disc.stl");
    write_bored_disc_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 30.0, "dz": 11.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "EM-0400-2FL", "source": "disc", "name": "Face1" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": "disc", "name": "D1" }));
    c.ok("detect_holes", json!({ "name": "D1" }));
    c.ok("edit_operation", json!({ "name": "D1", "params": { "cycle": "drill", "dwell": 0.5 } }));
    c.ok("add_operation", json!({ "kind": "contour", "tool": "EM-0400-2FL", "source": "disc", "name": "C1" }));
    c.ok("generate", json!({}));
    let nc = dir.join("part.nc");
    let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = std::fs::read_to_string(&nc).expect("posted program");
    (c, text, posted)
}

/// The same JSON, numbers compared as f64 (`209` is `209.0`).
fn same(a: &Value, b: &Value, at: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => assert_eq!(x.as_f64(), y.as_f64(), "{at}"),
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{at}");
            x.iter().zip(y).enumerate().for_each(|(i, (x, y))| same(x, y, &format!("{at}[{i}]")));
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>(), "{at}");
            x.iter().for_each(|(k, v)| same(v, &y[k], &format!("{at}.{k}")));
        }
        _ => assert_eq!(a, b, "{at}"),
    }
}

fn num(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap_or_else(|| panic!("{key} is a number: {v}"))
}

/// The tolerance of a hand count: each posted coordinate (and arc
/// centre offset) is rounded to 0.001 mm, at most 0.0017 mm on one
/// move's length, over about 250 moves here; so 0.1 % of the value plus
/// 0.02 mm, or 0.01 s. (Measured when written: 0.0026 mm of feed length
/// and 0.00013 s of cutting time on the contour, 0 on the other two.)
fn near(got: f64, want: f64, abs: f64) -> bool {
    (got - want).abs() <= 0.001 * want.abs() + abs
}

#[test]
fn the_cutting_time_by_operation_matches_a_hand_count_of_the_posted_program() {
    let dir = tmp_dir("op-time-7222");
    let (mut c, text, posted) = part(&dir);
    let counts = hand_count(&text);
    let job = c.ok("get_job", json!({}));
    let pt = &job["program_time"];
    let ops = pt["operations"].as_array().expect("program_time.operations");
    let names: Vec<&str> = ops.iter().filter_map(|o| o["key"].as_str()).collect();
    assert_eq!(names, ["Face1", "D1", "C1"], "program order: {pt}");
    assert_eq!(counts.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), names, "{text}");

    for (op, (name, want)) in ops.iter().zip(&counts) {
        let why = format!("{name}: MCP {op}, hand count {want:?}");
        assert!(near(num(op, "cut_s"), want.feed_s, 0.01), "cutting time - {why}");
        assert!(near(num(op, "feed_mm"), want.feed_mm, 0.02), "feed length - {why}");
        assert!(near(num(op, "rapid_mm"), want.rapid_mm, 0.02), "rapid length - {why}");
        assert!(near(num(op, "rapid_s"), want.rapid_mm / RAPID_MM_S, 0.01), "rapid time - {why}");
        assert!((num(op, "dwell_s") - want.dwell_s).abs() < 1e-9, "dwell - {why}");
        // The operation row of get_job carries the same numbers.
        let row = job["operations"].as_array().and_then(|r| r.iter().find(|r| r["key"] == op["key"])).expect("row");
        for (a, b) in [("est_cut_s", "cut_s"), ("est_rapid_s", "rapid_s"), ("est_feed_mm", "feed_mm"), ("est_rapid_mm", "rapid_mm"), ("est_dwell_s", "dwell_s")] {
            assert_eq!(row[a], op[b], "{a} - {why}");
        }
    }
    let d1 = &ops[1];
    assert!(num(d1, "dwell_s") == 0.5 && num(d1, "cut_s") > 0.5, "the drill's dwell is cutting time: {d1}");

    // The totals: the sums, the tool changes apart (one M6 a load).
    let loads = text.lines().filter(|l| has(l, "M6")).count();
    assert_eq!(pt["tool_changes"], json!(loads), "{pt}\n{text}");
    assert_eq!(loads, 3, "{text}");
    let sum = |k: &str| ops.iter().map(|o| num(o, k)).sum::<f64>();
    assert!((num(pt, "cut_s") - sum("cut_s")).abs() < 1e-9, "{pt}");
    assert!((num(pt, "rapid_s") - sum("rapid_s")).abs() < 1e-9, "{pt}");
    assert!((sum("share") - 1.0).abs() < 1e-9, "the shares make the whole: {pt}");
    assert_eq!(num(pt, "tool_change_s"), 3.0 * TOOL_CHANGE_S, "{pt}");
    let total = num(pt, "cut_s") + num(pt, "rapid_s") + num(pt, "tool_change_s");
    assert!((num(pt, "total_s") - total).abs() < 1e-9, "{pt}");
    assert_eq!(pt["not_counted"], json!(NOT_COUNTED), "{pt}");
    assert!(pt["counted"].as_str().is_some_and(|s| s.contains("6000 mm/min")), "{pt}");

    // The post answer returns the same numbers.
    assert_eq!(posted["program_time"], *pt, "post and get_job");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_program_summary_and_the_setup_sheet_print_the_numbers_mcp_returns() {
    let dir = tmp_dir("op-time-7222-sheet");
    let (mut c, _, _) = part(&dir);
    let job = c.ok("get_job", json!({}));
    let pt = job["program_time"].clone();
    let file = dir.join("part.camproj");
    c.ok("save_project", json!({ "path": file.display().to_string() }));

    // The program summary (`cam.report`).
    let out = camcraft_app::script::run(&format!("cam.load({}); cam.report()", json!(file.display().to_string())));
    assert!(out.ok, "{:?}", out.errors);
    // The script lane writes a whole float as an integer: compare values.
    same(&out.result["program_time"], &pt, "program_time");

    // The setup sheet: one row a operation with MCP's numbers, the totals.
    let world = camcraft_app::world::new_world();
    camcraft_app::project::load(&world, &file).expect("load");
    let sheet = camcraft_app::setup_sheet::render(&world, None).expect("sheet");
    let section = sheet.split("CUTTING TIME (estimate, by operation)\n").nth(1).expect("the section").split("\n\n").next().unwrap_or_default();
    for op in pt["operations"].as_array().expect("operations") {
        let key = op["key"].as_str().unwrap_or_default();
        let row = section.lines().find(|l| l.split_whitespace().nth(1) == Some(key)).unwrap_or_else(|| panic!("{key}:\n{section}"));
        let cells: Vec<&str> = row.split_whitespace().collect();
        assert_eq!(cells[3], mm(num(op, "feed_mm")), "{row}");
        assert_eq!(cells[4], minutes(num(op, "cut_s") / 60.0), "{row}");
        assert_eq!(cells[5], minutes(num(op, "rapid_s") / 60.0), "{row}");
        assert_eq!(cells[6], format!("{:.1}", num(op, "share") * 100.0), "{row}");
    }
    let changes = format!("TOOL CHANGES 3 x {TOOL_CHANGE_S:.0} s = {} min  TOTAL {} min", minutes(3.0 * TOOL_CHANGE_S / 60.0), minutes(num(&pt, "total_s") / 60.0));
    assert!(section.contains(&changes), "{changes}\n{section}");
    assert!(section.contains(&format!("CUTTING {} min", minutes(num(&pt, "cut_s") / 60.0))), "{section}");
    assert!(section.contains(NOT_COUNTED), "{section}");
    let _ = std::fs::remove_dir_all(&dir);
}
