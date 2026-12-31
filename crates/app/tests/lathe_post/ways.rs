//! #8351: the lathe post's #159 verdict with an insert that cuts away from
//! the chuck (orientation 1). The default insert's twin is the parent's
//! own test; there the refusal is the walk away from the chuck's, kept
//! for the ride toward it.
//!
//! Gate map (M4.4): covers app::operation (generate's shadow of a turned
//! op) and app::posting (the gate on cached warnings).
//! Lane shape: seconds.

use super::{create, flanged_world, posting, rough_finish};

#[test]
fn a_finish_posted_ahead_of_its_rough_is_convicted_with_orientation_1() {
    // #159: P1 ahead of R1 rides the raw Ø12 bar; its radial retract at Z 16 (r 4.3 -> 6.85) drives the
    // nose through the neck's uncut r 5.1..6 band. Orientation 1 makes that retract itself.
    let (world, mut history) = flanged_world();
    super::common::bore::set_orientation(&world, &mut history, "TN-1600-0R8", 1);
    let (rough, finish) = rough_finish(-16.0);
    create(&world, &mut history, "P1", "TN-1600-0R8", finish);
    create(&world, &mut history, "R1", "TN-1600-0R8", rough);
    let e = camcraft_app::model::find_by_name(&world, "P1").expect("op");
    let warns = camcraft_app::model::toolpath_of(&world, &e).expect("cache").warnings;
    assert!(
        warns.iter().any(|w| matches!(w, camcraft_app::verify::Warning::RapidInStock { .. })),
        "the finish ahead of its rough went unnamed: {warns:?}"
    );
    let out = std::env::temp_dir().join(format!("camcraft-finish-first-q1-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    match posting::post_setup(&world, &out) {
        Ok(_) => panic!("a finish ahead of its rough posted"),
        Err(e) => assert!(e.contains("post blocked") && e.contains("P1: rapid move"), "refused, but not by the rapid law on P1: {e}"),
    }
    assert!(!out.exists(), "a refused post writes nothing");
}
