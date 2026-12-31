//! #9847: the posts send Z home while the head still has the angle of the
//! operation, so the tool goes straight up from its last position. With the
//! head past upright it comes from below, and straight up can go through the
//! part. The post is then held, and the finding names the operation, the
//! angle and the way round. Each job runs through the MCP tools: `verify`
//! shows the finding, `post` writes no file.
//!
//! The casting has an undercut side with a pocket in it (the job of the
//! issue). The controls are the jobs that must post as before.
//! Provenance: our own parts, written by this file; the order of the posted
//! words is read from our own posts (`assets/posts/fanuc.cps`,
//! `assets/posts/doosan-dnm.cps`).
//!
//! Gate map (M4.4): covers app::operation (tilted_retract, first_traverse, clearance_stock),
//! app::posting, app::mcp::job (verify), sim::verify (way_out).

use super::super::{tmp_dir, Client};
use super::fixture_fixed::write_box;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[path = "tilted_way_out_ahead.rs"]
mod ahead;
#[path = "tilted_way_out_nose.rs"]
mod nose;
#[path = "tilted_way_out_words.rs"]
mod words;

const KIND: &str = "tilted_retract";
const HEAD: &str = "Tilt-head 5-axis";

type P = [f64; 3];

/// The block X-20..20, Y-30..30, Z0..`top`. Under `under` its +X side leans
/// back by `lean` degrees, and in the leaning (or upright) side is a pocket
/// 20 mm along the slope, 28 mm along Y and 4 mm deep.
#[derive(Clone, Copy)]
struct Part {
    top: f64,
    under: f64,
    lean: f64,
}

/// The part of the issue: undercut by 30 degrees to Z 50, 70 mm high.
const ISSUE: Part = Part { top: 70.0, under: 50.0, lean: 30.0 };
/// The second part of the issue: undercut to Z 40, 60 mm high.
const LOWER: Part = Part { top: 60.0, under: 40.0, lean: 30.0 };

impl Part {
    /// The centre of the pocket mouth.
    fn centre(self) -> P {
        // On the undercut near its foot; else clear of the bottom edge.
        let z = if self.lean > 0.0 { 10.0 } else { 20.0 };
        [20.0 - (self.under - z) * self.lean.to_radians().tan(), 0.0, z]
    }

    /// The angle of the head that looks square into the pocket.
    fn b_deg(self) -> f64 {
        90.0 + self.lean
    }

    fn write(self, path: &Path) {
        let (s, c) = self.lean.to_radians().sin_cos();
        let foot = 20.0 - self.under * self.lean.to_radians().tan();
        let m = self.centre();
        // Along the slope, along Y, and out of the side.
        let on = |u: f64, y: f64, out: f64| [m[0] + u * s + out * c, y, m[2] + u * c - out * s];
        let mut quads: Vec<[P; 4]> = Vec::new();
        let (a, b, d, e, g) = ([foot, 0.0], [20.0, self.under], [20.0, self.top], [-20.0, self.top], [-20.0, 0.0]);
        let at = |p: [f64; 2], y: f64| [p[0], y, p[1]];
        for (p, q) in [(b, d), (d, e), (e, g), (g, a)].into_iter().filter(|(p, q)| p != q) {
            quads.push([at(p, -30.0), at(p, 30.0), at(q, 30.0), at(q, -30.0)]);
        }
        let outer = [at(a, -30.0), at(a, 30.0), at(b, 30.0), at(b, -30.0)];
        let mouth = [on(-10.0, -14.0, 0.0), on(-10.0, 14.0, 0.0), on(10.0, 14.0, 0.0), on(10.0, -14.0, 0.0)];
        let floor = [on(-10.0, -14.0, -4.0), on(-10.0, 14.0, -4.0), on(10.0, 14.0, -4.0), on(10.0, -14.0, -4.0)];
        for i in 0..4 {
            let j = (i + 1) % 4;
            quads.push([outer[i], outer[j], mouth[j], mouth[i]]);
            quads.push([mouth[i], mouth[j], floor[j], floor[i]]);
        }
        quads.push(floor);
        let mut tris: Vec<[P; 3]> = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
        for (i, j) in [(a, b), (b, d), (d, e)].into_iter().filter(|(i, j)| i != j) {
            tris.push([at(g, 30.0), at(j, 30.0), at(i, 30.0)]);
            tris.push([at(g, -30.0), at(i, -30.0), at(j, -30.0)]);
        }
        assert_closed(&tris);
        let mut text = String::from("solid part\n");
        for t in &tris {
            text.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in t {
                text.push_str(&format!("   vertex {:.6} {:.6} {:.6}\n", p[0], p[1], p[2]));
            }
            text.push_str("  endloop\n endfacet\n");
        }
        text.push_str("endsolid part\n");
        std::fs::write(path, text).expect("write the part");
    }
}

/// Each edge is walked once each way, and the shell is wound outward.
fn assert_closed(tris: &[[P; 3]]) {
    let key = |p: P| p.map(|c| (c * 1e6).round() as i64);
    let mut edges = std::collections::HashSet::new();
    let mut volume = 0.0;
    for t in tris {
        let [a, b, c] = *t;
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        for (p, q) in [(a, b), (b, c), (c, a)] {
            assert!(edges.insert((key(p), key(q))), "fixture: an edge is walked two times: {p:?} {q:?}");
        }
    }
    assert!(edges.iter().all(|(p, q)| edges.contains(&(*q, *p))), "fixture: the shell is open");
    assert!(volume > 0.0, "fixture: the shell is inside out: {volume}");
}

struct Job {
    dir: PathBuf,
    c: Client,
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Job {
    /// `part` as its own casting on `machine`, with the 16 mm end mill.
    fn new(tag: &str, machine: Value, part: Part) -> Self {
        let dir = tmp_dir(&format!("tilted_way_out_{tag}"));
        part.write(&dir.join("part.stl"));
        let mut c = Client::new();
        c.ok("load_machine", machine);
        c.ok("import_model", json!({ "path": dir.join("part.stl").display().to_string() }));
        c.ok("set_stock", json!({ "from_model": "part" }));
        let mut job = Self { dir, c };
        job.tool("T16");
        job
    }

    fn tool(&mut self, name: &str) {
        self.tool_with(name, 25.0);
    }

    fn tool_with(&mut self, name: &str, flute_len: f64) {
        let definition = json!({
            "kind": "end_mill", "diameter": 16.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0,
            "width": 0.0, "flute_len": flute_len, "shank_d": 16.0, "shank_len": 30.0, "holder_d": 44.0, "holder_len": 35.0,
            "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 4
        });
        self.c.ok("add_tool", json!({ "name": name, "definition": definition }));
    }

    /// The pocket of `part` at its default heights, or with `more` params.
    fn pocket(&mut self, name: &str, tool: &str, part: Part, more: Value) {
        let mut params = json!({
            "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": part.b_deg(), "origin": part.centre() },
            "top_z": { "reference": "fixed", "offset": part.centre()[2] },
            "bottom_z": { "reference": "fixed", "offset": part.centre()[2] - 4.0 }, "stepdown": 2.0, "stepover": 6.4
        });
        for (k, v) in more.as_object().expect("an object") {
            params[k] = v.clone();
        }
        self.c.ok("add_operation", json!({ "kind": "pocket", "tool": tool, "name": name, "source": "part", "params": params }));
        self.c.ok("generate", json!({ "name": name }));
    }

    /// The issue's job: one pocket on the built-in tilting head.
    fn issue(tag: &str, part: Part, more: Value) -> Self {
        let mut job = Self::new(tag, json!({ "builtin": HEAD }), part);
        job.pocket("P1", "T16", part, more);
        job
    }

    /// (operation, message) of each finding of the new law in `verify`.
    fn found(&mut self) -> Vec<(String, String)> {
        let v = self.c.ok("verify", json!({}));
        let rows = v["findings"].as_array().expect("findings");
        let text = |f: &Value, key: &str| f[key].as_str().unwrap_or_default().to_owned();
        let mine: Vec<_> = rows.iter().filter(|f| f["kind"] == json!(KIND)).collect();
        assert!(mine.iter().all(|f| f["blocks_post"] == json!(true)), "{mine:?}");
        mine.iter().map(|f| (text(f, "op"), text(f, "message"))).collect()
    }

    fn post(&mut self, post: &str) -> Result<String, String> {
        let nc = self.dir.join("out.nc");
        let _ = std::fs::remove_file(&nc);
        let (err, body) = self.c.call("post", json!({ "output": nc.display().to_string(), "post": post }));
        assert_eq!(nc.exists(), !err, "a refused post writes nothing: {body}");
        if err { Err(body.to_string()) } else { Ok(std::fs::read_to_string(&nc).expect("program")) }
    }

    /// Saves the job, changes the file with `edit` and opens it again.
    fn reopened(&mut self, edit: impl FnOnce(&mut Value)) {
        let file = self.dir.join("job.camproj");
        self.c.ok("save_project", json!({ "path": file.display().to_string() }));
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("JSON");
        edit(&mut v);
        std::fs::write(&file, v.to_string()).expect("write the job");
        self.c = Client::new();
        self.c.ok("open_project", json!({ "path": file.display().to_string() }));
    }

    /// `verify` names `op` alone, and `post` refuses with the way round.
    fn assert_held(&mut self, op: &str, post: &str) -> String {
        let found = self.found();
        assert!(found.len() == 1 && found[0].0.contains(op), "one finding, on {op}: {found:?}");
        let why = self.post(post).expect_err("the way up goes through metal");
        for text in [op, "straight up", "clearance height"] {
            assert!(why.contains(text), "{text}: {why}");
        }
        found[0].1.clone()
    }

    /// No finding, and a program in which the head goes back after Z.
    fn assert_posts(&mut self, post: &str) -> String {
        assert_eq!(self.found(), Vec::new());
        self.post(post).unwrap_or_else(|why| panic!("must post: {why}"))
    }
}

/// `clearance_z` at `mm` over the top of the box round `part`, as the tool of
/// its pocket sees it: along the tool from the foot of the box at X 20.
fn over_stock(part: Part, mm: f64) -> Value {
    let (s, c) = part.lean.to_radians().sin_cos();
    let top = 10.0 + (20.0 - part.centre()[0]) * c + 10.0 * s;
    json!({ "clearance_z": { "reference": "fixed", "offset": top + mm } })
}

/// `clearance_z` over the top of `part` and out of the box round it: the upright tool of
/// the first rapids is clear too, and it turns beside the part (#9727).
fn over_top(part: Part) -> Value {
    json!({ "clearance_z": { "reference": "fixed", "offset": part.top + 5.0 } })
}

/// The built-in head machine with rotary `on_table` ("A" or "B") under the part
/// and the other one in the head; with "AB" the two of them turn the part.
fn write_table(path: &Path, on_table: &str) {
    let text = include_str!("../../../../assets/machines/tilthead.mch");
    let mut m: Value = serde_json::from_str(text).expect("mch");
    let parts = &mut m["kinematics"]["default"]["parts"][0]["parts"];
    let mut a = parts[1]["parts"][0].take();
    let mut b = a["parts"][0].take();
    let head = b["parts"][0].take();
    let (on_a, on_b) = match on_table {
        "A" => (json!([]), json!([head])),
        "B" => (json!([head]), json!([])),
        _ => (json!([]), json!([])),
    };
    (a["parts"], b["parts"]) = (on_a, on_b);
    let (table, inner) = match on_table {
        "A" => (a, b),
        "B" => (b, a),
        _ => {
            a["parts"] = json!([b]);
            (a, head)
        }
    };
    parts[1]["parts"] = json!([inner]);
    parts[0]["parts"][0]["parts"] = json!([table]);
    m["general"]["model"] = json!(format!("TABLE {on_table}"));
    std::fs::write(path, m.to_string()).expect("write mch");
}

/// The job of the issue on [`write_table`].
fn on_table(tag: &str, letters: &str) -> Job {
    on_table_with(tag, letters, |_| {})
}

/// [`on_table`], with the text of the machine file changed by `edit`.
fn on_table_with(tag: &str, letters: &str, edit: impl FnOnce(&mut Value)) -> Job {
    let dir = tmp_dir(&format!("tilted_way_out_mch_{tag}"));
    let mch = dir.join("table.mch");
    write_table(&mch, letters);
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&mch).expect("mch")).expect("JSON");
    edit(&mut m);
    std::fs::write(&mch, m.to_string()).expect("write mch");
    let mut job = Job::new(tag, json!({ "path": mch.display().to_string() }), ISSUE);
    let _ = std::fs::remove_dir_all(&dir);
    job.c.ok("add_setup", json!({ "name": "Setup1" }));
    job.c.ok("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": [0.0, 0.0, 0.0] }));
    job.pocket("P1", "T16", ISSUE, json!({}));
    job
}

#[test]
fn the_job_of_the_issue_is_held_and_names_the_way_round() {
    let mut job = Job::issue("issue", ISSUE, json!({}));
    let text = job.assert_held("P1", "Fanuc");
    assert!(text.contains("at 120.0 degrees") && text.contains("comes from below") && text.contains("through the part"), "{text}");
}

#[test]
fn the_second_part_of_the_issue_is_held_also_with_g53_and_a_low_clearance() {
    Job::issue("lower", LOWER, json!({})).assert_held("P1", "Fanuc");
    Job::issue("lower_1mm", LOWER, over_stock(LOWER, 1.0)).assert_held("P1", "Fanuc");
    let mut job = Job::issue("lower_g53", LOWER, json!({}));
    job.c.ok("set_post_options", json!({ "script_options": { "safeRetract": "G53" } }));
    job.assert_held("P1", "Fanuc");
}

#[test]
fn the_doosan_post_with_its_clamp_codes_is_held() {
    let mut job = Job::issue("doosan", LOWER, json!({}));
    job.c.ok("select_post", json!({ "post": "Doosan DNM" }));
    job.c.ok("set_post_options", json!({ "script_options": { "rotaryClamp": "M10", "rotaryUnclamp": "M11" } }));
    job.assert_held("P1", "Doosan DNM");
    // The same post and codes write the job when the way up is clear.
    let mut clear = Job::issue("doosan_clear", LOWER, over_top(LOWER));
    clear.c.ok("select_post", json!({ "post": "Doosan DNM" }));
    clear.c.ok("set_post_options", json!({ "script_options": { "rotaryClamp": "M10", "rotaryUnclamp": "M11" } }));
    clear.assert_posts("Doosan DNM");
}

/// Z goes home before the tool change too: the first operation is named, and
/// not the last one, whose own way up is clear.
#[test]
fn the_retract_between_two_operations_is_read() {
    let mut job = Job::issue("two", LOWER, json!({}));
    job.tool("T17");
    job.pocket("P2", "T17", LOWER, over_top(LOWER));
    job.assert_held("P1", "Fanuc");
}

#[test]
fn a_larger_clearance_posts() {
    let nc = Job::issue("clear", ISSUE, over_top(ISSUE)).assert_posts("Fanuc");
    let (up, back) = (nc.rfind("G91 G28 Z0").expect("Z goes home"), nc.rfind("B0.").expect("the head goes back"));
    assert!(up < back, "{nc}");
}

#[test]
fn a_head_up_to_the_side_posts_and_so_does_a_plain_job() {
    // A slope up to the top face at B30 and B60, and the upright side at B90.
    let slope = |lean: f64| Part { lean, top: 50.0, under: 50.0 };
    let over_corner = json!({ "clearance_z": { "reference": "fixed", "offset": 70.0 } });
    for (part, more) in [(slope(-60.0), over_corner), (slope(-30.0), json!({})), (Part { lean: 0.0, ..ISSUE }, json!({}))] {
        let nc = Job::issue("side", part, more).assert_posts("Fanuc");
        assert!(nc.contains(&format!("B{:.0}.", part.b_deg())), "B{}: {nc}", part.b_deg());
    }
    let mut job = Job::new("plain", json!({ "builtin": HEAD }), ISSUE);
    job.c.ok("add_operation", json!({ "kind": "face", "tool": "T16", "name": "F1", "source": "part" }));
    job.c.ok("generate", json!({ "name": "F1" }));
    job.assert_posts("Fanuc");
}

/// A clamp over the tool, clear of the part and of each move of the path. Its top is under
/// the clearance height, so the upright tool of the first rapids is clear of the far one.
#[test]
fn a_clamp_beside_the_way_up_is_read() {
    let clamp = |tag: &str, y: f64| {
        let mut job = Job::issue(tag, ISSUE, over_top(ISSUE));
        let stl = job.dir.join("clamp.stl");
        write_box(&stl, [45.0, y - 10.0, 40.0], [66.0, y + 10.0, 60.0]);
        job.c.ok("import_model", json!({ "path": stl.display().to_string() }));
        job.c.ok("add_fixture", json!({ "model": "clamp" }));
        job.c.ok("generate", json!({ "name": "P1" }));
        job
    };
    let text = clamp("clamp", 0.0).assert_held("P1", "Fanuc");
    assert!(text.contains("strikes a fixture"), "{text}");
    clamp("clamp_far", 90.0).assert_posts("Fanuc");
}

/// A block that is wider than the part stands over the tool. [`ahead`] has the job
/// where a cut ahead takes it away.
#[test]
fn the_stock_that_stands_is_read() {
    let part = Part { top: 45.0, under: 40.0, lean: 30.0 };
    let mut job = Job::new("stock", json!({ "builtin": HEAD }), part);
    job.c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 60.0, "dz": 45.0 }, "origin": [5.0, 0.0, 0.0] }));
    // Just over the corner of the box along the tool: the part is clear there.
    job.pocket("P1", "T16", part, json!({ "clearance_z": { "reference": "fixed", "offset": 39.0 } }));
    let text = job.found();
    assert!(text.len() == 1 && text[0].1.contains("through the stock that stands"), "{text:?}");
}

/// The head and the table together: only the angle that the head has counts.
#[test]
fn a_table_that_turns_the_part_is_clear_and_a_head_beside_a_table_is_not() {
    assert_eq!(on_table("ab", "AB").found(), Vec::new(), "the table does the whole tilt");
    assert_eq!(on_table("b", "B").found(), Vec::new(), "B is the table, and the head stands upright");
    let found = on_table("a", "A").found();
    assert!(found.len() == 1 && found[0].1.contains("at 120.0 degrees"), "B is the head: {found:?}");
}

#[test]
fn undo_a_loaded_file_and_an_old_path_do_not_get_round_the_hold() {
    let mut job = Job::issue("undo", ISSUE, json!({}));
    job.assert_held("P1", "Fanuc");
    let raise = json!({ "name": "P1", "params": over_top(ISSUE) });
    job.c.ok("edit_operation", raise);
    job.c.ok("generate", json!({ "name": "P1" }));
    job.assert_posts("Fanuc");
    job.c.ok("undo", json!({}));
    job.c.ok("undo", json!({}));
    job.assert_held("P1", "Fanuc");

    // The finding is not kept with the path, so a file from before the law has
    // the same content: it is read again when the file opens.
    let file = job.dir.join("job.camproj");
    job.c.ok("save_project", json!({ "path": file.display().to_string() }));
    let saved = std::fs::read_to_string(&file).expect("saved");
    assert!(!saved.contains("TiltedRetract"), "the finding is live only");
    job.c = Client::new();
    job.c.ok("open_project", json!({ "path": file.display().to_string() }));
    job.assert_held("P1", "Fanuc");
}

/// The kinds of the findings that hold the post, each one time.
fn holds(c: &mut Client) -> Vec<String> {
    let v = c.ok("verify", json!({}));
    let rows = v["findings"].as_array().expect("findings").iter().filter(|f| f["blocks_post"] == json!(true));
    let kinds: std::collections::BTreeSet<_> = rows.filter_map(|f| f["kind"].as_str().map(str::to_owned)).collect();
    kinds.into_iter().collect()
}

/// The way up from a side slot at B90 goes through the stock over the slot. This
/// law leaves a tool that stands in the uncut stock to the laws of the path, so
/// they must hold the job. A change that takes the hold away is red here.
#[test]
fn stock_over_a_side_slot_is_held_by_the_laws_of_the_path() {
    // The second slot is in the floor of the first one, which is 30 mm deep. Its
    // clearance is 10 mm inside of the first slot, or 35 mm out of the stock.
    for (tag, clear, want) in [("slot_in", -10.0, &["first_traverse_low", "head_turn_hit", "rapid_in_stock"][..]), ("slot_out", 35.0, &["rapid_in_stock"][..])] {
        let mut job = Job { dir: tmp_dir(&format!("tilted_way_out_{tag}")), c: Client::new() };
        job.c.ok("load_machine", json!({ "builtin": HEAD }));
        job.c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 60.0 }, "origin": [0.0, 0.0, 0.0] }));
        job.tool_with("T16", 45.0);
        let at = |z: f64| json!({ "reference": "fixed", "offset": 30.0 + z });
        // The first slot starts over the top of the block, so its first rapids are clear.
        for (name, width, top, bottom, clear) in [("S1", 20.0, 0.0, -30.0, 35.0), ("S2", 17.0, -30.0, -32.0, clear)] {
            let params = json!({
                "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 90.0, "origin": [30.0, 0.0, 30.0] },
                "a": [0.0, -10.0], "b": [0.0, 10.0], "width": width, "stepdown": 5.0,
                "top_z": at(top), "bottom_z": at(bottom), "retract_z": at(clear), "clearance_z": at(clear)
            });
            job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T16", "name": name, "source": "stock", "params": params }));
            job.c.ok("generate", json!({ "name": name }));
            if name == "S1" {
                assert_eq!(holds(&mut job.c), Vec::<String>::new(), "the first slot alone is clear");
            }
        }
        assert_eq!(holds(&mut job.c), want, "{tag}");
        let why = job.post("Fanuc").expect_err("the way up goes through the stock over the slot");
        assert!(why.contains("S2: "), "{why}");
    }
}

/// The same for a rotary pass over the upper side of a bar in a wide block. It
/// ends beside the bar at less than 90 degrees, with the tip under the top of the
/// block. A clearance in Z that is over the block still stands inside of it at the side.
#[test]
fn a_rotary_pass_that_ends_in_a_wide_block_is_held_by_the_laws_of_the_path() {
    let dir = tmp_dir("tilted_way_out_rotary");
    let far = ([190.0, 190.0, -30.0], [195.0, 195.0, -20.0]);
    let mut c = super::fixture_fixed::tilting_bar_clamp_job(&dir, HEAD, far, true, "rotary_parallel");
    let definition = json!({
        "kind": "ball_nose", "diameter": 6.0, "corner_r": 3.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0,
        "width": 0.0, "flute_len": 60.0, "shank_d": 6.0, "shank_len": 20.0, "holder_d": 30.0, "holder_len": 30.0,
        "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 2
    });
    c.ok("add_tool", json!({ "name": "BN6L", "definition": definition }));
    c.ok("set_tool", json!({ "operation": "R1", "tool": "BN6L" }));
    c.ok("set_stock", json!({ "box": { "dx": 30.0, "dy": 50.0, "dz": 23.0 }, "origin": [0.0, 0.0, -12.0] }));
    // A clearance radius inside of the block is refused before a path is made.
    let radius = json!({ "clearance_r": { "source": "absolute", "offset": 14.0 } });
    let why = c.refused("edit_operation", json!({ "name": "R1", "params": radius }));
    assert!(why.contains("Clearance radius") && why.contains("inside the work"), "{why}");

    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "clearance_r": null, "retract_r": null, "top_r": null, "bottom_r": null,
        "clearance_z": at(16.0), "retract_z": at(14.0), "top_z": at(11.0), "bottom_z": at(2.0)
    });
    c.ok("edit_operation", json!({ "name": "R1", "params": params }));
    c.ok("generate", json!({ "name": "R1" }));
    // The turn to the first pose goes through the block too (#9914).
    assert_eq!(holds(&mut c), ["post_gate", "rapid_in_stock"]);
    let v = c.ok("verify", json!({}));
    let gate: Vec<_> = v["findings"].as_array().expect("findings").iter().filter(|f| f["kind"] == json!("post_gate")).collect();
    assert!(gate.len() == 1 && gate[0]["gate_kind"] == json!("rotary_turn"), "{gate:?}");
    let nc = dir.join("out.nc");
    let why = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(why.contains("goes through the stock on that turn") && !nc.exists(), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
