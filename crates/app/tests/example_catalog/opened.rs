//! #7046: a catalog case posts its committed program also when it is
//! opened and posted as saved (`camcraft-cli process`: an operation whose
//! stamp is current keeps its saved cache), not only when every operation
//! is regenerated. A cache that the writer of before #5790 snapped to
//! 1e-6 mm can sit on a 0.0005 mm posting tie that the generated value is
//! just under, and one job then posts two programs.
//! Provenance: clean-room test over CamCraft's own project file, CLI and
//! post.

use std::fs;
use std::process::Command;

use super::support::{discover_cases, repo, CatalogCase};

/// The CLI's `process` posts the case as opened; that program must be
/// the committed one (the regenerated program of `regenerates`).
fn posts_as_opened(case: &CatalogCase, tag: &str) -> Result<(), String> {
    let label = format!("{}/{}", case.family, case.name);
    let work = std::env::temp_dir()
        .join(format!("camcraft-catalog-opened-{tag}-{}", std::process::id()))
        .join(&case.family)
        .join(&case.name);
    let _ = fs::remove_dir_all(&work);
    super::support::copy_dir_all(&case.dir, &work);
    let out = work.join("opened.nc");
    let run = Command::new(env!("CARGO_BIN_EXE_camcraft-cli"))
        .arg("process")
        .arg(work.join(format!("{}.camproj", case.name)))
        .arg("-o")
        .arg(&out)
        .output()
        .map_err(|e| format!("{label}: run camcraft-cli: {e}"))?;
    let got = fs::read(&out).map_err(|e| {
        format!("{label}: no program ({e}); stderr: {}", String::from_utf8_lossy(&run.stderr))
    })?;
    let want = fs::read(case.dir.join(format!("{}.nc", case.name)))
        .map_err(|e| format!("{label}: read committed .nc: {e}"))?;
    let _ = fs::remove_dir_all(&work);
    if got == want {
        return Ok(());
    }
    let (g, w) = (String::from_utf8_lossy(&got), String::from_utf8_lossy(&want));
    let first = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b);
    Err(match first {
        Some((i, (a, b))) => format!("{label}: line {} posts `{a}` as opened, committed `{b}`", i + 1),
        None => format!("{label}: programs differ in length"),
    })
}

/// #7046: the 2D Adaptive case that posted eight coordinates 1 um off
/// through `camcraft-cli process` while its regenerated program matched.
#[test]
fn adaptive_pocket_posts_its_program_as_opened() {
    let case = discover_cases(&repo("examples/catalog"))
        .into_iter()
        .find(|c| c.family == "2d" && c.name == "adaptive-pocket")
        .expect("catalog case 2d/adaptive-pocket");
    if let Err(e) = posts_as_opened(&case, "one") {
        panic!("{e}");
    }
}

/// #7046: every catalog case posts its committed program as opened, so
/// no saved cache differs from its generated path at a posting tie.
#[test]
#[ignore = "heavy lane (#7046): about 95 s in debug, over the 60 s budget - run with --release -- --ignored"]
fn every_catalog_case_posts_its_program_as_opened() {
    let mut bad = Vec::new();
    for case in discover_cases(&repo("examples/catalog")) {
        if super::refusal::expects_refusal(&case.dir) {
            continue;
        }
        if let Err(e) = posts_as_opened(&case, "all") {
            bad.push(e);
        }
    }
    assert!(bad.is_empty(), "cases that post another program as opened: {bad:#?}");
}
