//! #7077: the Siemens 840D post's tool change. Unstated, the call stays one
//! block `T n D1 M6`. A machine file that states `tooling.change_call`
//! writes `T`, then that call on its own block, and the D word after the
//! call only when `d_after` is true. A call that is not an 840D
//! subprogram name (an NC address word such as `D0` included) is refused
//! by name when the file is read.
//! Provenance: our own tests over our own post and machine-file grammar.
//!
//! Gate map (M4.4): covers assets/posts/sinumerik.cps, camcraft_post::post::engine,
//! camcraft_post::machine (tooling.change_call).

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};
use serde_json::{json, Value};
use std::path::Path;

const STREAM: &str = "PARAM SpindleSpeed 2000\nPARAM ClearancePlane 5\nTOOL 1 T1\nSECTION\nRapid X 0 Y 0 Z 5000\nFeed X 1000 Y 0 Z -1000 F 500000\nENDSECTION\n";

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn cps() -> String {
    read("assets/posts/sinumerik.cps")
}

/// A file-form mill. `tooling` is inserted whole.
fn file_form(tooling: Value) -> String {
    json!({
        "general": { "model": "BUILDER 840D VMC", "vendor": "Camcraft", "kind": "mill" },
        "tooling": tooling,
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } },
                { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } },
                { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -300.0, "max": 0.0 }, "safe_retract": 0.0 }
            ] }]
        } }
    })
    .to_string()
}

fn mounted(text: &str) -> Value {
    machine::mirror(&parse_mch(text).unwrap_or_else(|e| panic!("parses: {e}")))
}

/// The words of each numbered block, the `N` address dropped.
fn blocks(program: &str) -> Vec<&str> {
    program
        .lines()
        .filter_map(|l| {
            let t = l.trim();
            if t.is_empty() || t.starts_with(';') || t.starts_with('%') {
                None
            } else {
                t.split_once(' ').map(|(_, w)| w)
            }
        })
        .collect()
}

fn post_both(text: &str) -> Vec<String> {
    let doors = [mounted(text), serde_json::from_str(text).expect("raw door")];
    doors
        .iter()
        .map(|m| {
            let out = engine::run(&cps(), m, STREAM).unwrap_or_else(|e| panic!("posts: {e}"));
            assert!(out.warnings.is_empty(), "{:?}", out.warnings);
            out.program
        })
        .collect()
}

#[test]
fn the_default_tool_change_stays_one_block() {
    let text = file_form(json!({}));
    for p in post_both(&text) {
        assert!(blocks(&p).contains(&"T1 D1 M6"), "default M6\n{p}");
        assert!(
            !p.contains("TOOL CHANGE CALL"),
            "no call in the header\n{p}"
        );
    }
}

#[test]
fn a_stated_l6_call_with_d_after_splits_t_the_call_and_d() {
    let text = file_form(json!({ "change_call": { "call": "L6", "d_after": true } }));
    for p in post_both(&text) {
        let b = blocks(&p);
        let t = b
            .iter()
            .position(|w| *w == "T1")
            .unwrap_or_else(|| panic!("T on its own block\n{p}"));
        assert_eq!(b.get(t + 1), Some(&"L6"), "the call on the next block\n{p}");
        assert_eq!(b.get(t + 2), Some(&"D1"), "D after the call\n{p}");
        assert!(!b.contains(&"T1 D1 M6"), "no M6 block\n{p}");
        assert!(
            p.contains("; TOOL CHANGE CALL L6 THEN D - STATED BY THE MACHINE\n"),
            "header\n{p}"
        );
    }
}

#[test]
fn a_stated_call_without_d_after_writes_t_and_d_then_the_call() {
    let text = file_form(json!({ "change_call": { "call": "Sub_1" } }));
    for p in post_both(&text) {
        let b = blocks(&p);
        let t = b
            .iter()
            .position(|w| *w == "T1 D1")
            .unwrap_or_else(|| panic!("T and D together\n{p}"));
        assert_eq!(
            b.get(t + 1),
            Some(&"Sub_1"),
            "the call on the next block\n{p}"
        );
        assert!(!b.iter().any(|w| w.contains("M6")), "no M6\n{p}");
        assert!(
            p.contains("; TOOL CHANGE CALL Sub_1 AFTER T AND D - STATED BY THE MACHINE\n"),
            "header\n{p}"
        );
    }
}

#[test]
fn a_later_tool_change_posts_the_call_too() {
    let two_tools = format!(
        "{STREAM}PARAM SpindleSpeed 2000\nPARAM ClearancePlane 5\nTOOL 2 T2\nSECTION\nRapid X 0 Y 0 Z 5000\nFeed X 1000 Y 0 Z -1000 F 500000\nENDSECTION\n"
    );
    let text = file_form(json!({ "change_call": { "call": "L6", "d_after": true } }));
    let doors = [mounted(&text), serde_json::from_str(&text).expect("raw door")];
    for m in &doors {
        let out = engine::run(&cps(), m, &two_tools).unwrap_or_else(|e| panic!("posts: {e}"));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let p = out.program;
        let b = blocks(&p);
        let t2 = b
            .iter()
            .position(|w| *w == "T2")
            .unwrap_or_else(|| panic!("T2 on its own block\n{p}"));
        assert_eq!(b.get(t2 + 1), Some(&"L6"), "the call after T2\n{p}");
        assert_eq!(b.get(t2 + 2), Some(&"D1"), "D after the call\n{p}");
        assert_eq!(b.iter().filter(|w| **w == "L6").count(), 2, "one call per tool\n{p}");
        assert!(!b.iter().any(|w| w.contains("M6")), "no M6\n{p}");
    }
}

#[test]
fn an_unsafe_tool_change_call_is_refused_by_name() {
    let bad = [
        json!({ "call": "L6; M30" }),
        json!({ "call": "L 6" }),
        json!({ "call": "" }),
        json!({ "call": "6L" }),
        json!({ "call": "L6()" }),
        // One-letter NC address words are one block but not a subprogram
        // name: the control would run them (D0 drops the tool offset).
        json!({ "call": "D0" }),
        json!({ "call": "Z5" }),
        json!({ "call": "M30" }),
        json!({ "call": "G53" }),
        json!({ "call": "T2" }),
        json!({ "call": "X500" }),
        json!({ "call": "L12345678" }),
        json!({ "call": "_1" }),
        json!({ "d_after": true }),
        json!({ "call": "L6", "extra": true }),
    ];
    for call in bad {
        let text = file_form(json!({ "change_call": call }));
        let err = parse_mch(&text).expect_err("refused");
        assert!(err.contains("tooling.change_call"), "{err}");
        let raw: Value = serde_json::from_str(&text).expect("json");
        let eng = engine::run(&cps(), &raw, STREAM).expect_err("raw door");
        assert!(eng.to_string().contains("tooling.change_call"), "{eng}");
    }
}
