//! #9837: a setup states that its WCS origin is off the A centerline, and
//! an operation tilts. A post that writes no tool tip control turns the
//! program about the work offset's Y0 Z0, so the cut lands beside the
//! part: the post is refused by name and writes no file. An offset along
//! the line, an upright operation and a post that controls the tool tip
//! stay as they were.
//! Provenance: our own tests over our own MCP contract; the job is the
//! issue's (a bar of diameter 22 on X, faced at A90), the figures are
//! plain rigid body geometry.
//!
//! Gate map: covers app::posting (pivot_line, swing_pivot), app::mcp::rotary_tools
//! (set_setup_wcs_from_pivot), post::dialect (script_voice).

use super::{tmp_dir, Client};
use serde_json::{json, Value};
use std::path::Path;

const OFF_LINE: &str = "WCS origin off the rotary line";

/// The file of each shipped machine with an A that turns the work, and its
/// own post.
pub(super) const A_POSTS: [(&str, &str); 6] = [
    ("linuxcnc-4axis", "LinuxCNC"),
    ("grbl-4axis", "Grbl 1.1"),
    ("fluidnc-4axis", "FluidNC"),
    ("grblhal-4axis", "grblHAL"),
    ("haas-vf2-hrt210", "Haas"),
    ("tormach-770mx-microarc4", "Tormach PathPilot"),
];

/// The shipped machine file `stem`, changed by `edit`, as the argument of
/// `load_machine`.
pub(super) fn machine(dir: &Path, stem: &str, edit: impl Fn(&mut Value)) -> Value {
    let from = format!("{}/../../assets/machines/{stem}.mch", env!("CARGO_MANIFEST_DIR"));
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(from).expect("machine")).expect("json");
    edit(&mut m);
    let to = dir.join(format!("{stem}.mch"));
    std::fs::write(&to, m.to_string()).expect("write machine");
    json!({ "path": to.display().to_string() })
}

/// The templates of the Grbl family leave the distance from the spindle
/// nose to the A line for the user to measure: state one where none is.
pub(super) fn calibrate(part: &mut Value) {
    if part["type"] == json!("rotary") && part["nose_to_axis"].is_null() {
        part["nose_to_axis"] = json!(250.0);
    }
    for child in part["parts"].as_array_mut().into_iter().flatten() {
        calibrate(child);
    }
}

/// The issue's job on `machine`: the bar on X from 0 to 30, faced at
/// A`a_deg`.
pub(super) fn job(machine: Value, a_deg: f64) -> Client {
    let mut c = Client::new();
    c.ok("load_machine", machine);
    c.ok("set_stock", json!({
        "cylinder": { "diameter": 22.0, "height": 30.0 }, "angles_deg": { "pitch": 90.0 }, "origin": [0.0, 0.0, 0.0]
    }));
    c.ok("add_setup", json!({ "name": "Setup1" }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Flat", "source": "stock" }));
    let mut params = json!({ "clearance_z": { "reference": "top_of_stock", "offset": 60.0 } });
    if a_deg != 0.0 {
        params["tilt"] = json!({ "a_deg": a_deg, "b_deg": 0.0, "origin": [15.0, 0.0, 0.0] });
    }
    c.ok("edit_operation", json!({ "name": "Flat", "params": params }));
    c.ok("generate", json!({}));
    c
}

/// State `pivot`, then post: the program, or the refusal (and no file).
pub(super) fn posted(c: &mut Client, nc: &Path, post: &str, pivot: [f64; 3]) -> Result<String, String> {
    let _ = std::fs::remove_file(nc);
    let (err, why) = c.call("set_setup_wcs_from_pivot", json!({ "setup": "Setup1", "wcs_from_pivot": pivot }));
    assert!(!err || why.to_string().contains("already states"), "{pivot:?}: {why}");
    let (err, body) = c.call("post", json!({ "output": nc.display().to_string(), "post": post }));
    if err {
        assert!(!nc.exists(), "a refused post writes nothing");
        return Err(body.to_string());
    }
    Ok(std::fs::read_to_string(nc).expect("the posted program"))
}

#[test]
fn a_tilt_about_a_line_that_the_wcs_origin_is_not_on_is_refused_by_name() {
    let dir = tmp_dir("pivot_off_line");
    let nc = dir.join("out.ngc");
    let mut c = job(json!({ "builtin": "LinuxCNC 4-axis" }), 90.0);
    let on = posted(&mut c, &nc, "LinuxCNC", [0.0; 3]).expect("on the line: posts as before");
    assert!(on.contains("A90"), "the flat is cut at A90:\n{on}");

    // The issue's figure: 10 mm over the line.
    let why = posted(&mut c, &nc, "LinuxCNC", [5.0, 0.0, 10.0]).expect_err("off the line: refused");
    for text in [OFF_LINE, "Flat", "Setup1", "10.000 mm", "tool tip control"] {
        assert!(why.contains(text), "{text}: {why}");
    }
    // Beside the line counts as over it, in each direction.
    for pivot in [[0.0, 3.0, 0.0], [0.0, -0.01, 0.0], [0.0, 0.0, -10.0]] {
        let why = posted(&mut c, &nc, "LinuxCNC", pivot).expect_err("off the line: refused");
        assert!(why.contains(OFF_LINE), "{pivot:?}: {why}");
    }
    // Along the line only: the same program, word for word.
    assert_eq!(posted(&mut c, &nc, "LinuxCNC", [5.0, 0.0, 0.0]).as_ref(), Ok(&on));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_wcs_origin_moved_off_the_line_is_refused_until_it_is_back() {
    // The usual way to a figure that is not zero: the user moves the origin.
    let dir = tmp_dir("pivot_off_line_set_wcs");
    let nc = dir.join("out.ngc");
    let mut c = job(json!({ "builtin": "LinuxCNC 4-axis" }), 90.0);
    let on = posted(&mut c, &nc, "LinuxCNC", [0.0; 3]).expect("on the line");
    let mut post_at = |origin: [f64; 3]| {
        let _ = std::fs::remove_file(&nc);
        c.ok("set_wcs", json!({ "origin": origin }));
        c.ok("generate", json!({}));
        let (err, body) = c.call("post", json!({ "output": nc.display().to_string(), "post": "LinuxCNC" }));
        if err { Err(body.to_string()) } else { Ok(std::fs::read_to_string(&nc).expect("the posted program")) }
    };
    let why = post_at([0.0, 0.0, 11.0]).expect_err("11 mm over the line: refused");
    assert!(why.contains(OFF_LINE) && why.contains("11.000 mm"), "{why}");
    assert_eq!(post_at([0.0; 3]), Ok(on), "back on the line: the same program");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_shipped_post_that_turns_a_about_y0_z0_is_refused() {
    let dir = tmp_dir("pivot_off_line_posts");
    let nc = dir.join("out.nc");
    let mut wrong = Vec::new();
    for (stem, post) in A_POSTS {
        let mut c = job(machine(&dir, stem, |m| calibrate(&mut m["kinematics"]["default"])), 90.0);
        match posted(&mut c, &nc, post, [0.0; 3]) {
            Ok(on) if on.contains("A90") || on.contains("A-90") => {}
            got => wrong.push(format!("{post}, on the line, posts no A90: {got:?}")),
        }
        match posted(&mut c, &nc, post, [0.0, 0.0, 10.0]) {
            Err(why) if why.contains(OFF_LINE) => {}
            Err(why) => wrong.push(format!("{post}, off the line, is refused for something else: {why}")),
            Ok(_) => wrong.push(format!("{post}, off the line, posts")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rotary_that_does_not_state_what_it_turns_is_read_as_a_table() {
    // A project saved before #804 embeds a machine with no `turns_part`:
    // the gate reads its A as a table. The scripts ask what it turns before
    // they write a tilt (#9864), and post when the machine is loaded again.
    let dir = tmp_dir("pivot_off_line_unstated");
    let nc = dir.join("out.nc");
    let mut wrong = Vec::new();
    for (stem, post) in A_POSTS.into_iter().filter(|(_, p)| ["LinuxCNC", "Haas", "Tormach PathPilot"].contains(p)) {
        let mut c = job(machine(&dir, stem, |_| {}), 90.0);
        let file = dir.join(format!("{stem}.cc"));
        c.ok("save_project", json!({ "path": file.display().to_string() }));
        let mut saved: Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("saved")).expect("json");
        assert!(forget_turns_part(&mut saved) > 0, "{stem}: a fresh save states it");
        let old = dir.join(format!("{stem}-old.cc"));
        std::fs::write(&old, saved.to_string()).expect("write old");
        c.ok("open_project", json!({ "path": old.display().to_string() }));
        c.ok("generate", json!({}));

        // No figure: the machine table stands still, and nothing says about which line the part turns
        // (#9833). Refused by name, and no file.
        let _ = std::fs::remove_file(&nc);
        let (err, body) = c.call("post", json!({ "output": nc.display().to_string(), "post": post }));
        let why = body.to_string();
        if !err || nc.exists() || !["is not judged", "does not state its WCS origin", "load the machine again"].iter().all(|t| why.contains(t)) {
            wrong.push(format!("{post}, no figure: {why}"));
        }
        // On the line, and along it: the gate has no objection, and the script asks (#9864).
        for pivot in [[0.0; 3], [5.0, 0.0, 0.0]] {
            match posted(&mut c, &nc, post, pivot) {
                Err(why) if why.contains("does not state whether its rotary A turns the part or tilts the head") && !why.contains(OFF_LINE) => {}
                got => wrong.push(format!("{post}, {pivot:?}: {got:?}")),
            }
        }
        match posted(&mut c, &nc, post, [5.0, 0.0, 10.0]) {
            Err(why) if why.contains(OFF_LINE) && why.contains("load the machine again") => {}
            got => wrong.push(format!("{post}, off the line: {got:?}")),
        }
        // The way out: load the machine again. On the line, and along it, the
        // old job posts the program of a job that was never saved.
        let fresh = posted(&mut job(machine(&dir, stem, |_| {}), 90.0), &nc, post, [0.0; 3]).expect("the control posts");
        assert!(fresh.contains("A90") || fresh.contains("A-90"), "{post}: the flat is cut at A90:\n{fresh}");
        c.ok("load_machine", machine(&dir, stem, |_| {}));
        c.ok("generate", json!({}));
        for pivot in [[0.0; 3], [5.0, 0.0, 0.0]] {
            let got = posted(&mut c, &nc, post, pivot);
            if got.as_ref() != Ok(&fresh) {
                wrong.push(format!("{post}, loaded again, {pivot:?}: {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Remove each `turns_part` from a saved project, and count them.
fn forget_turns_part(v: &mut Value) -> usize {
    match v {
        Value::Object(o) => usize::from(o.remove("turns_part").is_some()) + o.values_mut().map(forget_turns_part).sum::<usize>(),
        Value::Array(a) => a.iter_mut().map(forget_turns_part).sum(),
        _ => 0,
    }
}

#[test]
fn an_upright_operation_posts_with_its_origin_off_the_line() {
    // #5455: a first side with its work zero on the stock top. A stays at
    // 0, so where the line is moves no word of the program.
    let dir = tmp_dir("pivot_off_line_upright");
    let nc = dir.join("out.ngc");
    let mut c = job(json!({ "builtin": "LinuxCNC 4-axis" }), 0.0);
    let on = posted(&mut c, &nc, "LinuxCNC", [0.0; 3]).expect("on the line");
    assert_eq!(posted(&mut c, &nc, "LinuxCNC", [0.0, 0.0, 10.0]), Ok(on));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_post_with_tool_tip_control_posts_only_while_the_control_has_it() {
    // The LinuxCNC template with its `rtcp` set, posted through Fanuc: G43.4
    // makes the control find the tip, wherever the line is. On a control
    // that states no RTCP the same post has nothing to exempt it.
    let dir = tmp_dir("pivot_off_line_tcp");
    let nc = dir.join("out.nc");
    for rtcp in [true, false] {
        let mut c = job(machine(&dir, "linuxcnc-4axis", |m| m["controller"]["rtcp"] = json!(rtcp)), 90.0);
        let got = posted(&mut c, &nc, "Fanuc", [0.0, 0.0, 10.0]);
        if rtcp {
            let g = got.expect("G43.4 posts off the line");
            assert!(g.contains("G43.4"), "{g}");
            // The same machine through a post with no G43.4: refused.
            let why = posted(&mut c, &nc, "Tormach PathPilot", [0.0, 0.0, 10.0]).expect_err("no tool tip control");
            assert!(why.contains(OFF_LINE), "{why}");
        } else {
            assert!(got.expect_err("no RTCP").contains(OFF_LINE));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
