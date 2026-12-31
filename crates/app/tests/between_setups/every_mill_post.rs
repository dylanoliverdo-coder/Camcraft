//! #9835: at a setup change each shipped mill post takes Z up to a safe
//! height, names the next setup and stops, or it refuses by name. The walk
//! reads the built-in list, so a new mill post cannot be left out.
//! Provenance: our own fixtures over our own commands; the order on issue
//! #9835 (one rule for all shipped mill posts). No vendor material.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, LoadMachine, SetStock};
use camcraft_app::machine::Kind;
use camcraft_app::operation::SrcRef;
use camcraft_app::posting::{self, builtin_post_text, post_serves, BUILTINS};
use camcraft_app::schema::{BetweenSetups, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_post::post::cnc::{self, Record};
use camcraft_post::post::engine;
use camcraft_post::post::options::OptionValue;

use super::{doc, face, tmp, TOOL};

/// Hold one setup for each program: they refuse a setup change by name.
const ONE_SETUP: &[&str] = &["Makera Carvera", "RichAuto DSP A11", "Heidenhain Klartext"];
/// Lift in the work offset, to the clearance height, when the machine file
/// states no safe Z.
const LIFT_TO_CLEARANCE: &[&str] = &["Heidenhain", "grblHAL", "TinyG", "Grbl 1.1", "FluidNC", "Mach3"];
/// Stop on the marker of the setup change alone. The application always
/// writes `AfterOperation` beside it.
const MARKER_ALONE: &[&str] = &["LinuxCNC", "Tormach PathPilot", "Fanuc", "Mach4"];

/// The mill posts that write a setup change, from the built-in list.
fn stopping_posts() -> Vec<&'static str> {
    let mills: Vec<&str> = BUILTINS.iter().map(|(n, _)| *n).filter(|n| post_serves(n, Kind::Mill)).collect();
    for named in ONE_SETUP.iter().chain(LIFT_TO_CLEARANCE) {
        assert!(mills.contains(named), "{named} is a shipped mill post");
    }
    mills.into_iter().filter(|n| !ONE_SETUP.contains(n)).collect()
}

/// The two-setup job of the suite on a built-in machine.
fn doc_on(machine: &str) -> (World, History) {
    let (world, mut h) = doc();
    h.execute(&world, LoadMachine::builtin(&world, machine).expect("built-in machine"));
    (world, h)
}

/// The same job on the VMC 3-axis with a name for its second setup.
fn doc_named(second: Option<&str>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = || SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock().expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    for (name, setup) in [("Face1", None), ("Face2", second)] {
        h.execute(&world, CreateSetup::new(&world, setup, None).expect("setup"));
        h.execute(&world, stock().expect("setup stock"));
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, face()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("built-in machine"));
    (world, h)
}

/// The choice between setups; a choice that is set already stays.
fn choose(world: &World, h: &mut History, between: BetweenSetups) {
    if posting::post_options(world).between_setups != between {
        super::choose(world, h, between);
    }
}

fn try_post(world: &World, post: &str, options: &[(&str, &str)]) -> Result<String, String> {
    // The tests of this file run at the same time: one folder for each call.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let dir = tmp(&format!("9835-{}", CALLS.fetch_add(1, Ordering::Relaxed)));
    let file = dir.join("prog.nc");
    let extra: BTreeMap<String, OptionValue> =
        options.iter().map(|(k, v)| ((*k).to_owned(), OptionValue::Str((*v).to_owned()))).collect();
    let cps = builtin_post_text(post).expect("built-in post");
    let out = posting::post_script_for_post_with_options(world, &file, &PostRef::Named(post.into()), cps, Some(&extra));
    assert_eq!(out.is_ok(), file.exists(), "{post}: a refused program is not written");
    let _ = std::fs::remove_dir_all(&dir);
    out.map(|p| p.program)
}

fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().map(|w| w.trim_end_matches('*')).collect()
}

/// M0 or M1 on a line of its own (M00 / M01 too).
fn stop_word(line: &str) -> Option<&'static str> {
    words(line).iter().find_map(|w| match *w {
        "M0" | "M00" => Some("M0"),
        "M1" | "M01" => Some("M1"),
        _ => None,
    })
}

/// The lines from the spindle stop of the first setup to the second
/// setup's first operation.
fn gap(post: &str, program: &str) -> Vec<String> {
    let upper = program.to_uppercase();
    let end = upper.find("FACE2").unwrap_or_else(|| panic!("{post}: no second operation\n{program}"));
    // The Centroid writes M05.
    let start = ["M5", "M05"].iter().filter_map(|stop| upper[..end].rfind(stop)).max();
    let start = start.unwrap_or_else(|| panic!("{post}: no spindle stop\n{program}"));
    upper[start..end].lines().map(str::to_owned).collect()
}

/// The stock top of the job in its work offsets.
const STOCK_TOP: f64 = 20.0;

/// A Z lift: a machine-coordinate or reference move, or a rapid in the work
/// offset that ends above the stock top. The cut floor of the job is Z19.5,
/// so a height above 0 is not proof of a lift.
fn lifts(post: &str, line: &str) -> bool {
    let w = words(line);
    let z = w.iter().find_map(|w| w.strip_prefix('Z')).and_then(|z| z.parse::<f64>().ok());
    let Some(z) = z else { return false };
    let reference = w.iter().any(|w| ["G53", "G28", "G30"].contains(w));
    reference || (LIFT_TO_CLEARANCE.contains(&post) && w.iter().any(|w| ["G0", "G00"].contains(w)) && z > STOCK_TOP)
}

/// Z up, then the next setup's name, then one stop of the asked kind.
fn assert_setup_change(post: &str, program: &str, stop: &str) {
    assert_change_to(post, program, stop, "SETUP2");
}

fn assert_change_to(post: &str, program: &str, stop: &str, next: &str) {
    let gap = gap(post, program);
    let text = gap.join("\n");
    let lift = gap.iter().position(|l| lifts(post, l)).unwrap_or_else(|| panic!("{post}: no Z lift\n{text}"));
    let note = gap
        .iter()
        .position(|l| l.contains("SETUP CHANGE - NEXT:") && l.contains(next))
        .unwrap_or_else(|| panic!("{post}: the next setup is not named\n{text}"));
    let at = gap.iter().position(|l| stop_word(l).is_some()).unwrap_or_else(|| panic!("{post}: no stop\n{text}"));
    assert!(lift < note && note < at, "{post}: lift, name, stop in this order\n{text}");
    let stops: Vec<_> = gap.iter().filter_map(|l| stop_word(l)).collect();
    // A tool change by hand in the next preamble can write its own M0 later.
    assert_eq!(stops.first(), Some(&stop), "{post}\n{text}");
    assert_eq!(program.to_uppercase().matches("SETUP CHANGE").count(), 1, "{post}\n{program}");
}

#[test]
fn every_mill_post_lifts_names_and_stops_at_a_setup_change() {
    let (world, mut h) = doc_on("VMC 3-axis");
    let posts = stopping_posts();
    assert!(!posts.is_empty());
    for post in &posts {
        let nc = try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}"));
        assert_setup_change(post, &nc, "M0");
    }
    choose(&world, &mut h, BetweenSetups::OptionalStop);
    for post in &posts {
        let nc = try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}"));
        assert_setup_change(post, &nc, "M1");
    }
    choose(&world, &mut h, BetweenSetups::Continue);
    for post in &posts {
        let nc = try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}"));
        assert!(!nc.to_uppercase().contains("SETUP CHANGE"), "{post}: run straight on, as asked\n{nc}");
    }
}

/// The application takes any setup name with a visible character. One that a
/// comment cannot hold is still a setup change: Z goes up before the stop.
#[test]
fn a_setup_name_that_no_comment_can_hold_still_lifts_and_stops() {
    let (world, _h) = doc_named(Some("()"));
    for post in stopping_posts() {
        let nc = try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}"));
        assert_change_to(post, &nc, "M0", "UNNAMED SETUP");
    }
}

/// The job's own stream with the `AfterOperation` record taken out: the
/// marker of the setup change alone still stops the program.
#[test]
fn the_marker_of_the_setup_change_alone_stops_the_program() {
    let (world, _h) = doc_on("VMC 3-axis");
    let mut records = posting::stream_records(&world).expect("stream");
    let before = records.len();
    records.retain(|r| !matches!(r, Record::Param { name, .. } if name == "AfterOperation"));
    assert_eq!(records.len() + 1, before, "the pause of the job is one record");
    assert!(records.iter().any(|r| matches!(r, Record::Param { name, .. } if name == "SetupChange")));
    let stream = cnc::serialize(&records);
    let machine = serde_json::json!({ "name": "VMC 3-axis", "safeRetractZ": 0.0 });
    for post in MARKER_ALONE {
        let out = engine::run(builtin_post_text(post).expect("built-in post"), &machine, &stream)
            .unwrap_or_else(|why| panic!("{post}: {why}"));
        assert!(out.warnings.is_empty(), "{post}: {:?}", out.warnings);
        assert_setup_change(post, &out.program, "M0");
    }
}

/// The settings that leave a post with no safe Z: no program is written.
#[test]
fn every_mill_post_refuses_a_setup_change_with_no_safe_z() {
    let (world, mut h) = doc_on("VMC 3-axis");
    // The LinuxCNC option None, on a machine that states its safe Z.
    for between in [BetweenSetups::Pause, BetweenSetups::OptionalStop] {
        choose(&world, &mut h, between);
        let why = try_post(&world, "LinuxCNC", &[("retractMode", "none")]).expect_err("no lift is written");
        assert!(why.contains("Setup2") && why.contains("Retract option None"), "{why}");
    }
    choose(&world, &mut h, BetweenSetups::Continue);
    try_post(&world, "LinuxCNC", &[("retractMode", "none")]).expect("runs on when asked");

    // This machine file states no safe Z.
    let (world, _h) = doc_on("LinuxCNC 3-axis");
    for post in stopping_posts() {
        if LIFT_TO_CLEARANCE.contains(&post) {
            let nc = try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}"));
            assert_setup_change(post, &nc, "M0");
            continue;
        }
        let g53: &[(&str, &str)] = match post {
            "Fanuc" | "Haas" | "Mazak" | "Doosan DNM" | "Mach4" | "Centroid CNC12 Mill" => &[("safeRetract", "G53")],
            _ => &[],
        };
        let why = try_post(&world, post, g53).expect_err(post);
        let names_it = ["afe Z retract", "safeRetractZ", "needs machine safe_retract Z"].iter().any(|w| why.contains(w));
        assert!(names_it, "{post}: {why}");
    }
}

#[test]
fn a_one_setup_mill_post_refuses_the_setup_change_by_name() {
    let (world, _h) = doc_on("VMC 3-axis");
    for post in ONE_SETUP {
        let why = try_post(&world, post, &[]).expect_err(post);
        // Klartext asks for its control first; `klartext_builtin/combined_setups.rs` pins its setup change.
        let control_first = *post == "Heidenhain Klartext" && why.contains("controller profile");
        assert!(why.contains("Setup2") || control_first, "{post}: {why}");
    }
}

/// A program with one setup does not read the choice between setups.
#[test]
fn a_program_with_one_setup_has_no_setup_change_on_every_mill_post() {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("box stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    for name in ["Face1", "Face2"] {
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, face()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("built-in machine"));
    let mut programs = Vec::new();
    for between in [BetweenSetups::Pause, BetweenSetups::OptionalStop, BetweenSetups::Continue] {
        choose(&world, &mut h, between);
        let all: Vec<String> = stopping_posts()
            .into_iter()
            .map(|post| try_post(&world, post, &[]).unwrap_or_else(|why| panic!("{post}: {why}")))
            .collect();
        assert!(all.iter().all(|nc| !nc.to_uppercase().contains("SETUP CHANGE")));
        programs.push(all);
    }
    assert!(programs.windows(2).all(|p| p[0] == p[1]), "one setup posts one program for each choice");
    // No setup change, so the LinuxCNC option None still posts.
    try_post(&world, "LinuxCNC", &[("retractMode", "none")]).expect("one setup posts with None");
}
