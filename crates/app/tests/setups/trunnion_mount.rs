//! #3592: a setup states where its AC trunnion's A pivot stands and the
//! point its work offset is set on. One undoable command writes the
//! pair, the project file keeps it under a version an older reader
//! refuses, the datum transfer carries it, and each section of the post
//! stream states the resolved mount - or the post is refused by name.
//! Provenance: our own setup command tests and project-file contract.

use super::{CreateSetup, History, World, add_tool, box_stock, create_face, new_world, refused, run, setup};
use camcraft_app::commands::SetSetupTrunnion;
use camcraft_app::machine;
use camcraft_app::post::cnc::Record;
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::setup_trunnion::{self, WorkDatum};
use serde_json::{Value, json};

const FILE_PIVOT: [f64; 3] = [0.0, 12.5, -45.0];
const C_OFFSET: [f64; 3] = [0.0, 0.0, 20.0];
const PIVOT: [f64; 3] = [310.0, 75.0, -162.5];

/// An XYZ mill with an A table rotary about X that carries a C rotary.
fn trunnion() -> machine::Machine {
    let text = json!({
        "general": { "model": "XYZAC TRUNNION", "vendor": "Camcraft", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "sign_convention": "table_rh",
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "pivot": FILE_PIVOT,
                  "travel": { "min": -110.0, "max": 30.0 },
                  "parts": [{ "id": "c", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0], "offset": C_OFFSET,
                              "travel": { "min": -360.0, "max": 360.0 } }] },
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -200.0, "max": 200.0 },
                  "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -150.0, "max": 150.0 } }] },
                { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -200.0, "max": 0.0 }, "safe_retract": 0.0,
                  "parts": [{ "id": "head", "name": "head", "type": "head", "spindle": { "min_speed": 1000.0, "max_speed": 18000.0 } }] }
            ] }]
        } },
        "controller": { "rtcp": false },
        "tooling": { "number_of_tools": 16 }
    });
    machine::parse_mch(&text.to_string()).expect("the trunnion parses")
}

/// One setup with a generated face op.
fn job() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 60.0, 60.0, 20.0);
    add_tool(&world, &mut history, "EM-0400-2FL");
    run(&world, &mut history, CreateSetup::new(&world, None, None), "materialize");
    create_face(&world, &mut history, "Face1", 19.5);
    (world, history)
}

fn mount_params(records: &[Record]) -> Vec<(String, [f64; 3])> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Param { name, value } if name.starts_with("Trunnion") => {
                Some((name.clone(), serde_json::from_value(value.clone()).expect("three numbers")))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_trunnion_mount_is_one_undoable_command() {
    let (world, mut history) = job();
    let datum = WorkDatum::Machine([100.0, 0.0, -100.0]);
    assert_eq!(setup_trunnion::stated(&world, Some("Setup1")), (None, None));
    run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", Some(PIVOT), Some(datum)), "state the mount");
    assert_eq!(setup_trunnion::stated(&world, Some("Setup1")), (Some(PIVOT), Some(datum)));
    assert!(history.undo(&world));
    assert_eq!(setup_trunnion::stated(&world, Some("Setup1")), (None, None), "one undo clears the pair");
    assert!(history.redo(&world));
    assert_eq!(setup_trunnion::stated(&world, Some("Setup1")), (Some(PIVOT), Some(datum)));

    let same = format!("{:?}", refused(SetSetupTrunnion::new(&world, "Setup1", Some(PIVOT), Some(datum))));
    assert!(same.contains("already states"), "{same}");
    for bad in [[f64::NAN, 0.0, 0.0], [0.0, f64::NEG_INFINITY, 0.0], [0.0, 0.0, 2.0e5]] {
        let why = format!("{:?}", refused(SetSetupTrunnion::new(&world, "Setup1", Some(bad), None)));
        assert!(why.contains("trunnion A pivot") && why.contains("finite"), "{why}");
        let why = format!("{:?}", refused(SetSetupTrunnion::new(&world, "Setup1", None, Some(WorkDatum::Machine(bad)))));
        assert!(why.contains("stated work datum"), "{why}");
    }
    let _ = refused(SetSetupTrunnion::new(&world, "Nope", Some(PIVOT), None));
    assert_eq!(setup_trunnion::stated(&world, Some("Setup1")), (Some(PIVOT), Some(datum)), "a refusal writes nothing");

    // The datum transfer carries the mount: the same clamping system.
    run(&world, &mut history, CreateSetup::new(&world, None, Some("Setup1")), "transfer datum");
    assert_eq!(setup::active(&world).as_deref(), Some("Setup2"));
    assert_eq!(setup_trunnion::stated(&world, Some("Setup2")), (Some(PIVOT), Some(datum)));
}

#[test]
fn the_mount_saves_under_a_version_an_older_reader_refuses() {
    let (world, mut history) = job();
    let plain: Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");
    assert_eq!(plain["version"], json!(project::PROJECT_VERSION), "a setup that states no mount keeps the version");
    assert!(!plain.to_string().contains("trunnion_pivot") && !plain.to_string().contains("work_datum"));

    for datum in [WorkDatum::APivot, WorkDatum::PartWcs, WorkDatum::CPlatter, WorkDatum::Machine([100.0, 0.0, -100.0])] {
        run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", Some(PIVOT), Some(datum)), "state the mount");
        let text = project::save_text(&world).expect("save");
        let file: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(file["version"], json!(project::TRUNNION_MOUNT_PROJECT_VERSION), "{datum:?}");
        const { assert!(project::TRUNNION_MOUNT_PROJECT_VERSION > project::PROJECT_VERSION) };
        let back = new_world();
        project::open(&back, &text).expect("the file reloads");
        assert_eq!(setup_trunnion::stated(&back, Some("Setup1")), (Some(PIVOT), Some(datum)));
        assert_eq!(project::save_text(&back).expect("save again"), text, "{datum:?}: byte-stable");
        assert!(history.undo(&world));
    }

    // The datum alone steps the version too: it moves every coordinate.
    run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", None, Some(WorkDatum::APivot)), "datum only");
    let text = project::save_text(&world).expect("save");
    let mut file: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["version"], json!(project::TRUNNION_MOUNT_PROJECT_VERSION));

    // A file whose mount no command would accept is corrupt, by name.
    let setups: Vec<usize> = file["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .enumerate()
        .filter(|(_, e)| e["setup"]["work_datum"].is_string())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(setups.len(), 1, "one setup row states the datum");
    file["entities"][setups[0]]["setup"]["trunnion_pivot"] = json!([0.0, 0.0, 1.0e9]);
    let err = project::open(&new_world(), &file.to_string()).expect_err("a pivot past the limit");
    assert!(err.to_string().contains("Setup1") && err.to_string().contains("trunnion A pivot"), "{err}");
}

#[test]
fn a_stated_mount_rides_the_post_stream_or_refuses_the_post() {
    let (world, mut history) = job();
    machine::set(&world, "trunnion.mch", Some(&trunnion()));
    let plain = posting::stream_records(&world).expect("the trunnion job streams");
    assert_eq!(mount_params(&plain), Vec::new(), "a setup that states none states no PARAM");
    assert_eq!(setup_trunnion::effective(&world, Some("Setup1")), Ok(None));

    // The setup's pivot wins; the datum is the C platter centre on it.
    run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", Some(PIVOT), None), "state the pivot");
    let stream = posting::stream_records(&world).expect("streams");
    let centre = [PIVOT[0] + C_OFFSET[0], PIVOT[1] + C_OFFSET[1], PIVOT[2] + C_OFFSET[2]];
    let want: Vec<(String, [f64; 3])> =
        [("TrunnionAPivot", PIVOT), ("TrunnionWcsOffset", [0.0; 3]), ("TrunnionWorkDatum", centre)]
            .into_iter()
            .map(|(n, v)| (n.to_owned(), v))
            .collect();
    assert_eq!(mount_params(&stream), want);
    let last = stream.iter().rposition(|r| matches!(r, Record::Param { name, .. } if name == "TrunnionWorkDatum")).expect("stated");
    let open = stream.iter().position(|r| matches!(r, Record::Section { begin: true })).expect("a section");
    assert!(last < open, "the mount is stated before its section opens");
    let without: Vec<&Record> = stream
        .iter()
        .filter(|r| !matches!(r, Record::Param { name, .. } if name.starts_with("Trunnion")))
        .collect();
    assert_eq!(without, plain.iter().collect::<Vec<_>>(), "nothing else in the stream moves");

    // The datum on the A pivot, with the machine file's pivot.
    run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", None, Some(WorkDatum::APivot)), "datum on the pivot");
    let m = setup_trunnion::effective(&world, Some("Setup1")).expect("resolves").expect("stated");
    assert_eq!((m.a_pivot, m.work_datum), (FILE_PIVOT, FILE_PIVOT));

    // No pivot in the setup or the machine file: the post is refused.
    let mut bare = trunnion();
    bare.axes.iter_mut().filter(|a| a.name == "A").for_each(|a| a.pivot = None);
    machine::set(&world, "bare.mch", Some(&bare));
    let why = posting::stream_records(&world).expect_err("no pivot anywhere");
    assert!(why.contains("Face1") && why.contains("Setup1") && why.contains("neither the setup nor machine"), "{why}");
    run(&world, &mut history, SetSetupTrunnion::new(&world, "Setup1", Some(PIVOT), Some(WorkDatum::APivot)), "the setup states it");
    assert_eq!(mount_params(&posting::stream_records(&world).expect("the setup's pivot serves")).len(), 3);

    // A mount on a machine that is no trunnion has no meaning: refused.
    machine::set(&world, "", None);
    let why = posting::stream_records(&world).expect_err("no trunnion");
    assert!(why.contains("trunnion pivot or work datum"), "{why}");
}

#[path = "trunnion_datums.rs"]
mod datums;
