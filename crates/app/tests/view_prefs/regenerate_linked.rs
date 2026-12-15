//! #6721: "Regenerate toolpaths when a linked model changes" rides the
//! per-user file: written only when on, the absent key reads as off, and a
//! file with the key still loads in a build that does not know it (serde
//! ignores unknown keys, pinned here by a file with a foreign key).
//! Provenance: our own tests, specced from the issue's "Done means".

use super::dir;
use camcraft_app::prefs::{self, FILE_NAME, ViewPrefs};

#[test]
fn regenerate_linked_survives_a_restart_and_off_is_the_absent_key() {
    let path = dir("regen-linked").join(FILE_NAME);
    assert!(!ViewPrefs::default().regenerate_linked, "off by default");
    assert!(!ViewPrefs::default().to_json().contains("regenerateLinkedModels"), "off is the absent key");
    let on = ViewPrefs { regenerate_linked: true, ..ViewPrefs::default() };
    assert!(on.to_json().contains("\"regenerateLinkedModels\": true"), "{}", on.to_json());
    prefs::save(&path, &on).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, on, "the choice survives a restart");
    prefs::save(&path, &ViewPrefs::default()).expect("save off");
    assert!(!prefs::load(&path).0.regenerate_linked, "off again");
}

#[test]
fn a_file_without_the_key_reads_off_and_a_newer_key_beside_it_is_ignored() {
    let (old, notes) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1","checkForUpdates":false}"#).expect("old file");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!old.regenerate_linked, "a file from before #6721 reads off");
    // An older build reads a file of this build the same way it reads this
    // newer key: an unknown key is ignored, the rest stands.
    let (newer, notes) =
        ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1","regenerateLinkedModels":true,"someLaterKey":1}"#)
            .expect("newer file");
    assert!(notes.is_empty(), "{notes:?}");
    assert!(newer.regenerate_linked);
}
