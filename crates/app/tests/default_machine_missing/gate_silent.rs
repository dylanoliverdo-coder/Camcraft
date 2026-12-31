//! #8854: the gate-silent fallback of the default machine file (#8766). Split
//! from `default_machine_missing.rs` to keep it under 400 lines; a move only.
//! Provenance: our own test of the post door in `verify`.
//! Covers app::posting (program_ops, doors::verify_report), app::cli.

use super::{face, install, Path, Command};
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History,
    SetSetupProbeWorkOffset, SetStock,
};
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The document of the gate-silent state: Setup1 probes the work offset, the
/// probe operation is suppressed, and every operation is generated.
fn gate_silent_fixture() -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = |name: &str| {
        catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry")
    };
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool("EM-0400-2FL")).expect("catalog tool"));
    h.execute(&world, AddTool::new(&world, "PRB-0400", tool("PRB-0400")).expect("probe tool"));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("box stock"),
    );
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable probe"));
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face()).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));
    h.execute(&world, EditOperationParams::with_suppressed(&world, "ProbeWCS1", true).expect("suppress probe"));
    world
}

/// #8854 (the counted review of #8838, SHOULD-FIX 1, mutation M1): the
/// gate-silent fallback. A document whose program walk refuses by name -
/// the setup's work-offset probe suppressed (#6645 refuses the post) -
/// while every operation of the program is generated, so `verify` judges
/// the program but the gate's machine clause reads no operations and is
/// silent about the default machine file. The post door must still word
/// the cause: the review showed the filter forced to suppress always keeps
/// every suite green; this pin fails on that mutation.
#[test]
fn the_gate_silent_default_machine_file_is_one_finding_in_verify() {
    // The state itself, in process: the program refuses by name while it is
    // fresh, so the gate's machine clause has no operations to judge.
    let world = gate_silent_fixture();
    let refusal = posting::program_ops(&world).expect_err("the suppressed probe refuses the post");
    assert!(refusal.contains("ProbeWCS1") && refusal.contains("suppressed"), "{refusal}");
    // The CLI over an install whose machines folder holds no default file.
    let root = install("8766-gate-silent", |_| {});
    let proj = root.path().join("job.camproj");
    project::save(&world, &proj).expect("save fixture");
    let exe = root.path().join(Path::new(env!("CARGO_BIN_EXE_camcraft-cli")).file_name().expect("exe name"));
    let o = Command::new(exe)
        .env("RUST_LOG", "info")
        .args(["process", proj.to_str().expect("utf8")])
        .env("CAMCRAFT_LOG", "info")
        .output()
        .expect("the CLI runs");
    let code = o.status.code().unwrap_or(-1);
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    drop(root);
    assert_eq!(code, 1, "verify refuses the program: {out}");
    let v: serde_json::Value = out
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .find(|v| v.get("gate").is_some())
        .expect("the verify answer on stdout");
    let gate = &v["gate"];
    let problems = gate["problems"].as_array().expect("the problems list");
    let kinds = gate["problem_kinds"].as_array().expect("the kinds list");
    let dump = || {
        problems
            .iter()
            .map(|p| p.as_str().map(String::from).unwrap_or_else(|| p.to_string()))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mine: Vec<usize> = problems
        .iter()
        .enumerate()
        .filter(|(_, p)| p.as_str().is_some_and(|s| s.contains("3axis-vmc.mch")))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(mine.len(), 1, "the door words the one cause once; got:\n{}", dump());
    let i = mine[0];
    assert_eq!(
        kinds[i],
        serde_json::json!("program_plan"),
        "the door's finding words it where the gate is silent: {}",
        dump()
    );
    assert!(problems[i].as_str().is_some_and(|s| s.contains("post blocked")), "{}", dump());
    assert!(
        problems.iter().any(|p| p.as_str().is_some_and(|s| s.contains("ProbeWCS1"))),
        "the program's own refusal is named beside it: {}",
        dump()
    );
    assert!(
        v["not_in_program"].as_array().is_some_and(|a| a.iter().any(|n| n == "ProbeWCS1")),
        "the suppressed probe is out of the program: {v}"
    );
}
