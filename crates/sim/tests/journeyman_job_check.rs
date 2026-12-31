//! journeyman-job --check: the build answers whether it will cut a job (every refusal made before cutting) without
//! cutting it, so the caller does not keep its own copy of the refusal rules. Synthetic projects only.
use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_journeyman-job");

fn project(name: &str, tool: u32, tilted: bool) -> PathBuf {
    let s = 0.5f64.sqrt();
    let q = if tilted { format!("[0.0, {s}, 0.0, {s}]") } else { "[0.0, 0.0, 0.0, 1.0]".to_string() };
    let mv = |x: f64| {
        format!(r#"{{"X": {x}, "Y": 10.0, "Z": 5.0, "tool": {tool}, "type": "cutting", "feed": 300.0,
                    "operation_id": 1, "line": 1, "tool_orientation": {q}}}"#)
    };
    let text = format!(
        r#"{{"units": "metric", "resolution": 0.5,
            "workpiece": {{"bounds": {{"min": [0, 0, 0], "max": [20, 20, 10]}}}},
            "tools": {{"1": {{"shape": "cylindrical", "diameter": 4.0, "length": 10.0}},
                       "3": {{"shape": "snubnose", "diameter": 10.0, "length": 20.0,
                              "profile_bands": [[0, 2, 0, 0, 1, 5], [2, 20, 0, 0, 5, 5]]}}}},
            "path": [{}, {}, {}]}}"#,
        mv(2.0),
        mv(8.0),
        mv(14.0)
    );
    let dir = std::env::temp_dir().join(format!("jj-check-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("job.camotics");
    std::fs::write(&p, text).unwrap();
    p
}

fn check(p: &Path) -> (i32, String, String) {
    // --check first: a flag without a value must not swallow the flag after it.
    let out = Command::new(EXE)
        .args(["--check", "--camotics", p.to_str().unwrap(), "--backend", "field", "--max-seg", "5"])
        .output()
        .unwrap();
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

#[test]
fn the_build_says_it_can_check() {
    let out = Command::new(EXE).arg("--capabilities").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"check\""));
}

#[test]
fn a_plain_cutter_on_posed_moves_checks_ok_without_cutting() {
    let p = project("plain", 1, true);
    let (code, out, err) = check(&p);
    assert_eq!(code, 0, "{err}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["check"], "ok");
    assert!(v["posed"].as_u64().unwrap() > 0);
    assert!(!p.with_file_name("stock.stl").exists());
}

#[test]
fn a_stacked_profile_on_posed_moves_is_refused_by_the_check() {
    let (code, out, err) = check(&project("stacked-posed", 3, true));
    assert_ne!(code, 0);
    assert!(out.trim().is_empty() && err.contains("stacked profile"), "{err}");
}

#[test]
fn a_stacked_profile_upright_checks_ok() {
    let (code, _, err) = check(&project("stacked-upright", 3, false));
    assert_eq!(code, 0, "{err}");
}
