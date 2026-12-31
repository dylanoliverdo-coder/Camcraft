//! #8984: no two rows of the operation list show one name, whatever door
//! the name enters by, and a file that already has the conflict opens with
//! a note.
//! Provenance: our own document model.

use camcraft_app::commands::{
    AddProgramEntry, CreateOperation, CreatePatternFolder, DeleteOperation, History, PasteOperation, RenameOperation,
};
use camcraft_app::model;
use camcraft_app::operation::{free_name, AfterOperation, SrcRef};
use camcraft_app::program_entry;
use camcraft_app::project;
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::{add, label, params, seed};

const TOOL: &str = "EM-0400-2FL";

/// What each row of the operation list shows, in list order.
fn shown(world: &World) -> Vec<String> {
    program_entry::sequence(world).into_iter().map(|(key, e)| model::operation_label(world, &key, &e)).collect()
}

/// No two rows show one name, and the saved document opens with no note
/// and the same names.
fn assert_one_name_each(world: &World, when: &str) {
    let names = shown(world);
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "{when}: two rows show one name: {names:?}");
    let back = new_world();
    let notes = project::open_noted(&back, &project::save_text(world).expect("save")).expect(when);
    assert!(notes.is_empty(), "{when}: {notes:?}");
    assert_eq!(shown(&back), names, "{when}");
}

fn folder(world: &World, member: &str) -> CreatePatternFolder {
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 70.0 };
    CreatePatternFolder::new(world, &kind, PatternOrder::ByTool, &[member.to_owned()]).expect("folder")
}

fn rename(world: &World, history: &mut History, key: &str, to: &str) {
    history.execute(world, RenameOperation::new(world, key, to).expect("rename"));
}

#[test]
fn a_new_operation_never_takes_a_name_that_a_row_shows() {
    let (world, mut history) = seed();
    add(&world, &mut history, "Face1");
    rename(&world, &mut history, "Face1", "Face2");
    // The automatic name skips the shown name; a stated name and a paste are refused.
    assert_eq!(free_name(&world, "Face").as_deref(), Some("Face3"));
    let stated = CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, params()).err().expect("stated name");
    assert!(stated.to_string().contains("'Face2' already exists"), "{stated}");
    let source = model::find_by_name(&world, "Face1").and_then(|e| model::operation_of(&world, &e)).expect("source");
    assert!(PasteOperation::new(&world, "Face2", source.clone(), Vec::new()).is_err(), "paste onto a shown name");
    add(&world, &mut history, "Face3");
    history.execute(&world, PasteOperation::new(&world, "Face4", source, Vec::new()).expect("free name"));
    assert_eq!(shown(&world), ["Face2", "Face3", "Face4"]);
    assert_one_name_each(&world, "after the new rows");
}

#[test]
fn a_new_folder_or_pause_never_takes_a_name_that_a_row_shows() {
    let (world, mut history) = seed();
    add(&world, &mut history, "Face1");
    add(&world, &mut history, "Face2");
    rename(&world, &mut history, "Face1", "Pattern1");
    let first = folder(&world, "Face1");
    assert_eq!(first.name(), "Pattern2", "an operation shows Pattern1");
    history.execute(&world, first);
    rename(&world, &mut history, "Pattern2", "Pattern3");
    let second = folder(&world, "Face2");
    assert_eq!(second.name(), "Pattern4", "a folder shows Pattern3");
    history.execute(&world, second);
    // An operation reads the folder labels too.
    assert!(CreateOperation::new(&world, "Pattern3", TOOL, SrcRef::Stock, params()).is_err());

    // A pause is a row: it takes no shown name, and no label takes its key.
    let pause = |world: &World| AddProgramEntry::new(world, AfterOperation::ProgramStop, None).expect("pause");
    let key = pause(&world).name().to_owned();
    rename(&world, &mut history, "Face2", &key);
    let made = pause(&world);
    let made_key = made.name().to_owned();
    assert_ne!(made_key, key, "an operation shows {key}");
    history.execute(&world, made);
    assert!(RenameOperation::new(&world, "Face1", &made_key).is_err(), "no label takes the key of a pause");
    assert_one_name_each(&world, "after the folders and the pause");
}

#[test]
fn undo_and_redo_never_leave_two_rows_with_one_name() {
    let (world, mut history) = seed();
    add(&world, &mut history, "Face1");
    rename(&world, &mut history, "Face1", "Face2");
    history.execute(&world, DeleteOperation::new(&world, "Face1").expect("delete"));
    // Both names are free now: the deleted row shows nothing.
    add(&world, &mut history, "Face2");
    rename(&world, &mut history, "Face2", "Face1");
    assert_eq!(free_name(&world, "Face").as_deref(), Some("Face3"));
    add(&world, &mut history, "Face3");
    let last = shown(&world);
    for step in 1..=6 {
        history.undo(&world);
        assert_one_name_each(&world, &format!("undo {step}"));
    }
    assert!(shown(&world).is_empty(), "six steps back is the document with no operation");
    for step in 1..=6 {
        history.redo(&world);
        assert_one_name_each(&world, &format!("redo {step}"));
    }
    assert_eq!(shown(&world), last);
}

/// A saved file of Face1, Face2 and the folder Pattern1 with the stated
/// labels: the app before #8984 could save such a file.
fn file_with(labels: &[(&str, &str)]) -> String {
    let (world, mut history) = seed();
    add(&world, &mut history, "Face1");
    add(&world, &mut history, "Face2");
    history.execute(&world, folder(&world, "Face2"));
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("JSON");
    for (key, label) in labels {
        let row = file["entities"].as_array_mut().expect("rows").iter_mut().find(|e| e["name"] == *key).expect("row");
        let payload = if row["pattern"].is_object() { "pattern" } else { "operation" };
        row[payload]["label"] = serde_json::json!(label);
    }
    file.to_string()
}

#[test]
fn a_file_with_two_rows_of_one_name_opens_with_a_note() {
    // (labels in the file, how many rows lose theirs)
    let cases: [(&[(&str, &str)], usize); 6] = [
        (&[("Face1", "Face2")], 1),
        (&[("Face1", "Pattern1")], 1),
        (&[("Pattern1", "Face1")], 1),
        (&[("Face1", "Face2"), ("Face2", "Face1")], 2),
        (&[("Face1", "Rough top"), ("Face2", "Rough top")], 1),
        (&[("Face1", "Rough top"), ("Pattern1", "Rough top")], 1),
    ];
    for (labels, dropped) in cases {
        let world = new_world();
        let notes = project::open_noted(&world, &file_with(labels)).expect("the file opens");
        assert_eq!(notes.len(), dropped, "{labels:?}: {notes:?}");
        for (key, name) in labels {
            // The note names each row that lost its label, and no other row.
            let noted = notes.iter().any(|n| n.contains(&format!("'{key}' had the name '{name}'")));
            assert_eq!(label(&world, key), if noted { *key } else { *name }, "{labels:?}: {notes:?}");
        }
        assert_one_name_each(&world, "after the repair");
    }

    // A pause is a row too: a label equal to its key is dropped, with one note.
    let (world, mut history) = seed();
    add(&world, &mut history, "Face1");
    let pause = AddProgramEntry::new(&world, AfterOperation::ProgramStop, None).expect("pause");
    let key = pause.name().to_owned();
    history.execute(&world, pause);
    let mut file: serde_json::Value = serde_json::from_str(&project::save_text(&world).expect("save")).expect("JSON");
    let row = file["entities"].as_array_mut().expect("rows").iter_mut().find(|e| e["name"] == "Face1").expect("row");
    row["operation"]["label"] = serde_json::json!(key);
    let world = new_world();
    let notes = project::open_noted(&world, &file.to_string()).expect("the file opens");
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(&format!("'Face1' had the name '{key}'")), "{notes:?}");
    assert_eq!(label(&world, "Face1"), "Face1", "Face1 shows its key");
    assert_one_name_each(&world, "after the pause repair");
}

#[test]
fn labels_with_no_conflict_stay_and_give_no_note() {
    let world = new_world();
    // A label equal to the row's own key is no conflict.
    let labels = [("Face1", "Top"), ("Face2", "Face2"), ("Pattern1", "Row")];
    let notes = project::open_noted(&world, &file_with(&labels)).expect("open");
    assert!(notes.is_empty(), "{notes:?}");
    for (key, name) in labels {
        assert_eq!(label(&world, key), name);
    }
}
