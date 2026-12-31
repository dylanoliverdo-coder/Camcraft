// Provenance: our own tests of the document copy's census (#7054).
use std::collections::BTreeSet;
use std::path::Path;

use super::{rows, Class, Row, SessionPart};

/// The name of each type that derives `Component` in `text`.
fn component_types(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut derive = String::new();
    let mut pending = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("#[derive(") || line.starts_with("#[cfg_attr(") || !derive.is_empty() {
            derive.push_str(line);
            if line.ends_with(")]") {
                // `derive(...)` or `cfg_attr(.., derive(...))`; a path such as
                // `flecs_ecs::prelude::Component` counts.
                let list = derive.split_once("derive(").map(|(_, rest)| rest.split(')').next().unwrap_or("")).unwrap_or("");
                pending = list.split(',').any(|d| d.trim().rsplit("::").next() == Some("Component"));
                derive.clear();
            }
            continue;
        }
        if pending && !line.starts_with("#[") && !line.starts_with("//") {
            let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
            if let Some(at) = words.iter().position(|w| *w == "struct" || *w == "enum") {
                out.push(words.get(at + 1).map(|w| (*w).to_owned()).unwrap_or_default());
            }
            pending = false;
        }
    }
    out
}

fn walk(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("the source folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else if path.extension().is_some_and(|x| x == "rs") {
            found.extend(component_types(&std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// [V1] The census is checked against the source, not against a world:
/// a component that flecs registers lazily on its first `set` has a row too.
#[test]
fn every_registered_component_has_a_census_class() {
    let mut found = Vec::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    assert!(found.iter().any(|n| n == "ModeledThreads"), "the scan sees the lazily registered ModeledThreads");
    let source: BTreeSet<&str> = found.iter().map(String::as_str).collect();
    let census: Vec<Row> = rows();
    let classed: BTreeSet<&str> = census.iter().map(|r| r.name).collect();
    assert_eq!(classed.len(), census.len(), "one row for each type");
    let missing: Vec<&&str> = source.difference(&classed).collect();
    let stale: Vec<&&str> = classed.difference(&source).collect();
    assert!(missing.is_empty(), "components without a census class: {missing:?}");
    assert!(stale.is_empty(), "census rows without a component: {stale:?}");
}

#[test]
fn the_scan_reads_a_derive_over_lines() {
    let text = "#[derive(\n    Component,\n    Debug,\n)]\n/// doc\npub struct Spread(u8);\n#[derive(Debug, Clone)]\nstruct Plain;";
    assert_eq!(component_types(text), ["Spread"]);
}

#[test]
fn the_scan_reads_a_path_and_a_cfg_attr_derive() {
    let text = "#[derive(flecs_ecs::prelude::Component)]\nstruct ByPath;\n#[cfg_attr(test, derive(Debug, Component))]\nstruct ByCfg;\n#[cfg_attr(test, derive(Debug))]\nstruct Plain;";
    assert_eq!(component_types(text), ["ByPath", "ByCfg"]);
}

/// A collected row has a compare; a session-only row has a session part.
#[test]
fn each_class_has_its_compare_or_its_session_part() {
    for r in rows() {
        match r.class {
            Class::Collected => assert!(r.compare.is_some(), "{} has no compare", r.name),
            Class::Rederived => assert!(r.compare.is_none() && r.session.is_none(), "{}", r.name),
            Class::SessionOnly => assert!(r.session.is_some(), "{} has no session part", r.name),
        }
    }
}

/// [R1] A session value the post reads is carried by `Staged` (only the
/// incoming-stock acknowledgement is), or its component blocks the copy.
#[test]
fn a_session_only_component_the_post_reads_is_carried_or_blocks_the_copy() {
    for r in rows() {
        let Some(s) = r.session else { continue };
        if !s.post_reads {
            assert!(!r.blocks(), "{} blocks without a reason", r.name);
            continue;
        }
        if s.carried {
            assert_eq!((r.name, s.field), ("StockSourceOnly", "incoming_stock_print"), "Staged carries only this value");
        } else {
            assert!(r.blocks(), "{} is read by the post, not carried, and does not block", r.name);
        }
    }
    let read = Row {
        session: Some(SessionPart { field: "x", post_reads: true, carried: false }),
        ..rows()[0]
    };
    assert!(read.blocks(), "a read value that is not carried blocks the copy");
}
