// #2227: every milling catalog case, put on the qualified Picomax with the Heidenhain Klartext
// post, posts or is refused by name; a posted program reads back whole as Klartext and matches
// the plan of its operations (plan-match and coverage pass), and the app's read-back with the setup
// stock and the machine travel reads it "passed" (#7070).
// Provenance: CamCraft's own catalog cases and read-back (camcraft_gcode::readback).
use camcraft_app::commands::{
    ChangeTool, CreateSetup, DeleteEntity, GenerateOperation, History, SetSetupMachine, SetSetupPost,
};
use camcraft_app::tools::ToolKind;
use camcraft_app::schema::PostRef;
use camcraft_app::{model, posting_readback, project, setup, world};

#[path = "../klartext_builtin/readback.rs"]
mod readback;
use super::support::{run_case, CatalogCase};

const POST: &str = "Heidenhain Klartext";
const MILL: &str = "Fehlmann Picomax 55 (iTNC 530)";
/// The spindle's top speed in the Picomax machine file (`spindle.max_speed`). A catalog tool set
/// faster is set to it, as the post's limit refusal asks.
const MAX_RPM: f64 = 9000.0;

/// The cases the Klartext post refuses on the Picomax, and a part of the refusal text. A refusal
/// is visible and by name; a case that posts must not be listed.
const REFUSED: &[(&str, &str)] = &[
    ("probing/probe-face", "unsupported tool kind touch probe"),
    // The case's own subject: its drilling feed is above the tool's rated feed (refused for every post).
    ("2d/drill-overfeed", "above the 620 mm/min that tool DR-0600 states"),
];

fn reads_back_as_klartext(case: &CatalogCase) {
    sweep(case, false);
}

/// The case without its thread-mill operations (#6567: the post now accepts them): its drilling
/// and tapping operations alone post as cycles 200 and 206/207.
fn reads_back_without_thread_mills(case: &CatalogCase) {
    sweep(case, true);
}

fn sweep(case: &CatalogCase, drop_thread_mills: bool) {
    let (label, outcome) = outcome(case, drop_thread_mills);
    let listed = REFUSED.iter().find(|(c, _)| *c == label);
    match outcome {
        Err(refusal) => {
            println!("{label}: refused: {refusal}");
            assert!(
                listed.is_some_and(|(_, why)| refusal.contains(why)),
                "{label}: the Klartext post refuses: {refusal}"
            );
        }
        Ok(problems) => {
            assert!(listed.is_none(), "{label} posts: drop its REFUSED row");
            assert!(problems.is_empty(), "{label}: {problems:#?}");
            println!("{label}: reads back and matches its plan");
        }
    }
}

/// Mount the case on the Picomax with the Klartext post, regenerate, post and read back:
/// `Err(refusal)` when the post refuses, else the problems of the read-back.
fn outcome(case: &CatalogCase, drop_thread_mills: bool) -> (String, Result<Vec<String>, String>) {
    let label = format!("{}/{}{}", case.family, case.name, if drop_thread_mills { " without thread mills" } else { "" });
    let proj = case.dir.join(format!("{}.camproj", case.name));
    let w = world::new_world();
    project::load_noted(&w, &proj).unwrap_or_else(|e| panic!("{label}: load: {e}"));
    let mut history = History::default();
    // A setup-free case posts on its project machine: a setup carries the Picomax for it (an
    // operation without a setup belongs to the first setup).
    if setup::names(&w).is_empty() {
        let cmd = CreateSetup::new(&w, None, None).unwrap_or_else(|e| panic!("{label}: setup: {e}"));
        history.execute(&w, cmd);
    }
    assert!(!setup::names(&w).is_empty(), "{label}: no setup to mount the Picomax on");
    for s in setup::names(&w) {
        let mount = SetSetupMachine::builtin(&w, &s, MILL).unwrap_or_else(|e| panic!("{label}: {s}: {e}"));
        history.execute(&w, mount);
        let post = SetSetupPost::new(&w, &s, Some(PostRef::Named(POST.into())))
            .unwrap_or_else(|e| panic!("{label}: {s}: {e}"));
        history.execute(&w, post);
    }
    if drop_thread_mills {
        let mut dropped = 0usize;
        for (op, e) in setup::operation_order(&w) {
            let kind = model::operation_of(&w, &e)
                .and_then(|o| model::find_by_name(&w, &o.tool))
                .and_then(|t| model::tool_of(&w, &t))
                .map(|t| t.kind);
            if matches!(kind, Some(ToolKind::ThreadMill | ToolKind::ThreadMillSingle)) {
                let cmd = DeleteEntity::new(&w, &op).unwrap_or_else(|e| panic!("{label}: {op}: {e}"));
                history.execute(&w, cmd);
                dropped += 1;
            }
        }
        assert!(dropped > 0 && !setup::operation_order(&w).is_empty(), "{label}: {dropped} dropped");
    }
    for (name, e) in model::named_entities(&w) {
        let Some(mut tool) = model::tool_of(&w, &e).filter(|t| t.rpm > MAX_RPM) else { continue };
        tool.rpm = MAX_RPM;
        let cmd = ChangeTool::new(&w, &name, tool).unwrap_or_else(|e| panic!("{label}: {name}: {e}"));
        history.execute(&w, cmd);
    }
    for (op, _) in setup::operation_order(&w) {
        let cmd = GenerateOperation::new(&w, &op).unwrap_or_else(|e| panic!("{label}: {op}: {e}"));
        history.execute(&w, cmd);
    }
    let mut outcome = readback::post_and_read(&w).unwrap_or_else(|e| panic!("{label}: {e}"));
    if let Ok(problems) = &mut outcome {
        problems.extend(app_readback_problems(&w));
    }
    (label, outcome)
}

/// #7070: the app's own read-back gives its rules the setup stock and the machine travel in the
/// posted work frame. A correct program reads "passed": every rule ran and none has a finding.
fn app_readback_problems(w: &flecs_ecs::prelude::World) -> Vec<String> {
    match posting_readback::readback_document(w) {
        Ok(v) if v.verdict == posting_readback::Verdict::Passed => Vec::new(),
        Ok(v) => vec![format!("app read-back is {}: {:?}", v.verdict.word(), v.rows)],
        Err(why) => vec![format!("app read-back did not post: {why}")],
    }
}

macro_rules! klartext_case {
    ($test:ident, $family:literal, $name:literal) => {
        #[test]
        fn $test() {
            run_case($family, $name, "reads back as Klartext", reads_back_as_klartext);
        }
    };
}

klartext_case!(drill_overfeed_reads_back_as_klartext, "2d", "drill-overfeed");
klartext_case!(edge_work_reads_back_as_klartext, "2d", "edge-work");
klartext_case!(first_part_reads_back_as_klartext, "2d", "first-part");
klartext_case!(hole_work_reads_back_as_klartext, "2d", "hole-work");
klartext_case!(slots_reads_back_as_klartext, "2d", "slots");
klartext_case!(rest_reads_back_as_klartext, "3d", "rest");
klartext_case!(rough_finish_reads_back_as_klartext, "3d", "rough-finish");
klartext_case!(probe_face_reads_back_as_klartext, "probing", "probe-face");

#[test]
fn hole_work_without_thread_mills_reads_back_as_klartext() {
    run_case("2d", "hole-work", "reads back as Klartext without thread mills", reads_back_without_thread_mills);
}

/// #6558: the stepped plunge of each tab entry (feed to Z4, up, feed to Z2, up, feed to Z0 at one
/// XY) reads back clean: `coverage` matches each step to its own read feed. Regression pin.
#[test]
fn contour_tabs_reads_back_as_klartext() {
    let case = CatalogCase {
        family: "2d".into(),
        name: "contour-tabs".into(),
        dir: super::support::repo("examples/catalog/2d/contour-tabs"),
    };
    let (label, outcome) = outcome(&case, false);
    let problems = outcome.unwrap_or_else(|r| panic!("{label}: the Klartext post refuses: {r}"));
    assert!(problems.is_empty(), "{label}: {problems:#?}");
}
