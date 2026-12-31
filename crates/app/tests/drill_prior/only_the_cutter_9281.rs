//! #9281: rows where only the cutter can meet the block at a copy. The law of the shank and the holder (#9212) has nothing to say there,
//! so each row shows the reading of the whole tool by itself.
//! Provenance: our own synthetic fixtures.

use super::*;

/// A drill of `diameter` with a flute of 60 mm and a shank as thin: no band is wider than the cutter under the top.
fn only_a_cutter(d: &mut Doc, diameter: f64) {
    let w = &d.world;
    let tool = Tool { diameter, shank_d: diameter, flute_len: 60.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "Only", tool).expect("tool"));
}

/// More than 256 copies are not read one by one. A path that is not all over the block is held then.
#[test]
fn a_cutter_at_257_copies_over_the_edge_is_held() {
    let mut d = block_in("Setup1");
    only_a_cutter(&mut d, 6.0);
    d.add("Op", "Only", part(), holes(30.0, 31.0, 31.0));
    put_in_folder(&mut d, &["Op"], ([1.0, 0.0, 0.0], 257, 0.01), PatternOrder::ByTool, &[]);
    let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
    assert!(tp.path.notes.iter().any(|n| n.contains("cannot be read")), "{:?}", tp.path.notes);
    assert_eq!(tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count(), 2, "{:?}", tp.warnings);
}

/// A round of 100 mm that Setup2 takes turned by half a facet: its mesh ends 0.24 mm inside of the true bar, and so does the box round the
/// mesh. The drill is 0.1 mm beside the mesh and 0.14 mm in the bar.
#[test]
fn a_cutter_past_the_end_of_the_mesh_of_a_turned_round_is_held() {
    let at = |from_the_axis: f64| {
        let mut d = block_in("Setup1");
        d.declare(StockShape::Cylinder { diameter: 100.0, height: 30.0 });
        d.activate("Setup2");
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 5.625]).expect("turned"));
        only_a_cutter(&mut d, 1.0);
        d.add("Op", "Only", part(), holes(0.0, 100.0 + from_the_axis, 31.0));
        put_in_folder(&mut d, &["Op"], (BACK, 2, 100.0), PatternOrder::ByTool, &[]);
        named(&d, "Op")
    };
    // The two holes are at one place, and the second one goes down in the first.
    assert_eq!(at(50.36), (1, 0), "in the true bar");
    assert_eq!(at(51.0), (0, 0), "0.5 mm beside it");
}

/// The same bar, and a hole that a far copy brings into it. The finding stays with a copy more, whatever the pitch is.
#[test]
fn a_copy_more_keeps_the_finding_in_a_turned_round() {
    for pitch in [28.1, 27.93, 31.37] {
        for first in [50.3, 50.36, 50.41] {
            let at = |off: &[u32]| {
                let mut d = block_in("Setup1");
                d.declare(StockShape::Cylinder { diameter: 100.0, height: 30.0 });
                d.activate("Setup2");
                let w = &d.world;
                d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 5.625]).expect("turned"));
                only_a_cutter(&mut d, 3.0);
                d.add("Op", "Only", part(), holes(0.0, 1.0 + first + 15.0 * pitch, 31.0));
                put_in_folder(&mut d, &["Op"], (BACK, 16, pitch), PatternOrder::ByTool, off);
                named(&d, "Op").0
            };
            let but = |on: &[u32]| (1..=16).filter(|n| !on.contains(n)).collect::<Vec<u32>>();
            let few = at(&but(&[1, 16]));
            assert!(few > 0, "copy 16 is in the true bar, {pitch} {first}");
            for more in [2, 8, 15] {
                assert!(at(&but(&[1, more, 16])) >= few, "and with copy {more} on, {pitch} {first}");
            }
        }
    }
}
