//! #6547: the Klartext header note is one block up to 72 characters and wraps at a word beyond that.
//! Gate map: covers assets/posts/heidenhain-klartext.cps, post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine, ProgramId};
use serde_json::json;

const NOTE: &str = "Reduced accuracy: model plate was checked to 0.025 mm, not 0.010 mm";

fn header(note: &str) -> Vec<String> {
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/heidenhain-klartext.cps"),
    )
    .expect("the Klartext post");
    let mch = machine::mirror(&parse_mch(include_str!("../../../../assets/machines/fehlmann-picomax55.mch")).unwrap());
    let id = ProgramId { notes: vec![note.into()], ..Default::default() };
    let out = engine::run_program_with(&script, &mch, include_str!("../klartext/contour.cnc"), &json!(null), &id).unwrap();
    out.program
        .lines()
        .skip(1)
        .map_while(|l| l.split_once(' ').and_then(|(_, b)| b.strip_prefix("; ")).map(str::to_owned))
        .collect()
}

#[test]
fn the_accuracy_note_of_the_plate_is_one_block() {
    assert_eq!(NOTE.len(), 67);
    assert_eq!(header(NOTE), [NOTE]);
}

#[test]
fn a_note_of_72_characters_is_one_block_and_73_wraps() {
    let note72 = format!("{NOTE} {}", "x".repeat(72 - NOTE.len() - 1));
    assert_eq!(note72.len(), 72);
    assert_eq!(header(&note72), [note72.as_str()]);
    let note73 = format!("{note72}y");
    assert_eq!(note73.len(), 73);
    assert!(header(&note73).len() > 1);
}

#[test]
fn a_longer_note_wraps_at_a_word_within_72_characters() {
    let long = format!("{NOTE} {NOTE} {NOTE}");
    let lines = header(&long);
    assert!(lines.len() > 1 && lines.iter().all(|l| l.len() <= 72), "{lines:?}");
    assert_eq!(lines.join(" "), long);
}
