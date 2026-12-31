//! #8830: the touch of "Probe work offset" on the stock that a third setup
//! takes. It is on the real stock, or the post is held, or the program has the
//! note of a stated stock.
//! Gate map: covers app::setup_stock_copy, app::posting.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// The Z that the work-offset probe `name` expects.
fn touch(world: &World, name: &str) -> f64 {
    let probe = camcraft_app::model::find_by_name(world, name).expect("probe");
    let path = camcraft_app::model::toolpath_of(world, &probe).expect("the probe has a path").path;
    path.moves[path.probes[0].index].to.z
}

/// [`standing`] with the probe as the only operation of Setup3, turned about Z.
fn only_the_probe(turn: f64) -> (World, History) {
    let (world, mut h) = standing(None, 65.0);
    h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, "Face3").expect("delete"));
    if turn != 0.0 {
        // A setup does not turn while its probe has a target.
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("probe off"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, turn]).expect("turn"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("probe on"));
    }
    assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::FromPrevious));
    h.execute(&world, RegenerateProgram::new(&world));
    (world, h)
}

/// Each way out that a refusal names posts, with the touch on the real stock.
/// Setup3 still has its own old block of 20 there, also when it is turned.
#[test]
fn the_ways_out_of_the_hold_lead_to_the_right_touch() {
    for (state_it, turn) in [(false, 0.0), (true, 0.0), (false, 90.0), (false, 180.0), (true, 90.0)] {
        let (world, mut h) = only_the_probe(turn);
        first_stock(&world, &mut h, 10.0);
        assert_eq!(held(&world).len(), 1, "state_it={state_it}, turn {turn}: {:?}", held(&world));
        assert!(posting::post_setup_unwritten(&world).is_err());
        if state_it {
            set_stock(&world, &mut h, "Setup2", square(10.0), 0.0);
        } else {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        }
        h.execute(&world, RegenerateProgram::new(&world));
        let posted = posting::post_setup_unwritten(&world);
        assert!(posted.is_ok(), "state_it={state_it}, turn {turn}: {:?}", posted.err());
        let z = touch(&world, "ProbeWCS1");
        assert!((z - 10.0).abs() < 1e-6, "state_it={state_it}, turn {turn}: the touch expects Z{z}");
    }
}

/// Setup3 takes what Setup2 leaves, so its own block of a different height does
/// not move the touch. A copy and a stated block of 20 in Setup2 give the same.
#[test]
fn the_own_block_of_a_setup_that_takes_an_earlier_stock_does_not_move_the_touch() {
    for stated in [false, true] {
        for own in [10.0, 22.0, 40.0] {
            let (world, mut h) = only_the_probe(0.0);
            if stated {
                set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
            }
            set_stock(&world, &mut h, "Setup3", square(own), 0.0);
            assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::FromPrevious));
            h.execute(&world, RegenerateProgram::new(&world));
            let z = touch(&world, "ProbeWCS1");
            assert!((z - 20.0).abs() < 1e-6, "stated={stated}, own {own}: the touch expects Z{z}");
            assert!(held(&world).is_empty(), "stated={stated}, own {own}: {:?}", held(&world));
        }
    }
}

/// The note gives the height of the stated stock, not of the own old block of
/// the probed setup, also in a setup that is turned about Z.
#[test]
fn the_note_names_the_height_of_the_stated_stock() {
    for turn in [0.0, 90.0] {
        let (world, mut h) = only_the_probe(turn);
        set_stock(&world, &mut h, "Setup1", square(10.0), 0.0);
        set_stock(&world, &mut h, "Setup2", square(15.0), 0.0);
        h.execute(&world, RegenerateProgram::new(&world));
        let z = touch(&world, "ProbeWCS1");
        assert!((z - 15.0).abs() < 1e-6, "turn {turn}: the touch expects Z{z}");
        let notes = camcraft_app::setup_stock_copy::texts(&world, None);
        assert!(notes.len() == 1 && notes[0].contains("'Setup2' at Z 15 mm"), "turn {turn}: {notes:?}");
        assert!(notes[0].contains("'Setup1' ends at Z 10 mm"), "turn {turn}: {notes:?}");
        let posted = posting::post_setup_unwritten(&world);
        assert!(posted.is_ok(), "turn {turn}, a note holds nothing: {:?}", posted.err());
    }
}

/// Whether `posted` has the note of a stated stock, as a text and as a kind.
fn has_note(posted: &posting::Posted) -> bool {
    let kinds = posted.warning_kinds.iter().filter(|k| **k == posting::PostWarningKind::StatedStock).count();
    let texts = posted.warnings.iter().filter(|w| w.contains("expects the stock that you set in setup 'Setup2'")).count();
    assert_eq!(kinds, texts, "{:?} {:?}", posted.warning_kinds, posted.warnings);
    assert!(kinds <= 1, "one note for the one probe: {:?}", posted.warnings);
    kinds == 1
}

/// A post in more than one file gives the note to the file with the probe only:
/// one file for each operation, and one for each machine and post.
#[test]
fn only_the_file_with_the_probe_has_the_note() {
    let (world, mut h) = standing(None, 65.0);
    set_stock(&world, &mut h, "Setup1", square(15.0), 0.0);
    set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
    // Setup4 has its own post, so it is the second file of `post_mounts`.
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup3")).expect("Setup4"));
    set_stock(&world, &mut h, "Setup4", square(20.0), 0.0);
    face_from(&world, &mut h, "Setup4", "Face4", 18.5, 65.0);
    let haas = Some(camcraft_app::schema::PostRef::Named("Haas".into()));
    h.execute(&world, camcraft_app::commands::SetSetupPost::new(&world, "Setup4", haas).expect("own post"));
    h.execute(&world, RegenerateProgram::new(&world));

    let dir = tempfile::tempdir().expect("folder");
    let files = posting::post_per_op(&world, dir.path(), "PROG").expect("one file for each operation");
    let noted: Vec<(&str, bool)> = files.iter().map(|f| (f.op.as_str(), has_note(&f.posted))).collect();
    assert_eq!(noted, [("ProbeWCS1", true), ("Face3", false), ("Face4", false)]);

    let files = posting::post_mounts(&world, &dir.path().join("MOUNTS.nc")).expect("one file for each mount");
    let noted: Vec<(Vec<String>, bool)> = files.iter().map(|f| (f.mount.setups.clone(), has_note(&f.posted))).collect();
    assert_eq!(noted, [(vec!["Setup3".to_owned()], true), (vec!["Setup4".to_owned()], false)]);
}

/// The touch on a leaned block that nobody changed is on that block, so this
/// check says nothing.
#[test]
fn an_equal_block_under_a_leaned_probe_gives_no_hold_and_no_note() {
    let mut bad = Vec::new();
    for stated in [false, true] {
        let (world, mut h) = standing(None, 65.0);
        if stated {
            set_stock(&world, &mut h, "Setup2", square(20.0), 0.0);
        }
        // The probe goes on again after the lean, so its target is a new one.
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("probe off"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [5.0, 0.0, 0.0]).expect("lean"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("probe on"));
        h.execute(&world, RegenerateProgram::new(&world));
        let said = [held(&world), camcraft_app::setup_stock_copy::texts(&world, None)].concat();
        if !said.is_empty() {
            bad.push(format!("stated={stated}: {said:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A probe in Setup1 removes no stock, so the simulation does not start there.
#[test]
fn a_probe_in_a_setup_before_does_not_bring_the_real_block() {
    let (world, mut h) = standing(None, 65.0);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("the probe of Setup1"));
    first_stock(&world, &mut h, 40.0);
    assert_eq!(held(&world).len(), 1, "{:?}", held(&world));
}
