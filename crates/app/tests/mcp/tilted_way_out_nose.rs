//! #10026: the spindle nose goes up with the tool. A head far past upright and a
//! short tool put the nose under the block, so the Z retract takes it through the
//! metal while the tool, the shank and the holder are clear.
//!
//! The job is the one of the review of PR #9885: a slot across a block of 60 mm, on
//! the built-in tilting head with more travel. The nose is read a second time here,
//! from the posted position, by a sampler that shares no code with the law.
//! Provenance: our own numbers, from that review.
//!
//! Gate map (M4.4): covers app::operation (tilted_retract), app::fixture_housing,
//! sim::verify (way_out).

use super::*;

/// The nose of the built-in head: diameter and length, mm.
const NOSE: (f64, f64) = (90.0, 110.0);
/// The end mill: flute, shank and holder, mm.
const TOOL_LEN: f64 = 25.0 + 15.0 + 30.0;

/// The built-in head with A and B to 185 degrees; with no nose if `bare`.
fn write_head(path: &Path, bare: bool) {
    let text = include_str!("../../../../assets/machines/tilthead.mch");
    let mut m: Value = serde_json::from_str(text).expect("mch");
    let a = &mut m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"][0];
    let travel = json!({ "min": -185.0, "max": 185.0 });
    a["travel"] = travel.clone();
    a["parts"][0]["travel"] = travel;
    let spindle = a["parts"][0]["parts"][0]["spindle"].as_object_mut().expect("spindle");
    let size = [spindle["body_diameter"].as_f64(), spindle["body_length"].as_f64()];
    assert_eq!(size, [Some(NOSE.0), Some(NOSE.1)], "fixture: the size of the built-in nose");
    if bare {
        spindle.remove("body_diameter");
        spindle.remove("body_length");
    }
    m["general"]["model"] = json!("FAR TILT HEAD");
    std::fs::write(path, m.to_string()).expect("write mch");
}

/// The slot of the review at `b_deg` with its clearance at `clear`.
fn slot(b_deg: f64, clear: f64, bare: bool) -> Job {
    slot_in("stock", b_deg, clear, bare)
}

/// [`slot`] in the "stock", or in a "part" that is the same block.
fn slot_in(source: &str, b_deg: f64, clear: f64, bare: bool) -> Job {
    let tag = format!("nose_{source}_{b_deg:.0}_{clear:.0}_{bare}");
    let mut job = Job { dir: tmp_dir(&format!("tilted_way_out_{tag}")), c: Client::new() };
    let mch = job.dir.join("head.mch");
    write_head(&mch, bare);
    job.c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    job.c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 60.0 }, "origin": [0.0, 0.0, 0.0] }));
    if source == "part" {
        let stl = job.dir.join("part.stl");
        write_box(&stl, [-30.0, -30.0, 0.0], [30.0, 30.0, 60.0]);
        job.c.ok("import_model", json!({ "path": stl.display().to_string() }));
        job.c.ok("set_stock", json!({ "from_model": "part" }));
    }
    let definition = json!({
        "kind": "end_mill", "diameter": 10.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0,
        "width": 0.0, "flute_len": 25.0, "shank_d": 10.0, "shank_len": 15.0, "holder_d": 30.0, "holder_len": 30.0,
        "material_group": "aluminum", "rpm": 6000.0, "feed": 600.0, "tool_material": "carbide", "flutes": 4
    });
    job.c.ok("add_tool", json!({ "name": "T10", "definition": definition }));
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": b_deg, "origin": [30.0, 0.0, 0.0] },
        "a": [-40.0, 0.0], "b": [40.0, 0.0], "width": 11.0, "stepdown": 2.0,
        "top_z": at(0.0), "bottom_z": at(-2.0), "clearance_z": at(clear), "retract_z": at(clear)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T10", "name": "P1", "source": source, "params": params }));
    job.c.ok("generate", json!({ "name": "P1" }));
    job
}

/// The last posted X, Y and Z before Z goes home.
fn last_posted(nc: &str) -> P {
    let mut at = [f64::NAN; 3];
    let body = &nc[..nc.rfind("G28 Z0").expect("Z goes home")];
    for word in body.lines().filter(|l| !l.contains("G28") && !l.starts_with('(')).flat_map(str::split_whitespace) {
        for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate() {
            if let Some(v) = word.strip_prefix(letter).and_then(|v| v.parse().ok()) {
                at[k] = v;
            }
        }
    }
    assert!(at.iter().all(|v| v.is_finite()), "{nc}");
    at
}

/// Is a point of the nose, 0.5 mm inside of its skin, under the top of the block?
fn nose_goes_through(tip: P, b_deg: f64) -> bool {
    let (s, c) = b_deg.to_radians().sin_cos();
    let r_in = NOSE.0 / 2.0 - 0.5;
    (1..220).any(|i| {
        let along = TOOL_LEN + 0.5 * f64::from(i);
        (0..=45).any(|j| {
            let r = r_in * f64::from(j) / 45.0;
            (0..360).any(|deg| {
                let (v, u) = f64::from(deg).to_radians().sin_cos();
                // Across the tool: (cos B, 0, -sin B) and Y.
                let p = [tip[0] + along * s + r * u * c, tip[1] + r * v, tip[2] + along * c - r * u * s];
                p[0].abs() < 30.0 && p[1].abs() < 30.0 && p[2] < 60.0
            })
        })
    })
}

#[test]
fn a_nose_that_goes_up_through_the_block_holds_the_post() {
    // Each clearance is over the block, so the first rapids are clear (#9727).
    for (b_deg, clear) in [(165.0, 65.0), (165.0, 80.0), (170.0, 65.0), (170.0, 100.0)] {
        // With no stated nose the job posts as before: only the nose is in the way.
        let nc = slot(b_deg, clear, true).assert_posts("Fanuc");
        assert!(nose_goes_through(last_posted(&nc), b_deg), "fixture: B{b_deg} clearance {clear}: {:?}", last_posted(&nc));

        let mut job = slot(b_deg, clear, false);
        let found = job.found();
        assert!(found.len() == 1 && found[0].0.contains("P1"), "B{b_deg} clearance {clear}: {found:?}");
        assert!(found[0].1.contains("goes through the stock that stands"), "{found:?}");
        let why = job.post("Fanuc").expect_err("the nose goes through the block");
        assert!(why.contains("P1") && why.contains("straight up"), "{why}");
    }
}

#[test]
fn a_clearance_that_takes_the_nose_out_posts() {
    let bare = slot(160.0, 65.0, true).assert_posts("Fanuc");
    assert!(!nose_goes_through(last_posted(&bare), 160.0), "fixture: the nose is clear");
    assert_eq!(slot(160.0, 65.0, false).assert_posts("Fanuc"), bare, "the program does not change");
}

/// The coverage line of `verify`.
fn not_judged(job: &mut Job) -> String {
    let v = job.c.ok("verify", json!({}));
    v["gate"]["not_judged"].as_str().unwrap_or_default().to_owned()
}

/// A machine that states no nose is read as before, and the line says what was not read.
#[test]
fn a_way_up_that_is_read_without_the_nose_is_named() {
    const WAY_UP: &str = "a Z retract with the head tilted is also read without the spindle nose against the part and the stock";
    let bare = not_judged(&mut slot(170.0, 25.0, true));
    assert!(bare.contains("spindle housing not checked against the workholding") && bare.contains(WAY_UP), "{bare}");
    let stated = not_judged(&mut slot(160.0, 60.0, false));
    assert!(!stated.contains("Z retract"), "the nose was read: {stated}");
    // The same machine with an operation that does not lean.
    let upright = not_judged(&mut slot(0.0, 15.0, true));
    assert!(upright.contains("spindle housing not checked") && !upright.contains("Z retract"), "{upright}");
}

/// Takes the size of the spindle nose out of a machine file.
fn strip_nose(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("body_diameter");
            o.remove("body_length");
            o.values_mut().for_each(strip_nose);
        }
        Value::Array(a) => a.iter_mut().for_each(strip_nose),
        _ => {}
    }
}

/// Where the table makes the whole tilt the head stands upright, so no such way up is named. A head beside a table is named.
#[test]
fn a_table_that_makes_the_whole_tilt_has_no_way_up_with_the_head_tilted() {
    for (letters, tilted) in [("AB", false), ("B", false), ("A", true)] {
        let line = not_judged(&mut on_table_with(&format!("nose_{letters}"), letters, strip_nose));
        assert!(line.contains("spindle housing not checked against the workholding"), "fixture: {letters}: {line}");
        assert_eq!(line.contains("Z retract with the head tilted"), tilted, "{letters}: {line}");
    }
}

/// The slot of `a_clearance_that_takes_the_nose_out_posts`, with an upright slot ahead that a folder cuts two times, `apart` mm along X.
fn beside_a_folder(apart: f64, bare: bool) -> Job {
    let mut job = slot(160.0, 65.0, bare);
    job.c.ok("delete_operation", json!({ "name": "P1" }));
    let at = |z: f64| json!({ "reference": "fixed", "offset": z });
    let params = json!({
        "a": [-15.0, -36.0], "b": [-15.0, 36.0], "width": 11.0, "stepdown": 2.0,
        "top_z": at(60.0), "bottom_z": at(58.0), "clearance_z": at(80.0), "retract_z": at(70.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T10", "name": "W", "source": "stock", "params": params }));
    let params = json!({
        "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 160.0, "origin": [30.0, 0.0, 0.0] },
        "a": [-40.0, 0.0], "b": [40.0, 0.0], "width": 11.0, "stepdown": 2.0,
        "top_z": at(0.0), "bottom_z": at(-2.0), "clearance_z": at(65.0), "retract_z": at(65.0)
    });
    job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T10", "name": "P1", "source": "stock", "params": params }));
    job.c.ok("create_pattern_folder", json!({ "pattern": { "type": "linear", "dir": [1.0, 0.0], "count": 2, "spacing": apart }, "members": ["W"] }));
    for name in ["W", "P1"] {
        job.c.ok("generate", json!({ "name": name }));
    }
    job
}

/// Two places of a folder on one block show no second block, for the nose and for the tool. At 70 mm the second place is past the end of
/// the block, so a second block stands there, over the tool.
#[test]
fn a_folder_on_one_block_puts_no_second_block_over_the_way_up() {
    for bare in [false, true] {
        let mut one = beside_a_folder(25.0, bare);
        assert_eq!(one.found(), Vec::new(), "one block, no stated nose: {bare}");
        one.assert_posts("Fanuc");
        let found = beside_a_folder(70.0, bare).found();
        assert!(found.len() == 1 && found[0].0.contains("P1") && found[0].1.contains("goes through the stock that stands"), "{bare}: {found:?}");
    }
}

/// The slot at B160 with its clearance out of the block, and a clamp that only the far
/// end of the nose comes to: at the end of the holder's own rise it is not there yet.
#[test]
fn a_high_clamp_that_only_the_end_of_the_nose_meets_holds_the_post() {
    let clamp = |x: f64, bare: bool| {
        let mut job = slot_in("stock", 160.0, 62.0, bare);
        let stl = job.dir.join("clamp.stl");
        // Its top is under the clearance, for the upright tool of the first rapids (#9727).
        write_box(&stl, [x, -10.0, 40.0], [x + 20.0, 10.0, 60.0]);
        job.c.ok("import_model", json!({ "path": stl.display().to_string() }));
        job.c.ok("add_fixture", json!({ "model": "clamp" }));
        job.c.ok("generate", json!({ "name": "P1" }));
        job
    };
    let tip = last_posted(&clamp(143.0, true).assert_posts("Fanuc"));
    assert!((tip[0] - 51.2).abs() < 0.5 && (tip[2] + 58.3).abs() < 1.5, "fixture: the last tip {tip:?}");
    let found = clamp(143.0, false).found();
    assert!(found.len() == 1 && found[0].1.contains("strikes a fixture"), "{found:?}");
    assert_eq!(clamp(143.0, true).found(), Vec::new(), "only the nose is in the way");
    assert_eq!(clamp(181.0, false).found(), Vec::new(), "the clamp is past the nose");
}

/// A side slot at B90 deep in a wide block: the tool stands in the uncut stock, and the
/// nose is over the floor that three upright slots ahead leave. Its lowest line is at
/// Z 17. Other laws hold the two jobs too, so only the finding of this law is read.
#[test]
fn a_nose_over_the_floor_of_a_cut_ahead_is_read_where_the_tool_stands_in_the_block() {
    let found = |floor: f64| {
        let mut job = slot_in("stock", 90.0, 5.0, false);
        job.c.ok("delete_operation", json!({ "name": "P1" }));
        job.c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 60.0, "dz": 70.0 }, "origin": [0.0, 0.0, 0.0] }));
        job.tool_with("T9", 90.0);
        let at = |z: f64| json!({ "reference": "fixed", "offset": z });
        // From the wall at X -45 out over the +X side of the block, each over the next.
        for (name, x) in [("W1", -25.0), ("W2", 9.5), ("W3", 44.5)] {
            let params = json!({
                "a": [x, -34.0], "b": [x, 34.0], "width": 40.0, "stepdown": 10.0, "stepover": 6.0,
                "top_z": at(71.0), "bottom_z": at(floor), "clearance_z": at(100.0), "retract_z": at(90.0)
            });
            job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T9", "name": name, "source": "stock", "params": params }));
            job.c.ok("generate", json!({ "name": name }));
        }
        let params = json!({
            "tilt": { "basis_version": 1, "a_deg": 0.0, "b_deg": 90.0, "origin": [-45.0, 0.0, 62.0] },
            "a": [-10.0, 0.0], "b": [10.0, 0.0], "width": 11.0, "stepdown": 2.0,
            "top_z": at(62.0), "bottom_z": at(60.0), "clearance_z": at(67.0), "retract_z": at(67.0)
        });
        job.c.ok("add_operation", json!({ "kind": "slot", "tool": "T10", "name": "P1", "source": "stock", "params": params }));
        job.c.ok("generate", json!({ "name": "P1" }));
        job.found()
    };
    let held = found(25.0);
    assert!(held.len() == 1 && held[0].0.contains("P1") && held[0].1.contains("goes through the stock that stands"), "{held:?}");
    assert_eq!(found(10.0), Vec::new(), "the cuts ahead clear the nose");
}

/// The part is read before the stock, so the text names the part.
#[test]
fn a_nose_that_goes_up_through_the_part_holds_the_post() {
    let text = |bare| slot_in("part", 170.0, 25.0, bare).found();
    assert!(text(true).is_empty(), "the tool is clear of the part: {:?}", text(true));
    let found = text(false);
    assert!(found.len() == 1 && found[0].1.contains("goes through the part"), "{found:?}");
}
