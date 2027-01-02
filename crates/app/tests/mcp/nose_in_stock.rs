//! #10179: the spindle nose against the stock while the tool cuts. The job of the issue is a short tool on the floor of a deep
//! channel: the nose is wider than the channel, and it went 22 mm into the two walls in a program that posted.
//!
//! Each wrong job here has a right one beside it that differs in one number. The programs of the right jobs do not change: the
//! same job on a machine with no stated nose, which this law cannot hold, gives the same text.
//! Provenance: our own numbers, from the issue.
//!
//! Gate map (M4.4): covers app::operation (nose_in_stock), app::posting, app::mcp::job (verify), sim::verify (nose_cut).

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Client, tmp_dir};

#[path = "nose_in_stock/whole_move.rs"] mod whole_move;
#[path = "nose_in_stock/folders.rs"] mod folders;
#[path = "nose_in_stock/each_copy.rs"] mod each_copy;
#[path = "nose_in_stock/kept.rs"] mod kept;

const KIND: &str = "nose_in_stock";
const LINE: &str = "spindle nose not checked against the stock while the tool cuts";

/// What the machine file states of its spindle.
#[derive(Clone, Copy, PartialEq)]
enum Nose {
    Whole,
    /// `body_nose_only`: a wider head is over the nose.
    Only,
    /// No size at all.
    No,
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
    /// A block of `size` with its top at the last one, on the built-in tilting head with `nose` of 90 x `len`.
    fn new(tag: &str, nose: Nose, len: f64, size: [f64; 3]) -> Self {
        let mut job = Self { dir: tmp_dir(&format!("nose_in_stock_{tag}")), c: Client::new() };
        let text = include_str!("../../../../assets/machines/tilthead.mch");
        let mut m: Value = serde_json::from_str(text).expect("mch");
        let head = &mut m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"][0]["parts"][0]["parts"][0];
        let spindle = head["spindle"].as_object_mut().expect("spindle");
        assert_eq!([&spindle["body_diameter"], &spindle["body_length"]].map(Value::as_f64), [Some(90.0), Some(110.0)], "fixture");
        spindle.insert("body_length".into(), json!(len));
        match nose {
            Nose::Whole => {}
            Nose::Only => {
                spindle.insert("body_nose_only".into(), json!(true));
            }
            Nose::No => {
                spindle.remove("body_diameter");
                spindle.remove("body_length");
            }
        }
        m["general"]["model"] = json!("NOSE HEAD");
        let mch = job.dir.join("head.mch");
        std::fs::write(&mch, m.to_string()).expect("write mch");
        job.c.ok("load_machine", json!({ "path": mch.display().to_string() }));
        job.c.ok("set_stock", json!({ "box": { "dx": size[0], "dy": size[1], "dz": size[2] }, "origin": [0.0, 0.0, 0.0] }));
        // 160 mm from the tip to the nose: over the stock at each depth here.
        job.tool("LONG", "end_mill", 20.0, [95.0, 30.0, 35.0]);
        job
    }

    /// `lens`: flute, shank and holder.
    fn tool(&mut self, name: &str, kind: &str, d: f64, lens: [f64; 3]) {
        let tip = if kind == "drill" { 118.0 } else { 0.0 };
        let definition = json!({
            "kind": kind, "diameter": d, "corner_r": 0.0, "tip_angle": tip, "pitch": 0.0, "nose_radius": 0.0,
            "width": 0.0, "flute_len": lens[0], "shank_d": d, "shank_len": lens[1], "holder_d": 30.0, "holder_len": lens[2],
            "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 4
        });
        self.c.ok("add_tool", json!({ "name": name, "definition": definition }));
    }

    fn op(&mut self, kind: &str, tool: &str, name: &str, z: [f64; 2], more: Value) {
        let at = |z: f64| json!({ "reference": "fixed", "offset": z });
        let mut params = json!({ "top_z": at(z[0]), "bottom_z": at(z[1]), "clearance_z": at(130.0), "retract_z": at(125.0) });
        for (k, v) in more.as_object().expect("an object") {
            params[k] = v.clone();
        }
        self.c.ok("add_operation", json!({ "kind": kind, "tool": tool, "name": name, "source": "stock", "params": params }));
        self.c.ok("generate", json!({ "name": name }));
    }

    /// A slot along Y at `x`, from edge to edge.
    fn slot(&mut self, tool: &str, name: &str, x: f64, width: f64, z: [f64; 2]) {
        self.op("slot", tool, name, z, json!({ "a": [x, -80.0], "b": [x, 80.0], "width": width, "stepdown": 5.0 }));
    }

    /// (operation, message) of each finding of the law, and the coverage text.
    fn verify(&mut self) -> (Vec<(String, String)>, String) {
        let v = self.c.ok("verify", json!({}));
        let text = |f: &Value, key: &str| f[key].as_str().unwrap_or_default().to_owned();
        let mine: Vec<&Value> = v["findings"].as_array().expect("findings").iter().filter(|f| f["kind"] == json!(KIND)).collect();
        assert!(mine.iter().all(|f| f["blocks_post"] == json!(true)), "{mine:?}");
        (mine.iter().map(|f| (text(f, "op"), text(f, "message"))).collect(), v["gate"]["not_judged"].to_string())
    }

    fn post(&mut self) -> Result<String, String> {
        let nc = self.dir.join("out.nc");
        let _ = std::fs::remove_file(&nc);
        let (err, body) = self.c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
        assert_eq!(nc.exists(), !err, "a refused post writes nothing: {body}");
        if err { Err(body.to_string()) } else { Ok(std::fs::read_to_string(&nc).expect("program")) }
    }

    /// `op` alone is held, `deep` mm in the stock, and the post refuses with the way out.
    fn assert_held(&mut self, op: &str, deep: &str) {
        let (found, line) = self.verify();
        assert!(found.len() == 1 && found[0].0.contains(op), "one finding, on {op}: {found:?}");
        assert!(found[0].1.contains(&format!("the spindle nose goes {deep} mm into the stock")), "{found:?}");
        assert!(!line.contains(LINE), "it was read: {line}");
        let why = self.post().expect_err("the nose is in the stock");
        for text in [op, "spindle nose", &format!("at least {deep} mm longer")] {
            assert!(why.contains(text), "{text}: {why}");
        }
    }

    /// No finding and no line about the nose.
    fn assert_right(&mut self) -> String {
        let (found, line) = self.verify();
        assert!(found.is_empty(), "{found:?}");
        assert!(!line.contains(LINE), "{line}");
        self.post().unwrap_or_else(|why| panic!("must post: {why}"))
    }

    /// No finding; the line names `op` and has `why`. The job posts.
    fn assert_named(&mut self, op: &str, why: &str) -> String {
        let (found, line) = self.verify();
        assert!(found.is_empty(), "{found:?}");
        assert!([LINE, op, why].iter().all(|t| line.contains(t)), "{why}: {line}");
        self.post().unwrap_or_else(|why| panic!("must post: {why}"))
    }
}

/// The two slots of the issue: a channel of `width`, and `more` mm on the shank of the short tool, which is 70 mm to the nose.
fn channel(tag: &str, nose: Nose, width: f64, more: f64) -> Job {
    let mut job = Job::new(tag, nose, 110.0, [100.0, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0 + more, 30.0]);
    job.slot("LONG", "C1", 0.0, width, [100.0, 10.0]);
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    job
}

/// How deep the nose goes into the walls X +-`half` of the channel, read from the text of the program by a walk that shares no code
/// with the law: `reach` is the length from the tip to the nose. The last tool of the program is the one that is read.
fn deepest(nc: &str, half: f64, reach: f64) -> f64 {
    let after = nc.rfind("M06").or_else(|| nc.rfind("M6")).expect("a tool change");
    let (mut at, mut deep) = ([f64::NAN; 3], f64::NEG_INFINITY);
    for line in nc[after..].lines().filter(|l| !l.contains("G28") && !l.contains("G53") && !l.starts_with('(')) {
        for word in line.split_whitespace() {
            for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                if let Some(v) = word.strip_prefix(letter).and_then(|v| v.parse().ok()) {
                    at[k] = v;
                }
            }
        }
        // The nearest point of the two walls, which stand from Y -60 to 60.
        let out = (at[1].abs() - 60.0).max(0.0);
        if at.iter().all(|v| v.is_finite()) && (half - at[0].abs()).max(0.0).hypot(out) < 45.0 {
            deep = deep.max(100.0 - at[2] - reach);
        }
    }
    deep
}

#[test]
fn the_nose_in_the_walls_of_the_channel_holds_the_post() {
    // The program that posts where no nose is stated has the nose in the two walls.
    for (tag, width, more, deep) in [("walk", 60.0, 0.0, 22.0), ("walk_long", 60.0, 22.0, 0.0)] {
        let nc = channel(tag, Nose::No, width, more).post().expect("only the nose is in the way");
        assert!((deepest(&nc, width / 2.0, 70.0 + more) - deep).abs() < 1e-6, "{tag}: {nc}");
    }
    assert!(deepest(&channel("walk_wide", Nose::No, 92.0, 0.0).post().expect("a post"), 46.0, 70.0) < 0.0);
    channel("issue", Nose::Whole, 60.0, 0.0).assert_held("C2", "22.0");
}

#[test]
fn a_long_tool_and_a_wide_channel_post_the_same_program() {
    // The finding asks for 22.0 mm more, and 22.0 mm more is enough.
    for (tag, width, more) in [("long", 60.0, 22.0), ("wide", 92.0, 0.0)] {
        let nc = channel(tag, Nose::Whole, width, more).assert_right();
        assert_eq!(channel(&format!("{tag}_bare"), Nose::No, width, more).post().expect("no nose, no hold"), nc, "{tag}");
    }
    channel("almost_long", Nose::Whole, 60.0, 21.0).assert_held("C2", "1.0");
    channel("almost_wide", Nose::Whole, 88.0, 0.0).assert_held("C2", "22.0");
}

/// A wall that an earlier operation took away is no wall, and one that a later operation takes away still stands.
#[test]
fn only_the_cuts_ahead_make_room() {
    let walls = |job: &mut Job, name: &str| {
        let at = json!({ "reference": "fixed", "offset": 75.0 });
        job.c.ok("add_operation", json!({ "kind": "face", "tool": "LONG", "name": name, "source": "stock", "params": { "cut_z": at, "stepdown": 5.0 } }));
        job.c.ok("generate", json!({ "name": name }));
    };
    let mut job = Job::new("ahead", Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
    job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
    job.slot("LONG", "C1", 0.0, 60.0, [100.0, 10.0]);
    walls(&mut job, "LOWER");
    job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
    job.assert_right();

    let mut job = channel("after", Nose::Whole, 60.0, 0.0);
    walls(&mut job, "LOWER");
    let (found, _) = job.verify();
    assert!(found.len() == 1 && found[0].0.contains("C2"), "{found:?}");
}

/// A deep step at the side of the block: the nose goes past the edge, and only the side to the block counts.
#[test]
fn a_nose_past_the_edge_of_the_stock_is_clear() {
    let step = |tag: &str, x: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        // The +X side is cut away to X 0 down to Z 10.
        for (i, at) in [40.0, 25.0, 10.0].into_iter().enumerate() {
            job.slot("LONG", &format!("S{i}"), at, 20.0, [100.0, 10.0]);
        }
        job.slot("T10", "C2", x, 11.0, [10.0, 8.0]);
        job
    };
    step("edge_clear", 46.0).assert_right();
    step("edge_in", 40.0).assert_held("C2", "22.0");
}

/// The second place: a closed pocket and a drilled hole are read by the same law.
#[test]
fn a_closed_pocket_and_a_drilled_hole_are_read() {
    // Two slots that end in the block: a pocket with a wall all round it.
    let pocket = |tag: &str, width: f64, more: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [160.0, 160.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0 + more, 30.0]);
        let closed = |width: f64| json!({ "a": [0.0, -10.0], "b": [0.0, 10.0], "width": width, "stepdown": 5.0 });
        job.op("slot", "LONG", "P1", [100.0, 20.0], closed(width));
        job.op("slot", "T10", "P2", [20.0, 15.0], closed(11.0));
        job
    };
    pocket("pocket", 60.0, 0.0).assert_held("P2", "15.0");
    pocket("pocket_long", 60.0, 15.0).assert_right();
    pocket("pocket_wide", 92.0, 0.0).assert_right();

    // A hole in the floor of the channel: in the uncut block the flute rule refuses a hole this deep.
    let hole = |tag: &str, more: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.tool("D8", "drill", 8.0, [60.0, 5.0 + more, 20.0]);
        job.slot("LONG", "C1", 0.0, 60.0, [100.0, 10.0]);
        let at = json!([{ "xy": [0.0, 0.0], "radius": 4.0, "entry_z": 10.0, "floor_z": 5.0, "through": false, "stepped": false }]);
        job.op("drill", "D8", "H1", [10.0, 5.0], json!({ "holes": at }));
        job
    };
    hole("hole", 0.0).assert_held("H1", "10.0");
    hole("hole_long", 10.0).assert_right();
}

/// A fin that two cuts leave between them is metal, also where it is thinner than a cell of the first read.
#[test]
fn a_thin_fin_beside_the_channel_is_met() {
    let fin = |tag: &str, thick: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        job.slot("LONG", "C1", 0.0, 60.0, [100.0, 10.0]);
        job.slot("LONG", "S1", -40.0, 20.5, [100.0, 10.0]);
        job.slot("LONG", "S2", 40.25 + thick, 20.5, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job
    };
    for tenth in [2, 3, 4, 5] {
        fin(&format!("fin_{tenth}"), 0.1 * f64::from(tenth)).assert_held("C2", "22.0");
    }
    fin("no_fin", -0.5).assert_right();
}

/// The channel is cut in one setup and the short slot in the next, which takes the stock over or has a block of its own.
#[test]
fn the_stock_of_the_setup_before_is_read() {
    let two = |tag: &str, source: &str, width: f64| {
        let mut job = Job::new(tag, Nose::Whole, 110.0, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        job.c.ok("add_setup", json!({ "name": "S1" }));
        job.slot("LONG", "C1", 0.0, width, [100.0, 10.0]);
        job.c.ok("add_setup", json!({ "name": "S2", "datum_from": "S1" }));
        job.c.ok("set_setup_stock_source", json!({ "setup": "S2", "source": source }));
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job.verify()
    };
    let (found, _) = two("setups", "from_previous", 60.0);
    assert!(found.len() == 1 && found[0].0.contains("C2") && found[0].1.contains("goes 22.0 mm"), "{found:?}");
    let (found, line) = two("setups_wide", "from_previous", 92.0);
    assert!(found.is_empty() && !line.contains(LINE), "{found:?} {line}");
    let (found, _) = two("setups_own", "own", 60.0);
    assert!(found.len() == 1 && found[0].0.contains("C2"), "{found:?}");
    // The setup states a whole block, and the program cut that block before.
    let (found, line) = two("setups_own_wide", "own", 92.0);
    assert!(found.is_empty() && line.contains(LINE) && line.contains("an earlier setup in the same hold cut the stock (C2)"), "{found:?} {line}");
}

/// A cut that is not in the program makes no room: the walls that it took away stand.
#[test]
fn a_suppressed_cut_ahead_is_not_taken_as_clear() {
    let mut job = channel("suppressed", Nose::Whole, 92.0, 0.0);
    job.c.ok("set_operation_suppressed", json!({ "name": "C1", "suppressed": true }));
    let (found, line) = job.verify();
    assert!(found.is_empty() && line.contains(LINE) && line.contains("suppressed C1"), "{found:?} {line}");
    job.post().expect_err("the post gate names the cut that is gone");
    let mut job = channel("suppressed_narrow", Nose::Whole, 60.0, 0.0);
    job.c.ok("set_operation_suppressed", json!({ "name": "C1", "suppressed": true }));
    let (found, _) = job.verify();
    assert!(found.len() == 1 && found[0].0.contains("C2"), "more stock stands than before: {found:?}");
}

/// Each place of a pattern folder is read as every other operation.
#[test]
fn a_copy_in_a_pattern_folder_is_read() {
    let folder = |tag: &str, width: f64, dir: [u8; 2], spacing: f64| {
        let mut job = channel(tag, Nose::Whole, width, 0.0);
        let pattern = json!({ "type": "linear", "dir": dir, "count": 2, "spacing": spacing });
        job.c.ok("create_pattern_folder", json!({ "pattern": pattern, "members": ["C2"] }));
        job.c.ok("generate", json!({}));
        job.verify()
    };
    let (found, _) = folder("folder", 60.0, [0, 1], 30.0);
    assert!(found.len() == 1 && found[0].0.contains("C2"), "{found:?}");
    let (found, line) = folder("folder_along", 92.0, [0, 1], 30.0);
    assert!(found.is_empty() && !line.contains(LINE), "{found:?} {line}");
    // 5 mm across the channel is 4 mm in the wall.
    let (found, line) = folder("folder_across", 92.0, [1, 0], 5.0);
    assert!(found.len() == 1 && found[0].1.contains("goes 22.0 mm"), "{found:?} {line}");
}

/// Where the nose is not read the coverage text says so, and says it for no other job.
#[test]
fn a_nose_that_is_not_read_is_named() {
    let why = "machine 'NOSE HEAD' states no spindle body diameter and length";
    channel("bare", Nose::No, 60.0, 0.0).assert_named("C2", why);
    channel("bare_long", Nose::No, 60.0, 22.0).assert_right();

    // The nose is 15 mm long and in a wide channel, and the head over it starts at Z 93.
    let head = |tag: &str, len: f64| {
        let mut job = Job::new(tag, Nose::Only, len, [100.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        job.slot("LONG", "C1", 0.0, 92.0, [100.0, 10.0]);
        job.slot("T10", "C2", 0.0, 11.0, [10.0, 8.0]);
        job
    };
    head("head", 15.0).assert_named("C2", "the head above it goes under the top of the stock");
    head("head_over", 23.0).assert_right();

    // The same channel, and the tool leans 5 degrees in it.
    let mut job = channel("leans", Nose::Whole, 60.0, 22.0);
    leaning_slot(&mut job, 5.0, [0.0, 0.0, 8.0]);
    let (found, line) = job.verify();
    assert!(found.is_empty() && line.contains(LINE) && line.contains(LEANS), "{found:?} {line}");
}

const LEANS: &str = "the tool leans or the part turns (C3)";

/// `C3`: a slot along Y through `origin`, 2 mm deep, with the tool `deg` over to +X.
/// The two ends and the heights count from the work zero, not from `origin`.
fn leaning_slot(job: &mut Job, deg: f64, origin: [f64; 3]) {
    let tilt = json!({ "basis_version": 1, "a_deg": 0.0, "b_deg": deg, "origin": origin });
    job.op("slot", "T10", "C3", [origin[2], origin[2] - 2.0], json!({
        "tilt": tilt, "a": [origin[0], -80.0], "b": [origin[0], 80.0], "width": 11.0, "stepdown": 2.0
    }));
}

/// The middle of the face is over the block and its low side can be in it. Where no width is stated, a tool that leans is named as long
/// as one can reach, and a longer tool that none can reach is not.
#[test]
fn a_leaning_tool_with_no_stated_width_over_it_is_named() {
    // The tip is at Z 6, and the far corner of the block 98 mm along the tool. The face is at 96 mm and at 110 mm.
    for (tag, more, named) in [("bare_leans", 26.0, true), ("bare_leans_long", 40.0, false)] {
        let mut job = channel(tag, Nose::No, 60.0, more);
        leaning_slot(&mut job, 5.0, [0.0, 0.0, 8.0]);
        let (found, line) = job.verify();
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(line.contains(LINE) && line.contains(LEANS), named, "{tag}: {line}");
    }
    // The stated nose is 8 mm over a wide block, and the head over the nose has no width.
    for (tag, nose, named) in [("head_leans", Nose::Only, true), ("whole_leans", Nose::Whole, false)] {
        let mut job = Job::new(tag, nose, 110.0, [400.0, 120.0, 100.0]);
        job.tool("T10", "end_mill", 10.0, [25.0, 15.0, 30.0]);
        leaning_slot(&mut job, 45.0, [-150.0, 0.0, 92.0]);
        let (found, line) = job.verify();
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(line.contains(LINE) && line.contains(LEANS), named, "{tag}: {line}");
    }
}
