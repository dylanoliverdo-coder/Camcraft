//! #8830: the probe of a third setup over chains of three setups, 96 documents.
//! Each one expects the height on the machine, is held, or has the note that
//! names the stated stock and the stock below it.
//! Gate map: covers app::setup_stock_copy, app::posting.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// What Setup2 holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Second {
    /// Its own stock in a different hold: a new block.
    New,
    /// It takes what Setup1 leaves.
    Empty,
    /// The unedited copy.
    Copy,
    /// A block of 15 that the user set.
    Set15,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Doc {
    second: Second,
    cut1: bool,
    cut2: bool,
    own3: bool,
    dz: f64,
}

/// `source` is in force for `setup`. The user picks it, but not an own stock that is there without a pick: such a
/// pick says that another part lies there (#9854), and then the height of the cut part holds the post.
fn pick(world: &World, h: &mut History, setup: &str, source: StockSource) {
    let own = source == StockSource::Own && setup_stock::effective(world, setup) == Some(source);
    if own || setup_stock::stored(world, setup) == Some(source) {
        return;
    }
    if setup_stock::effective(world, setup) == Some(source) {
        h.execute(world, SetSetupStockSource::new(world, setup, StockSource::Own).expect("the other source"));
    }
    h.execute(world, SetSetupStockSource::new(world, setup, source).expect("the source"));
}

/// The document, with the height that stands on the machine under the probe of
/// Setup3: a copy that nobody changed is no word of the user.
fn build(doc: Doc) -> (World, f64) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    set_stock(&world, &mut h, "Setup1", square(20.0), 0.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if doc.second == Second::New {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn"));
    }
    pick(&world, &mut h, "Setup2", if doc.second == Second::Empty { StockSource::FromPrevious } else { StockSource::Own });
    if doc.second == Second::Set15 {
        set_stock(&world, &mut h, "Setup2", square(15.0), 0.0);
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    pick(&world, &mut h, "Setup3", if doc.own3 { StockSource::Own } else { StockSource::FromPrevious });
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("the probe"));
    if doc.dz != 20.0 {
        set_stock(&world, &mut h, "Setup1", square(doc.dz), 0.0);
    }
    let mut real = doc.dz;
    if doc.cut1 {
        real -= 0.5;
        face_from(&world, &mut h, "Setup1", "Face1", real, 80.0);
    }
    match doc.second {
        Second::New => real = 20.0,
        Second::Set15 => real = real.min(15.0),
        Second::Empty | Second::Copy => {}
    }
    if doc.cut2 {
        real -= 0.5;
        face_from(&world, &mut h, "Setup2", "Face2", real, 80.0);
    }
    h.execute(&world, RegenerateProgram::new(&world));
    (world, real)
}

/// The 24 documents with `second` in Setup2.
fn all(second: Second) -> Vec<Doc> {
    let mut out = Vec::new();
    for cut1 in [false, true] {
        for cut2 in [false, true] {
            for own3 in [false, true] {
                out.extend([10.0, 20.0, 40.0].map(|dz| Doc { second, cut1, cut2, own3, dz }));
            }
        }
    }
    out
}

// The table in four tests, so that none runs for a minute.

#[test]
fn the_probe_of_a_third_setup_is_right_or_held_behind_a_new_block() {
    judge_each(Second::New);
}

#[test]
fn the_probe_of_a_third_setup_is_right_or_held_behind_an_empty_setup() {
    judge_each(Second::Empty);
}

#[test]
fn the_probe_of_a_third_setup_is_right_or_held_behind_a_copy() {
    judge_each(Second::Copy);
}

#[test]
fn the_probe_of_a_third_setup_is_right_or_held_or_noted_behind_a_stated_block() {
    judge_each(Second::Set15);
}

fn judge_each(second: Second) {
    let mut bad = Vec::new();
    for doc in all(second) {
        let (world, real) = build(doc);
        let probe = camcraft_app::model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let touch = camcraft_app::model::toolpath_of(&world, &probe).map(|t| t.path.moves[t.path.probes[0].index].to.z);
        let posted = posting::post_setup_unwritten(&world);
        let right = touch.is_some_and(|z| (z - real).abs() < 1e-3);
        let ours = held(&world).len();
        let noted = posted.as_ref().is_ok_and(|p| {
            p.warnings.iter().any(|w| w.contains("ProbeWCS1") && w.contains("at Z 15 mm") && w.contains("ends at Z 10 mm there"))
        });
        let no_cut = !doc.cut1 && !doc.cut2;
        // The stated block of 15 over a stock of 10, where the probe expects 15.
        let two_heights = doc.second == Second::Set15 && doc.dz == 10.0 && touch == Some(15.0);
        // Rows 1 to 4: an old copy, and no cut that brings the real block.
        let old_copy = no_cut && doc.dz != 20.0 && (doc.second == Second::Copy || doc.second == Second::Empty && doc.own3);
        // The real block is carried past the copy, or the piece is a new one.
        let allowed = doc.second == Second::Copy && !doc.own3 && (doc.cut1 && !doc.cut2 || doc.dz == 10.0) && !no_cut
            || doc.second == Second::New && doc.dz == 10.0;
        let ok = (posted.is_err() || right || noted)
            && noted == two_heights
            && (!old_copy || posted.is_err() && ours == 1)
            && (!allowed || ours == 0 && posted.is_ok());
        if !ok {
            bad.push(format!("{doc:?}: real {real}, touch {touch:?}, ours {ours}, noted {noted}, {:?}", posted.err()));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The note is a warning of the program too, with its operation and its kind.
#[test]
fn a_probe_on_a_stated_stock_above_the_first_one_has_a_note_and_posts() {
    let doc = Doc { second: Second::Set15, cut1: false, cut2: false, own3: false, dz: 10.0 };
    let (world, _) = build(doc);
    let notes = |world: &World| {
        let all = posting::verification_report(world).warnings;
        all.into_iter().filter(|w| w.kind == "probe_on_stated_stock").collect::<Vec<_>>()
    };
    let found = notes(&world);
    assert!(found.len() == 1 && found[0].op == "ProbeWCS1", "{found:?}");
    assert!(found[0].message.contains("'Setup2' at Z 15 mm") && found[0].message.contains("'Setup1' ends at Z 10 mm"), "{found:?}");
    let posted = posting::post_setup_unwritten(&world).expect("a note holds nothing");
    assert!(posted.warning_findings().iter().any(|f| f["kind"] == "probe_on_stated_stock" && f["blocks_post"] == false));

    // No note while the first stock is the higher one.
    let (world, _) = build(Doc { dz: 20.0, ..doc });
    assert!(notes(&world).is_empty(), "{:?}", notes(&world));
}
