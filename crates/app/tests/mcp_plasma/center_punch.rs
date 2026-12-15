//! #4587: the Center Punch operation end to end through headless MCP -
//! circles filtered by diameter, marks posted before the profile cut,
//! the marking head's XY offset, the project file, and each refusal by
//! name.
//! Gate map (#4587): covers app::operation::punch_op, app::posting_plasma,
//! app::posting_marks, app::machine::plasma, app::project::punch_dto,
//! app::mcp::tools, app::mcp::edit, assets/posts/tormach-plasma.cps.
//! Provenance: our own tests over our own fixtures; the words of the
//! posted programs are pinned in `crates/post/tests/tormach_plasma_post/marks.rs`.

use super::common::write_golden;
use super::{pocket_support, tmp_dir, Client, POST, TORCH};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The Center Punch's params of the job.
fn punch(c: &mut Client) -> Value {
    let job = c.ok("get_job", json!({}));
    let ops = job["operations"].as_array().expect("operations");
    ops.iter().find(|o| o["name"] == "Punch1").expect("Punch1")["params"]["center_punch"].clone()
}

/// The holes of the plate: centre X and diameter. Each stands in its
/// own 40 x 40 mm cell, at Y 20.
const HOLES: [(f64, f64); 3] = [(20.0, 6.0), (60.0, 20.0), (100.0, 10.0)];
const SIDES: usize = 48;

/// A 120 x 40 x 5 mm plate with three round through holes (6, 20 and
/// 10 mm). Each cell is a ring of quads between the hole and the cell's
/// square, so the cells share their edge points.
fn plate() -> Mesh {
    let mut facets = Vec::new();
    let quad = |a, b, c, d| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    for (cx, d) in HOLES {
        let at = |k: usize, z: f64| -> (Point3, Point3) {
            let a = std::f64::consts::TAU * (k % SIDES) as f64 / SIDES as f64;
            let (c, s) = (a.cos(), a.sin());
            let reach = 20.0 / c.abs().max(s.abs());
            (Point3::new(cx + 0.5 * d * c, 20.0 + 0.5 * d * s, z), Point3::new(cx + reach * c, 20.0 + reach * s, z))
        };
        for k in 0..SIDES {
            let ((i0, o0), (i1, o1)) = (at(k, 5.0), at(k + 1, 5.0));
            facets.extend(quad(i0, o0, o1, i1));
            let ((j0, p0), (j1, p1)) = (at(k, 0.0), at(k + 1, 0.0));
            facets.extend(quad(j0, j1, p1, p0));
            // The hole's wall.
            facets.extend(quad(j0, i0, i1, j1));
        }
    }
    // The plate's four outer walls.
    let corner = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    for (a, b) in [((0.0, 0.0), (120.0, 0.0)), ((120.0, 0.0), (120.0, 40.0)), ((120.0, 40.0), (0.0, 40.0)), ((0.0, 40.0), (0.0, 0.0))] {
        facets.extend(quad(corner(a.0, a.1, 0.0), corner(b.0, b.1, 0.0), corner(b.0, b.1, 5.0), corner(a.0, a.1, 5.0)));
    }
    Mesh::from_facets(facets)
}

/// The shipped 1300PL with a marking head `dx`, `dy` inches from the torch.
fn machine_with_head(dir: &Path, dx: f64, dy: f64) -> PathBuf {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tormach-1300pl.mch"))
        .expect("the shipped machine");
    let mut v: Value = serde_json::from_str(&text).expect("json");
    v["tooling"]["marking_head"] = json!({ "dx": dx, "dy": dy, "on_code": 110, "off_code": 111 });
    let path = dir.join("pl-with-marker.mch");
    std::fs::write(&path, serde_json::to_string_pretty(&v).expect("text")).expect("machine file");
    path
}

/// A job on the plate: a Center Punch (circles 3..12 mm), then a Plasma
/// Profile. `machine` is a `.mch` path, or the built-in 1300PL.
fn job(dir: &Path, machine: Option<&Path>) -> Client {
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&plate(), &stl);
    let mut c = Client::new();
    match machine {
        Some(path) => c.ok("load_machine", json!({ "path": path })),
        None => c.ok("load_machine", json!({ "builtin": "Tormach 1300PL" })),
    };
    c.ok("add_tool", json!({ "catalog": TORCH }));
    c.ok("import_model", json!({ "path": stl }));
    let added = c.ok("add_operation", json!({
        "kind": "Center Punch", "name": "Punch1", "tool": TORCH, "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "min_diameter": 3.0, "max_diameter": 12.0, "dwell": 0.25 }
    }));
    assert_eq!(added["kind"], json!("Center Punch"), "{added}");
    c.ok("add_operation", json!({
        "kind": "Plasma Profile", "name": "Plasma1", "tool": TORCH, "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "lead_in": 2.0, "lead_out": 1.0 }
    }));
    c
}

fn generate(c: &mut Client, name: &str) -> Value {
    let g = c.ok("generate", json!({ "name": name }));
    assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");
    g
}

fn post(c: &mut Client, dir: &Path, file: &str) -> String {
    let out = dir.join(file);
    c.ok("post", json!({ "post": POST, "output": out }));
    std::fs::read_to_string(&out).expect("posted file")
}

/// The `G0 X.. Y..` block after each mark's note, as (x, y) in the
/// program's unit (the document's: mm).
fn mark_blocks(nc: &str, note: &str) -> Vec<(f64, f64)> {
    let lines: Vec<&str> = nc.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with(note))
        .map(|(i, _)| {
            let word = |letter: char| -> f64 {
                lines[i + 1]
                    .split_whitespace()
                    .find_map(|w| w.strip_prefix(letter))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| panic!("no {letter} word in {}", lines[i + 1]))
            };
            assert!(lines[i + 1].starts_with("G0 "), "{}", lines[i + 1]);
            (word('X'), word('Y'))
        })
        .collect()
}

#[test]
fn center_punch_marks_the_circles_in_the_band_before_the_profile_cut() {
    let dir = tmp_dir("punch-workflow");
    let mut c = job(&dir, None);
    let kinds = c.ok("list_operation_types", json!({}));
    assert!(kinds.to_string().contains("Center Punch"), "the kind is listed: {kinds}");
    // The edit is one undoable command.
    let before = punch(&mut c);
    for (key, want) in [("min_diameter", json!(3.0)), ("max_diameter", json!(12.0)), ("dwell", json!(0.25)), ("head", json!("torch"))] {
        assert_eq!(before[key], want, "{key}: {before}");
    }
    let edited = c.ok("edit_operation", json!({ "name": "Punch1", "params": { "dwell": 0.4 } }));
    assert_eq!(edited["params"]["center_punch"]["dwell"], json!(0.4));
    c.ok("undo", json!({}));
    assert_eq!(punch(&mut c), before);
    c.ok("redo", json!({}));
    assert_eq!(punch(&mut c)["dwell"], json!(0.4));
    // Two of the three holes are in the band.
    let g = generate(&mut c, "Punch1").to_string();
    assert!(g.contains("2 mark(s) of 0.400 s by the torch") && g.contains("1 circle(s) outside the band"), "{g}");
    generate(&mut c, "Plasma1");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(true), "{verified}");
    let nc = post(&mut c, &dir, "plate.nc");
    let lines: Vec<&str> = nc.lines().collect();
    let marks: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| **l == "(MARK - TORCH)").map(|(i, _)| i).collect();
    assert_eq!(marks.len(), 2, "{nc}");
    let first_cut = lines.iter().position(|l| l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ")).expect("a cut");
    assert!(marks.iter().all(|m| *m < first_cut), "every mark stands before the first cut:\n{nc}");
    assert_eq!(nc.lines().filter(|l| *l == "M209 P0.4").count(), 2, "the dwell is the fire time: {nc}");
    // The marks stand 80 mm apart in X (holes at X 20 and X 100), on one Y.
    let at = mark_blocks(&nc, "(MARK - TORCH)");
    assert!(nc.contains("\nG21\n"), "the program is in mm: {nc}");
    assert!((at[1].0 - at[0].0 - 80.0).abs() < 1e-9 && (at[1].1 - at[0].1).abs() < 1e-9, "{at:?}");
    write_golden("nc/tormach-plasma/center_punch_before_profile.nc", &nc);
    // The project file holds the operation and its path; a reload posts the same program.
    let file = dir.join("job.camproj");
    c.ok("save_project", json!({ "path": file }));
    let mut again = Client::new();
    again.ok("open_project", json!({ "path": file }));
    assert_eq!(punch(&mut again)["dwell"], json!(0.4));
    assert_eq!(post(&mut again, &dir, "again.nc"), nc, "the marks ride the saved path");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn the_marking_head_marks_at_its_offset_from_the_torch() {
    let dir = tmp_dir("punch-marker");
    // The head stands 2 in (50.8 mm) right of the torch and 1 in
    // (25.4 mm) in front of it; the program is in mm.
    let mch = machine_with_head(&dir, 2.0, -1.0);
    let mut c = job(&dir, Some(&mch));
    generate(&mut c, "Punch1");
    generate(&mut c, "Plasma1");
    let torch = mark_blocks(&post(&mut c, &dir, "torch.nc"), "(MARK - TORCH)");
    c.ok("edit_operation", json!({ "name": "Punch1", "params": { "head": "marker" } }));
    assert_eq!(punch(&mut c)["head"], json!("marker"));
    let g = generate(&mut c, "Punch1").to_string();
    assert!(g.contains("by the marking head"), "{g}");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(true), "{verified}");
    let nc = post(&mut c, &dir, "marker.nc");
    let marker = mark_blocks(&nc, "(MARK - MARKING HEAD");
    assert_eq!(marker.len(), 2, "{nc}");
    for (m, t) in marker.iter().zip(&torch) {
        assert!((m.0 - (t.0 - 50.8)).abs() < 1e-9 && (m.1 - (t.1 + 25.4)).abs() < 1e-9, "torch {t:?} -> marker {m:?}\n{nc}");
    }
    let lines: Vec<&str> = nc.lines().collect();
    let first = lines.iter().position(|l| l.starts_with("(MARK - MARKING HEAD")).expect("a mark");
    let words = |l: &str| l.split(" (").next().unwrap_or(l).to_owned();
    assert_eq!([words(lines[first + 2]), words(lines[first + 3]), words(lines[first + 4])], ["M110", "G4 P0.25", "M111"], "{nc}");
    let cut_op = lines.iter().position(|l| l.starts_with("(OPERATION: Plasma1")).expect("the cut's section");
    assert!(first < cut_op, "the marks stand before the cut:\n{nc}");
    for word in ["M200", "G15", "G16", "M205"] {
        assert!(lines[..cut_op].iter().all(|l| *l != word), "the marking head never strikes the torch ({word}):\n{nc}");
    }
    write_golden("nc/tormach-plasma/center_punch_marking_head.nc", &nc);
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn a_mark_the_head_offset_puts_outside_the_travel_is_refused_by_name() {
    let dir = tmp_dir("punch-envelope");
    // The 1300PL travels X -48.5..48.5 in: a head 60 in to the left of
    // the torch sends the torch past the stroke for every mark.
    let mch = machine_with_head(&dir, -60.0, 0.0);
    let mut c = job(&dir, Some(&mch));
    c.ok("edit_operation", json!({ "name": "Punch1", "params": { "head": "marker" } }));
    generate(&mut c, "Punch1");
    generate(&mut c, "Plasma1");
    let out = dir.join("refused.nc");
    let why = c.refused("post", json!({ "post": POST, "output": out }));
    assert!(
        why.contains("Punch1") && why.contains("with the marking head offset (-1524.000, 0.000) applied") && why.contains("the stroke is"),
        "{why}"
    );
    assert!(!out.exists(), "a refused post writes no NC file");
    // The torch itself reaches every mark.
    c.ok("edit_operation", json!({ "name": "Punch1", "params": { "head": "torch" } }));
    generate(&mut c, "Punch1");
    assert!(post(&mut c, &dir, "torch.nc").contains("(MARK - TORCH)"));
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn center_punch_refuses_by_name_what_it_cannot_mean() {
    let dir = tmp_dir("punch-refusals");
    let mut c = job(&dir, None);
    // A dwell that is not a short fire, and a band that is upside down.
    for (params, want) in [
        (json!({ "dwell": 0.0 }), "the dwell must be from 0.001 s to 60 s"),
        (json!({ "dwell": -1.0 }), "the dwell must be from 0.001 s to 60 s"),
        (json!({ "min_diameter": 20.0 }), "the minimum diameter (20.000) is above the maximum (12.000)"),
    ] {
        let before = punch(&mut c);
        let why = c.refused("edit_operation", json!({ "name": "Punch1", "params": params }));
        assert!(why.contains("Center Punch") && why.contains(want), "{want}: {why}");
        assert_eq!(punch(&mut c), before, "a refused edit changes nothing");
    }
    // A band no circle is in.
    c.ok("edit_operation", json!({ "name": "Punch1", "params": { "min_diameter": 30.0, "max_diameter": 40.0 } }));
    let (_, none) = c.call("generate", json!({ "name": "Punch1" }));
    let none = none.to_string();
    assert!(none.contains("no circle with a diameter in 30.000..40.000 mm") && none.contains("3 circle(s) seen"), "{none}");
    c.ok("undo", json!({}));
    // The marking head on a machine that states none.
    c.ok("edit_operation", json!({ "name": "Punch1", "params": { "head": "marker" } }));
    let (_, head) = c.call("generate", json!({ "name": "Punch1" }));
    let head = head.to_string();
    assert!(head.contains("the machine file states no marking head") && head.contains("tooling.marking_head"), "{head}");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}

#[test]
fn a_center_punch_after_the_cut_is_refused_by_name() {
    let dir = tmp_dir("punch-order");
    let stl = dir.join("plate.stl");
    pocket_support::write_stl(&plate(), &stl);
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 1300PL" }));
    c.ok("add_tool", json!({ "catalog": TORCH }));
    c.ok("import_model", json!({ "path": stl }));
    c.ok("add_operation", json!({
        "kind": "Plasma Profile", "name": "Plasma1", "tool": TORCH, "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "bottom_z": 0.0, "lead_in": 2.0, "lead_out": 1.0 }
    }));
    c.ok("add_operation", json!({
        "kind": "Center Punch", "name": "Punch1", "tool": TORCH, "source": "plate",
        "params": { "clearance_z": 25.0, "top_z": 5.0, "min_diameter": 3.0, "max_diameter": 12.0, "dwell": 0.25 }
    }));
    generate(&mut c, "Plasma1");
    generate(&mut c, "Punch1");
    let verified = c.ok("verify", json!({}));
    assert_eq!(verified["ok"], json!(false), "{verified}");
    let problems = verified["gate"]["problems"].to_string();
    assert!(problems.contains("Punch1: a center punch marks before the cuts") && problems.contains("stands after Plasma1"), "{problems}");
    let out = dir.join("refused.nc");
    let why = c.refused("post", json!({ "post": POST, "output": out }));
    assert!(why.contains("stands after Plasma1"), "{why}");
    assert!(!out.exists(), "a refused post writes no NC file");
    std::fs::remove_dir_all(dir).expect("clean temporary files");
}
