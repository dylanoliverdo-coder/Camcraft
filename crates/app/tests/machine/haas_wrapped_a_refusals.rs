//! #5191: what the Haas post refuses by name when A turns inside an
//! operation - a count past the A travel, a machine that states no A feed
//! rate, an arc that turns A, and cutter compensation on a turning move.
//! Provenance: our own tests over our own machine file and post (the
//! sources are named in `haas_wrapped_a.rs`).
//!
//! Gate map (M4.4): covers post::post (haas.cps wrapped A), post::machine
//! (rotary speeds mirror), app::posting (MACHINES registry).

use super::haas_wrapped_a_support::*;
use camcraft_app::cl::{CompSide, MoveKind};
use camcraft_app::post::cnc;
use serde_json::json;

#[test]
fn a_count_past_the_travel_is_refused_by_name() {
    let mut bounded = mirrored();
    bounded["kinematics"]["static"]["rotaries"][0]["travel"] = json!([-360.0, 360.0]);
    let out = run(&bounded, &wrap_stream(361.0));
    assert!(
        out.warnings.iter().any(|w| w.contains(
            "A-361. in operation WRAP is beyond the A axis travel -360 to 360 degrees - inside an operation A counts on through 360"
        )),
        "{:?}",
        out.warnings
    );
    for (mch, deg) in [(&bounded, 300.0), (&mirrored(), 361.0)] {
        let ok = run(mch, &wrap_stream(deg));
        assert!(ok.warnings.is_empty(), "{deg}: {:?}", ok.warnings);
    }
}

#[test]
fn a_machine_with_no_a_rate_is_refused_by_name() {
    let mut m = mirrored();
    m["kinematics"]["static"]["rotaries"][0]["speeds"] = json!({});
    let out = run(&m, &wrap_stream(361.0));
    assert!(
        out.warnings.iter().any(|w| w.contains("simultaneous 4-axis motion in operation WRAP")
            && w.contains("states no A feed rate")),
        "{:?}",
        out.warnings
    );
}

#[test]
fn an_arc_that_turns_a_is_refused_by_name() {
    let mut recs = head();
    let mut w = approach();
    // A true half circle: R5 about (5, 0), both ends on it, A turning.
    w.push(cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 10.0,
        y: 0.0,
        z: 0.0,
        feed: Some(600.0),
        center: Some((5.0, 0.0)),
        ccw: true,
        plane: Default::default(),
        abc: Some([30.0, 0.0, 0.0]),
    }));
    section(&mut recs, "ARC", w);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(
        out.warnings.iter().any(|w| w.contains(
            "arc move in operation ARC turns A - the post turns A inside an operation on straight G0 / G1 moves only"
        )),
        "{:?}",
        out.warnings
    );
}

#[test]
fn cutter_compensation_on_a_move_that_turns_a_is_refused_by_name() {
    let mut recs = head();
    let mut w = approach();
    w.push(cnc::Record::Comp { side: Some(CompSide::Left), radius_mm: 3.0, wear: false });
    w.push(mv(MoveKind::Feed, 30.0, [10.0, 0.0, 0.0], Some(600.0)));
    section(&mut recs, "COMP", w);
    let out = run(&mirrored(), &cnc::serialize(&recs));
    assert!(
        out.warnings.iter().any(|w| w.contains("cutter compensation on a move that turns A in operation COMP")),
        "{:?}",
        out.warnings
    );
}
