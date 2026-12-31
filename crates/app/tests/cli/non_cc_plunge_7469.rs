//! The job of #7469 end to end, through the CLI `process` lane: a 2D
//! Adaptive job on a non-centre-cutting D8 mill over box stock posts a
//! vertical feed into the remaining stock at the rim. The check before
//! the post refuses the program and names the operation, the tool and
//! the place. The fixture is the issue's own job (issue #7469 spec),
//! built from scratch: base plate plus one island, box stock, one
//! Adaptive2D operation on tool EM-0800-4FL (Ø8, not centre-cutting).
//! Provenance: our own fixture from the published issue text; the
//! refusal wording is ours (warning_text.rs).

use std::path::PathBuf;
use std::process::{Command, Output};

// The stock under that plunge, read a second way, without the law.
#[path = "plunge_contact_7469.rs"]
mod plunge_contact;

fn tmp(tag: &str, ext: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-7469-{tag}-{}.{}", std::process::id(), ext));
    let _ = std::fs::remove_file(&p);
    p
}

fn fixture_text() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/adaptive_7469_one_island.camproj");
    std::fs::read_to_string(&path).expect("the committed #7469 fixture reads")
}

/// Runs `process <fixture> -o <tmp>.nc` and returns the run plus the
/// two paths (the caller removes them).
fn process(fixture: &str, tag: &str) -> (Output, PathBuf, PathBuf) {
    let proj = tmp(tag, "camproj");
    std::fs::write(&proj, fixture).expect("write the project copy");
    let out = tmp(tag, "nc");
    let status = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .args(["process", proj.to_str().unwrap(), "-o", out.to_str().unwrap()])
        .output()
        .expect("the CLI binary runs");
    (status, proj, out)
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap_or(-1)
}

/// The job of the issue: the post is refused before anything is
/// written, and the refusal names the operation (P), the tool
/// (EM-0800-4FL) and the place (the plunge at X32.885 Y8.54, where the
/// before-fix program fed straight down into the standing stock).
#[test]
fn the_job_of_7469_is_refused_before_it_posts() {
    let (o, proj, out) = process(&fixture_text(), "refuse");
    let _ = std::fs::remove_file(&proj);
    assert_eq!(code(&o), 1, "a refused post exits 1, got:\n{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("not centre-cutting"), "the refusal names the fault: {err}");
    assert!(err.contains("EM-0800-4FL"), "the refusal names the tool: {err}");
    assert!(err.contains("plunge at X32.885 Y8.540 Z6.500"), "the refusal names the place in X, Y and Z: {err}");
    assert!(err.contains("P:"), "the refusal names the operation: {err}");
    // The job enters by a Helix: the refusal says the entry does not
    // remove this plunge, and names what does (#7469 review).
    assert!(err.contains("the Helix entry does not remove this plunge"), "the refusal answers the job's own entry: {err}");
    assert!(err.contains("a centre-cutting tool permits it"), "the refusal names what helps: {err}");
    // The refusal is the program's only output: nothing was written.
    assert!(!out.exists(), "a refused post writes no program to {}", out.display());
    let _ = std::fs::remove_file(&out);
}

/// The control: the same job under a centre-cutting tool is not
/// refused by this law - a centre-cutting mill may feed down into the
/// stock it is cutting (#7469 scope: air, pre-drilled and already-cut
/// plunges stay permitted; a centre-cutting tool's plunge is legal).
/// The control asserts the positive: the job posts (exit 0) and the
/// program is written (#7469 review NIT: absence of one text alone
/// would also hold for a run that failed for another reason).
#[test]
fn the_same_job_under_a_centre_cutting_tool_is_not_refused_by_the_law() {
    let cc = fixture_text().replace("\"center_cutting\":false", "\"center_cutting\":true");
    assert!(cc.contains("\"center_cutting\":true"), "the control really swaps the tool property");
    let (o, proj, out) = process(&cc, "centre-cut");
    let _ = std::fs::remove_file(&proj);
    assert_eq!(code(&o), 0, "the centre-cutting job posts, got:\n{}", String::from_utf8_lossy(&o.stderr));
    let written = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    assert!(written > 0, "the post wrote a program to {}", out.display());
    let _ = std::fs::remove_file(&out);
    // The law adds no CenterCutPlunge refusal for a centre-cutting tool.
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(!err.contains("not centre-cutting"), "a centre-cutting tool feeds down legally: {err}");
}
