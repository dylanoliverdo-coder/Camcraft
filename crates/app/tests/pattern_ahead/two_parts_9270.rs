//! #9270 with #9319: an earlier setup made the part narrower, and the part of another copy stands where the side of the first one was
//! cut away. What the earlier setup cut there was the first part only.
//! Provenance: our own synthetic job.

use camcraft_app::commands::{ActivateSetup, SetPatternInstanceEnabled};

use super::*;

/// Setup1 leaves X-12 to X13 of the block, and drills at X3 and X17. The tap has copies at X3 and X17. "Show" has a copy 3, 28 mm
/// away: a part from X16 to X41 stands there, and nobody drilled it at X17. The copies `off` of "Show" are off.
fn answer(off: &[u32]) -> Result<(), String> {
    let (w, mut h) = narrowed(true);
    let hole = |x: f64| drill(5.0, &[x], (TOP, TOP, 4.0));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup1")).expect("Setup1"));
    for (name, x) in [("H1", 3.0), ("H2", 17.0)] {
        add(&w, &mut h, name, &hole(x)).expect("a hole in Setup1");
    }
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("Setup2"));
    add(&w, &mut h, "Show", &hole(-8.0)).expect("a hole in Setup2");
    folder(&w, &mut h, &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 3, spacing: 14.0 }, &["Show"]);
    let key = camcraft_app::pattern_folder::folder_of_member(&w, "Show").expect("folder").0;
    for n in off {
        h.execute(&w, SetPatternInstanceEnabled::new(&w, &key, *n, false).expect("copy"));
    }
    generate(&w, &mut h, "Show").expect("again");
    let mut tap = tap();
    if let OpParams::Drill { holes, .. } = &mut tap.p {
        holes.iter_mut().for_each(|hole| hole.xy.x += 3.0);
    }
    add(&w, &mut h, OP, &tap).expect("in no folder");
    folder(&w, &mut h, &PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 14.0 }, &[OP]);
    generate(&w, &mut h, OP)?;
    post(&w).map(|_| ())
}

#[test]
fn a_part_that_stands_where_the_first_one_was_cut_away_has_not_its_holes() {
    answer(&[2, 3]).expect("copy 2 is in the hole of the first part or in air");
    // With copy 1 off "Show" gets no credit for its path, and its copy 3 shows the part all the same.
    for off in [&[2][..], &[1, 2]] {
        let why = answer(off).expect_err("a part with no hole at X17");
        assert!(why.contains("copy 2") && why.contains("not drilled yet"), "{off:?}: {why}");
    }
}
