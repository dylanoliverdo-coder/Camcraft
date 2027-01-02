//! #8945: the hold of the Post dialog and `verify` refuse a separation cut length
//! in the words of the export, which read it alone before.
//! Provenance: our own synthetic punch and the original examples in examples/agie; no HSMWorks material.
use super::{punch, separation};
use camcraft_app::commands::{History, SelectPost, SetPostScriptOptions};
use camcraft_app::posting::{self, agie, AGIE_NOT_RUN};
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use flecs_ecs::prelude::World;

fn choose(world: &World, mm: f64) {
    let post = PostRef::Named(agie::POST.into());
    History::default().execute(world, SetPostScriptOptions::for_post(world, &post, separation(mm)).expect("a real change"));
}

/// The job of an example script as a saved document, with the Agie post chosen and no option set.
fn example(script: &str, assets: &[(&str, &str)]) -> World {
    let tail = script.find("cam.post(").expect("the example posts last");
    let script = format!("{}cam.save(\"job.camproj\");\n", &script[..tail]);
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(temp.path(), "job.camscript", &script, assets);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(temp.path().join("job.camproj")).expect("saved project");
    let world = camcraft_app::world::new_world();
    project::open(&world, &text).expect("the project opens");
    let post = SelectPost::new(&world, PostRef::Named(agie::POST.into())).expect("the post");
    History::default().execute(&world, post);
    world
}

/// The post, the hold and `verify` refuse `world` in one text, which names `cause`. Nothing is written.
fn all_refuse(world: &World, cause: &str) {
    let temp = tempfile::tempdir().expect("temp dir");
    let dest = temp.path().join("REFUSED");
    let real = posting::post_mounts(world, &dest).expect_err("the post refuses");
    assert!(real.contains(cause), "{real}");
    assert_eq!(posting::post_hold(world, false), Err(real.clone()), "the hold");
    assert_eq!(posting::verify_report(world).problems, [real], "verify");
    assert!(!dest.exists(), "nothing is written");
}

/// The hold and `verify` let `world` through, and the post writes it.
fn all_pass(world: &World) {
    assert_eq!(posting::post_hold(world, false), Ok(Some(AGIE_NOT_RUN.to_owned())), "the hold");
    assert_eq!(posting::verify_report(world).problems, Vec::<String>::new(), "verify");
    let temp = tempfile::tempdir().expect("temp dir");
    posting::post_mounts(world, &temp.path().join("WRITTEN")).expect("the post writes the job");
}

const CLOSED: &str = "to 1.0 mm for this closed contour";
const OPEN: &str = "to zero for an open cutoff";

#[test]
fn a_closed_contour_without_its_separation_is_refused_by_the_hold_and_verify() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    all_refuse(&world, CLOSED); // no choice: the default of the post is zero
    choose(&world, 0.5);
    all_refuse(&world, CLOSED);
    choose(&world, 1.0);
    all_pass(&world);
}

#[test]
fn an_open_cutoff_with_a_separation_is_refused_by_the_hold_and_verify() {
    let world = example(
        include_str!("../../../../examples/agie/cutoff-lower.camscript"),
        &[("cutoff-lower.obj", include_str!("../../../../examples/agie/cutoff-lower.obj"))],
    );
    all_pass(&world); // the default of the post is zero, which an open cut needs
    choose(&world, 1.0);
    all_refuse(&world, OPEN);
}

/// A selected DXF circle and a group of punches go through other exports. The two are closed.
#[test]
fn a_dxf_punch_and_a_punch_group_need_the_separation_of_a_closed_contour() {
    let circle = example(
        include_str!("../../../../examples/agie/circle-punch.camscript"),
        &[("circle-punch.dxf", include_str!("../../../../examples/agie/circle-punch.dxf"))],
    );
    let pair = example(
        include_str!("../../../../examples/agie/punch-pair.camscript"),
        &[
            ("pair-left.obj", include_str!("../../../../examples/agie/pair-left.obj")),
            ("pair-right.obj", include_str!("../../../../examples/agie/pair-right.obj")),
        ],
    );
    for world in [circle, pair] {
        all_refuse(&world, CLOSED);
        choose(&world, 1.0);
        all_pass(&world);
    }
}

/// The options of the post call come before the stored ones, for the post of that call only.
#[test]
fn the_separation_of_the_post_call_decides_for_that_call() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let temp = tempfile::tempdir().expect("temp dir");
    let post = |name: &str, mm: f64| {
        posting::post_mounts_with_script_options(&world, &temp.path().join(name), Some(&separation(mm)))
    };
    post("CALL1", 1.0).expect("1.0 mm in the call posts with 0 in the document");
    assert!(temp.path().join("CALL1/CALL1.ISO").exists());
    all_refuse(&world, CLOSED); // the document itself did not change
    choose(&world, 1.0);
    let why = post("CALL0", 0.0).expect_err("0 in the call refuses with 1.0 mm in the document");
    assert!(why.contains(CLOSED), "{why}");
    assert!(!temp.path().join("CALL0").exists(), "nothing is written");
    all_pass(&world);
}
