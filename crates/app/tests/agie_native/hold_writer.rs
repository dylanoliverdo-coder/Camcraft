//! #9685: the hold of the Post dialog and `verify` refuse a job in the words of the export for each
//! refusal of the code that builds the controller files. Before, only the post asked that code.
//! Provenance: CAMCraft's original synthetic examples in examples/agie.
use super::separation;
use camcraft_app::commands::{History, SelectPost, SetPostScriptOptions};
use camcraft_app::posting::{self, agie, AGIE_NOT_RUN};
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use flecs_ecs::prelude::World;

/// An example script and its drawings or solids.
type Example = (&'static str, &'static [(&'static str, &'static str)]);

/// Texts of an example, and what stands there instead.
type Edits = &'static [(&'static str, &'static str)];

macro_rules! example {
    ($script:literal, $($asset:literal),+) => {
        (
            include_str!(concat!("../../../../examples/agie/", $script, ".camscript")),
            &[$(($asset, include_str!(concat!("../../../../examples/agie/", $asset)))),+],
        )
    };
}

const DIE: Example = example!("die-plate", "die-plate.obj");
const DIE_PAIR: Example = example!("die-pair", "die-pair.obj");
const CUTOFF: Example = example!("cutoff-lower", "cutoff-lower.obj");
const FINE: Example = example!("fine-punch", "punch.obj");
const PAIR: Example = example!("punch-pair", "pair-left.obj", "pair-right.obj");
const CIRCLE: Example = example!("circle-punch", "circle-punch.dxf");
const TANGENT: Example = example!("rounded-punch", "rounded-punch.dxf");
const DRAWN_DIE: Example = example!("reentrant-die", "reentrant-die.dxf");

/// The job of `script` as a saved document with the Agie post and the separation of its post call.
fn document(script: &str, assets: &[(&str, &str)]) -> World {
    let tail = script.find("cam.post(").expect("the example posts last");
    let open = script[tail..].contains("separationLengthMm: 0}");
    let script = format!("{}cam.save(\"job.camproj\");\n", &script[..tail]);
    let temp = tempfile::tempdir().expect("temp dir");
    let out = super::quality::run(temp.path(), "job.camscript", &script, assets);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = std::fs::read_to_string(temp.path().join("job.camproj")).expect("saved project");
    let world = camcraft_app::world::new_world();
    project::open(&world, &text).expect("the project opens");
    let post = PostRef::Named(agie::POST.into());
    let mut h = History::default();
    h.execute(&world, SelectPost::new(&world, post.clone()).expect("the post"));
    if !open {
        h.execute(&world, SetPostScriptOptions::for_post(&world, &post, separation(1.0)).expect("a real change"));
    }
    world
}

/// Each row changes one example by text, and names a part of the refusal of its writer.
#[test]
fn the_hold_and_verify_refuse_what_the_writer_refuses() {
    const RA035: (&str, &str) = ("AGIE_QN2", "AGIE_BERCO_RA035");
    let rows: [(&str, Example, Edits, &str); 7] = [
        ("a die at CCB035", DIE, &[RA035], "Quality CCB035 is qualified for one closed punch only"),
        ("an open cutoff at CCB035", CUTOFF, &[RA035], "Quality CCB035 is qualified for one closed punch only"),
        ("a CCB035 punch of 15 mm", FINE, &[("dz: 20", "dz: 15"), ("[0, 0, 20]", "[0, 0, 15]"), ("top_z: 20", "top_z: 15"), (" 20\n", " 15\n")], "CCB035 quality has no measured offset"),
        ("two punches that meet", PAIR, &[("start: [1, 0]", "start: [-5, 0]")], "The works CUT1 and CUT2 share a cutting area"),
        ("a circle with its hole off the axis", CIRCLE, &[("start: [-17, 0]", "start: [-17, 1]")], "exact horizontal or vertical radius"),
        ("a round punch in a thick plate", TANGENT, &[("dz: 20", "dz: 40"), ("[0, 0, 20]", "[0, 0, 40]"), ("top_z: 20", "top_z: 40")], "20 mm stock height"),
        ("a drawn die in a thick plate", DRAWN_DIE, &[("dz: 20", "dz: 40"), ("[0, 0, 20]", "[0, 0, 40]"), ("top_z: 20", "top_z: 40")], "die opening requires the qualified 20 mm stock height"),
    ];
    let mut bad = Vec::new();
    for (name, (script, assets), edits, why) in rows {
        let edit = |text: &str| edits.iter().fold(text.replace("\r\n", "\n"), |t, (from, to)| t.replace(from, to));
        let assets: Vec<_> = assets.iter().map(|(file, text)| (*file, edit(text))).collect();
        let assets: Vec<_> = assets.iter().map(|(file, text)| (*file, text.as_str())).collect();
        let world = document(&edit(script), &assets);
        let temp = tempfile::tempdir().expect("temp dir");
        let dest = temp.path().join("REFUSED");
        let real = posting::post_mounts(&world, &dest).map(|_| ());
        let hold = posting::post_hold(&world, false);
        let verify = posting::verify_report(&world).problems;
        let same = real.as_ref().is_err_and(|e| e.contains(why) && hold.as_ref() == Err(e) && verify == [e.clone()]);
        if !same || dest.exists() {
            bad.push(format!("{name}:\n  post   {real:?}\n  hold   {hold:?}\n  verify {verify:?}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Each example of the folder posts, and the hold and `verify` let it through.
#[test]
fn each_example_passes_the_hold_and_verify_and_posts() {
    let examples: [(&str, Example); 18] = [
        ("circle-punch", CIRCLE),
        ("cutoff-lower", CUTOFF),
        ("cutoff-upper", example!("cutoff-upper", "cutoff-upper.obj")),
        ("die-pair", DIE_PAIR),
        ("die-plate", DIE),
        ("fine-punch", FINE),
        ("north-circle", example!("north-circle", "north-circle.dxf")),
        ("notched-punch", example!("notched-punch", "notched-punch.obj")),
        ("oblique-punch", example!("oblique-punch", "oblique-punch.obj")),
        ("punch", example!("punch", "punch.obj")),
        ("punch-grid", example!("punch-grid", "pair-left.obj")),
        ("punch-pair", PAIR),
        ("punch-trio", example!("punch-trio", "pair-left.obj")),
        ("racetrack", example!("racetrack", "racetrack.dxf")),
        ("reentrant-die", DRAWN_DIE),
        ("rounded-punch", TANGENT),
        ("slope-punch", example!("slope-punch", "slope-punch.obj")),
        ("three-corner-punch", example!("three-corner-punch", "three-corner-punch.dxf")),
    ];
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/agie");
    let scripts = std::fs::read_dir(folder).expect("the examples").filter(|f| {
        f.as_ref().is_ok_and(|f| f.path().extension().is_some_and(|e| e == "camscript"))
    });
    assert_eq!(scripts.count(), examples.len(), "a new example is in this list too");
    for (name, (script, assets)) in examples {
        let world = document(script, assets);
        assert_eq!(posting::post_hold(&world, false), Ok(Some(AGIE_NOT_RUN.to_owned())), "{name}: the hold");
        assert_eq!(posting::verify_report(&world).problems, Vec::<String>::new(), "{name}: verify");
        let temp = tempfile::tempdir().expect("temp dir");
        let files = posting::post_mounts(&world, &temp.path().join("WRITTEN")).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert!(files.iter().all(|f| !f.posted.bundle_files.is_empty()), "{name}: the job is written");
    }
}
