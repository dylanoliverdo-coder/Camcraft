//! journeyman-job with an undercut cutter (a keyseat disc on a narrower neck): the field arm cuts it with CamCraft's
//! `Stock::simulate_undercut` and keeps the roof over the head; the column arm refuses it by name before cutting.
//! Synthetic projects only.
use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_journeyman-job");

/// A 20 x 20 x 10 mm blank; a keyseat disc 10 mm across and 2 mm thick on a 4 mm neck 20 mm long, its tip at z = 3,
/// fed in from outside the blank at y = 10 to x = 10.
fn project(name: &str, undercut: &str) -> PathBuf {
    let mv = |x: f64, kind: &str| {
        format!(r#"{{"X": {x}, "Y": 10.0, "Z": 3.0, "tool": 4, "type": "{kind}", "feed": 300.0,
                    "operation_id": 1, "line": 1, "tool_orientation": [0.0, 0.0, 0.0, 1.0]}}"#)
    };
    let text = format!(
        r#"{{"units": "metric", "resolution": 0.5,
            "workpiece": {{"bounds": {{"min": [0, 0, 0], "max": [20, 20, 10]}}}},
            "tools": {{"4": {{"shape": "cylindrical", "diameter": 10.0, "length": 2.0,
                              "profile_bands": [[0, 2, 0, 0, 5, 5]]{undercut}}}}},
            "path": [{}, {}, {}]}}"#,
        mv(-8.0, "rapid"),
        mv(-7.0, "cutting"),
        mv(10.0, "cutting")
    );
    let dir = std::env::temp_dir().join(format!("jj-undercut-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("job.camotics");
    std::fs::write(&p, text).unwrap();
    p
}

const NECK: &str = r#", "undercut": {"neck_diameter": 4.0, "neck_length": 20.0}"#;

fn run(p: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(EXE).args(["--camotics", p.to_str().unwrap()]).args(args).output().unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

fn facets(path: &Path) -> Vec<[[f32; 3]; 3]> {
    let b = std::fs::read(path).unwrap();
    let n = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
    (0..n)
        .map(|t| {
            let r = &b[84 + 50 * t..];
            let v = |k: usize, l: usize| f32::from_le_bytes(r[12 + 12 * k + 4 * l..16 + 12 * k + 4 * l].try_into().unwrap());
            [[v(0, 0), v(0, 1), v(0, 2)], [v(1, 0), v(1, 1), v(1, 2)], [v(2, 0), v(2, 1), v(2, 2)]]
        })
        .collect()
}

#[test]
fn the_build_says_it_can_cut_an_undercut() {
    let out = Command::new(EXE).arg("--capabilities").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"undercut\""));
}

#[test]
fn the_column_engine_refuses_an_undercut_cutter_by_name_and_the_field_engine_checks_ok() {
    let p = project("check", NECK);
    let (code, out, err) = run(&p, &["--check", "--backend", "column"]);
    assert_ne!(code, 0);
    assert!(out.trim().is_empty() && err.contains("undercut cutter") && err.contains("field engine only"), "{err}");
    let (code, out, err) = run(&p, &["--check", "--backend", "field", "--max-seg", "5"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"check\":\"ok\""), "{out}");
}

#[test]
fn a_neck_not_under_the_head_is_refused_by_the_check() {
    let p = project("wide-neck", r#", "undercut": {"neck_diameter": 10.0, "neck_length": 20.0}"#);
    let (code, _, err) = run(&p, &["--check", "--backend", "field"]);
    assert_ne!(code, 0);
    assert!(err.contains("not under the head"), "{err}");
}

#[test]
fn the_field_cut_keeps_the_roof_over_the_head() {
    let p = project("cut", NECK);
    let stl = p.with_file_name("stock.stl");
    let (code, _, err) = run(&p, &["--backend", "field", "--max-seg", "5", "--out-stl", stl.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    let tris = facets(&stl);
    std::fs::remove_dir_all(p.parent().unwrap()).ok();
    // The slot's ceiling: surface at the head's top (z = 5) over the head's sweep beside the neck's channel
    // (2 < |y - 10| < 5), inside the blank. A cutter cut as an upright column would leave no material there.
    let ceiling = tris
        .iter()
        .filter(|t| {
            let c = |k: usize| (t[0][k] + t[1][k] + t[2][k]) / 3.0;
            let off = (c(1) - 10.0).abs();
            (2.0..8.0).contains(&c(0)) && (2.75..4.25).contains(&off) && (c(2) - 5.0).abs() < 0.4
        })
        .count();
    assert!(ceiling > 0, "no ceiling over the head in {} facets", tris.len());
}

/// A 140 x 140 x 12 mm blank at cell 0.254 and a keyseat disc 130.0 mm across on a 12.7 mm neck, plunged 12 mm
/// through the top (#4179): at fixed 5 mm pieces each piece adds about 5M cells beyond the tool at rest, past the
/// field's 1 << 22 ceiling; pieces sized from the footprint stay under it and the job cuts.
#[test]
fn a_wide_disc_plunge_is_cut_in_pieces_sized_from_its_footprint() {
    let mv = |z: f64, kind: &str| {
        format!(r#"{{"X": 70.0, "Y": 70.0, "Z": {z}, "tool": 4, "type": "{kind}", "feed": 300.0,
                    "operation_id": 1, "line": 1, "tool_orientation": [0.0, 0.0, 0.0, 1.0]}}"#)
    };
    let text = format!(
        r#"{{"units": "metric", "resolution": 0.254,
            "workpiece": {{"bounds": {{"min": [0, 0, 0], "max": [140, 140, 12]}}}},
            "tools": {{"4": {{"shape": "cylindrical", "diameter": 130.0, "length": 3.0,
                              "profile_bands": [[0, 3, 0, 0, 65.0, 65.0]],
                              "undercut": {{"neck_diameter": 12.7, "neck_length": 30.0}}}}}},
            "path": [{}, {}, {}]}}"#,
        mv(30.0, "rapid"),
        mv(14.0, "rapid"),
        mv(2.0, "cutting")
    );
    let dir = std::env::temp_dir().join(format!("jj-undercut-{}-wide-plunge", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("job.camotics");
    std::fs::write(&p, text).unwrap();
    let stl = dir.join("stock.stl");
    let (code, out, err) = run(&p, &["--backend", "field", "--max-seg", "5", "--out-stl", stl.to_str().unwrap()]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"fitted_pieces\""), "{out}");
    assert!(!facets(&stl).is_empty());
}
