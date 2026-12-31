//! #9793: every shipped mill post walked through `WorkOffset=1` (`G54`) and
//! `WorkOffset=2` (`G55`) with one tool at the same programmed `(X, Y, Z)`
//! must explicitly emit X, Y and Z rapid positioning in Op 2 before any
//! cutting feed (or refuse a second offset by name, as `heidenhain-klartext.cps`
//! does), including without a second `Record::Tool` so `sinumerik-810m.cps`
//! cannot pass via `toolWait`.
//!
//! Provenance: our synthetic CL stream over the shipped mill posts.
//!
//! Gate map (#9793): covers assets/posts/*.cps (every shipped mill post),
//! camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Posts that are not milling posts (turning, plasma, EDM, waterjet, laser).
const NON_MILL_POSTS: &[&str] = &[
    "agie-native",
    "brother-hs-wire",
    "centroid-lathe",
    "doosan-puma-lathe",
    "fanuc-lathe",
    "g-edm",
    "grbl-laser",
    "haas-lathe",
    "sinker-iso",
    "sinumerik-lathe",
    "sodick-ln2w",
    "sodick-wire",
    "tormach-lathe",
    "tormach-plasma",
    "waterjet-iso",
    "wire-iso",
];

/// Mill posts that refuse a second work offset in one program by design.
const REFUSE_SECOND_OFFSET: &[&str] = &["heidenhain-klartext"];

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

pub(super) fn read(rel: &str) -> String {
    std::fs::read_to_string(repo(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

pub(super) fn all_mill_posts() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(repo("assets/posts"))
        .expect("assets/posts")
        .filter_map(|e| e.ok()?.path().file_stem()?.to_str().map(str::to_owned))
        .filter(|stem| !stem.eq_ignore_ascii_case("agents") && !NON_MILL_POSTS.contains(&stem.as_str()))
        .collect();
    v.sort();
    v.dedup();
    v
}

pub(super) fn machine_for(stem: &str) -> Value {
    if stem.starts_with("heidenhain") {
        let parsed = parse_mch(&read("assets/machines/fehlmann-picomax55.mch")).expect("Picomax 55");
        return machine::mirror(&parsed);
    }
    if stem == "sinumerik-810m" {
        let parsed = parse_mch(&read("assets/machines/emco-vmc-200.mch")).expect("EMCO VMC-200");
        return machine::mirror(&parsed);
    }
    let mut m: Value = serde_json::from_str(&read("assets/machines/3axis-vmc.mch")).expect("3axis-vmc");
    if let Some(o) = m.as_object_mut() {
        o.entry("safeRetractZ").or_insert(json!(0.0));
    }
    m
}

fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}

pub(super) fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

pub(super) fn section_params(op: &str, setup: &str, wcs: u32, with_tool: bool, retract_plane: f64) -> Vec<Record> {
    let mut recs = vec![
        p("SetupName", json!(setup)),
        p("OperationName", json!(op)),
        p("WorkOffset", json!(wcs)),
        p("OriginX", json!(0.0)),
        p("OriginY", json!(0.0)),
        p("OriginZ", json!(0.0)),
        p("StockXYLeft", json!(-50.0)),
        p("StockXYRight", json!(50.0)),
        p("StockXYFront", json!(-50.0)),
        p("StockXYBack", json!(50.0)),
        p("StockZBottom", json!(-20.0)),
        p("StockZTop", json!(0.0)),
        p("SpindleSpeed", json!(3000.0)),
        p("ClearancePlane", json!(26.0)),
        p("RetractPlane", json!(retract_plane)),
        p("StartX", json!(10.0)),
        p("StartY", json!(10.0)),
        p("StartZ", json!(26.0)),
        p("ToolKind", json!("flat end mill")),
        p("ToolDiameter", json!(6.0)),
        p("ToolCornerRadius", json!(0.0)),
    ];
    if with_tool {
        recs.push(Record::Tool { number: 1, name: "T1".into() });
    }
    recs
}

fn two_offset_stream(tool_in_op2: bool, z_op2: f64) -> String {
    let mut recs = section_params("Op1", "S1", 1, true, 26.0);
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 26.0, None),
        Record::Section { begin: false },
    ]);
    recs.extend(section_params("Op2", "S2", 2, tool_in_op2, z_op2));
    recs.extend([
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, z_op2, None),
        mv(MoveKind::Feed, 10.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ]);
    cnc::serialize(&recs)
}

pub(super) fn line_tokens(line: &str) -> Vec<(char, f64)> {
    let code = line.split(['(', ';']).next().unwrap_or("").trim_end_matches('*');
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_alphabetic() {
            let letter = ch.to_ascii_uppercase();
            let mut j = i + 1;
            if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
                j += 1;
            }
            let num_start = j;
            let mut saw_digit = false;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b'.') {
                if bytes[j].is_ascii_digit() {
                    saw_digit = true;
                }
                j += 1;
            }
            if saw_digit {
                if let Ok(v) = code[i + 1..j].parse::<f64>() {
                    out.push((letter, v));
                }
                i = j;
                continue;
            }
            let _ = num_start;
        }
        i += 1;
    }
    out
}

fn is_rapid_line(line: &str, tokens: &[(char, f64)]) -> bool {
    let code = line.split(['(', ';']).next().unwrap_or("");
    tokens.iter().any(|(c, v)| *c == 'G' && (*v - 0.0).abs() < 1e-6) || code.contains("FMAX")
}

pub(super) fn has_val(tokens: &[(char, f64)], axis: char, want: f64) -> bool {
    tokens.iter().any(|(c, v)| *c == axis && (*v - want).abs() < 1e-4)
}

fn is_cut_line(line: &str) -> bool {
    let t = line_tokens(line);
    has_val(&t, 'F', 300.0) && has_val(&t, 'Z', 5.0)
}

pub(super) fn opts_for(stem: &str) -> Value {
    if stem == "richauto" {
        json!({ "ReadG54": true })
    } else {
        Value::Null
    }
}

#[test]
fn every_shipped_mill_post_positions_x_y_z_after_g54_to_g55_with_one_tool() {
    let posts = all_mill_posts();
    assert!(posts.len() >= 19, "expected all shipped mill posts, got {posts:?}");
    for (tool_in_op2, z_op2) in [(true, 26.0), (false, 12.0)] {
        let stream = two_offset_stream(tool_in_op2, z_op2);
        for stem in &posts {
            let cps = read(&format!("assets/posts/{stem}.cps"));
            let out = match engine::run_with(&cps, &machine_for(stem), &stream, &opts_for(stem)) {
                Ok(out) => out,
                Err(err) if REFUSE_SECOND_OFFSET.contains(&stem.as_str()) => {
                    if tool_in_op2 {
                        assert!(err.to_string().contains("setup") || err.to_string().contains("one"), "{stem}: {err}");
                    }
                    continue;
                }
                Err(err) => panic!("{stem}: engine failed: {err}"),
            };
            if REFUSE_SECOND_OFFSET.contains(&stem.as_str()) {
                assert!(!out.warnings.is_empty(), "{stem}: expected refusal on second offset:\n{}", out.program);
                continue;
            }
            assert!(out.warnings.is_empty(), "{stem} (tool_in_op2={tool_in_op2}): {:?}", out.warnings);
            let lines: Vec<&str> = out.program.lines().collect();
            let op2_idx = lines
                .iter()
                .position(|l| l.to_ascii_uppercase().contains("OP2"))
                .unwrap_or_else(|| panic!("{stem}: Op2 marker missing:\n{}", out.program));
            let op2 = &lines[op2_idx..];
            let cut_idx = op2
                .iter()
                .position(|l| is_cut_line(l))
                .unwrap_or_else(|| panic!("{stem}: Op2 cut move missing:\n{}", out.program));
            let pre = &op2[..cut_idx];
            let i_x = pre.iter().position(|l| {
                let t = line_tokens(l);
                is_rapid_line(l, &t) && has_val(&t, 'X', 10.0)
            });
            let i_y = pre.iter().position(|l| {
                let t = line_tokens(l);
                is_rapid_line(l, &t) && has_val(&t, 'Y', 10.0)
            });
            let i_z = pre.iter().rposition(|l| {
                let t = line_tokens(l);
                is_rapid_line(l, &t) && (has_val(&t, 'Z', z_op2) || has_val(&t, 'Z', 26.0))
            });
            let (Some(ix), Some(iy), Some(iz)) = (i_x, i_y, i_z) else {
                panic!("{stem} (tool_in_op2={tool_in_op2}): Op2 must rapid X10, Y10, and Z{z_op2} before cutting:\n{}", out.program);
            };
            if stem == "centroid-mill" {
                let i_ret = pre.iter().position(|l| has_val(&line_tokens(l), 'G', 28.0)).expect("centroid safe retract");
                assert!(i_ret < ix && ix == iy && iy < iz, "{stem}: expected G28 -> XY -> Z:\n{pre:?}");
            } else if stem == "sinumerik-810m" {
                let i_ret = pre.iter().position(|l| *l == "G0 G53 Z0 D0").expect("810m safe retract");
                let i_clr = pre.iter().position(|l| *l == "G0 Z26").expect("810m clearance Z26");
                assert!(i_ret < ix && ix == iy && iy < i_clr && i_clr <= iz, "{stem}: expected G53 Z0 -> XY -> Z26 -> Z:\n{pre:?}");
            }
        }
    }
}
