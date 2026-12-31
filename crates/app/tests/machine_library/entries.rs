//! What the machine catalogue states about a file, in the
//! `machine_library` suite directory (#3187): the document's own file is
//! listed (#287), and an entry carries the post that its file names (#6570).
//! Provenance: our own tests.

use std::path::PathBuf;

use camcraft_app::machine::library::{self, MachineEntry, MachineSource};

use super::mill;

#[test]
fn the_catalogue_adds_the_documents_machine_file() {
    let world = camcraft_app::world::new_world();
    assert_eq!(library::enumerate_with(&world, None).len(), camcraft_app::posting::shipped_machines().expect("the shipped machines read").len(), "a built-in mount adds nothing");
    let p = std::env::temp_dir().join(format!("camcraft_machine_library_doc_{}.mch", std::process::id()));
    std::fs::write(&p, mill(|_| {})).expect("write");
    let m = camcraft_app::machine::parse_mch(&mill(|_| {})).expect("parse");
    camcraft_app::machine::set(&world, &p.display().to_string(), Some(&m));
    let list = library::enumerate_with(&world, None);
    assert_eq!(list.len(), camcraft_app::posting::shipped_machines().expect("the shipped machines read").len() + 1);
    assert_eq!(list.last().map(|e| e.source.clone()), Some(MachineSource::File(p.clone())));
    let _ = std::fs::remove_file(&p);
}

/// #6570: a catalogue entry carries the post that its file names, by its
/// name today, and none when the file names none.
#[test]
fn an_entry_carries_the_post_that_the_file_names() {
    let entry = |text: &str| MachineEntry::from_text("T", MachineSource::File(PathBuf::from("t.mch")), text);
    assert_eq!(entry(&mill(|_| {})).named_post, None, "the file names no post");
    let named = mill(|v| v["controller"]["post"] = serde_json::json!("grblHAL"));
    assert_eq!(entry(&named).named_post.as_deref(), Some("grblHAL"));
    assert_eq!(entry("not json").named_post, None, "a file that does not read names none");
    let picomax = library::builtins().into_iter().find(|e| e.name.contains("Picomax")).expect("the Picomax is shipped");
    assert_eq!(picomax.named_post.as_deref(), Some("Heidenhain Klartext"));
}
