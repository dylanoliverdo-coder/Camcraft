//! #6384: the separation gap that the desktop shows before the post step is the post's own refusal.
//! Provenance: our synthetic rectangular punch; no HSMWorks material.
use super::super::*;

fn choose(world: &World, mm: f64) {
    let post = PostRef::Named(agie::POST.into());
    History::default().execute(world, SetPostScriptOptions::for_post(world, &post, separation(mm)).unwrap());
}

#[test]
fn the_gap_before_the_post_step_is_the_posts_own_refusal_and_posting_is_unchanged() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("GAPTEST");
    // No choice: the post default is zero, which a closed contour refuses.
    let gap = agie::separation_gap(&world).expect("the default separation is zero");
    assert_eq!(gap.setup, "");
    let why = posting::post_mounts(&world, &dest).unwrap_err();
    assert!(why.contains(&gap.cause), "{why} / {}", gap.cause);
    for mm in [0.0, 0.5] {
        choose(&world, mm);
        let gap = agie::separation_gap(&world).unwrap_or_else(|| panic!("{mm} mm is a gap"));
        let why = posting::post_mounts(&world, &dest).unwrap_err();
        assert!(why.contains(&gap.cause), "{why} / {}", gap.cause);
        assert!(!dest.exists(), "a refused post writes nothing");
    }
    // The limit is met: no gap, and the post writes.
    choose(&world, 1.0);
    assert_eq!(agie::separation_gap(&world), None);
    posting::post_mounts(&world, &dest).expect("native post with one millimetre");
}

#[test]
fn another_post_has_no_such_requirement() {
    let world = punch(20.0, [0.0, 0.0, 20.0], [-30.0, 0.0]);
    assert!(agie::separation_gap(&world).is_some());
    History::default().execute(&world, SelectPost::new(&world, PostRef::Builtin).unwrap());
    assert_eq!(agie::separation_gap(&world), None, "the Classic 2S post is not the post in force");
}
