//! #1984: what the Haas post refuses by name on the 4th axis - a tilt the
//! A axis cannot reach, an A past travel, a move with no A inside an
//! indexed operation (#2473), an arc on an indexed A, a tilt on a machine
//! with no A about X, and an index on a machine that states no safe Z.
//! Provenance: our own tests over our own machine file and post (the
//! sources are named in `haas_fourth_axis.rs`).
//!
//! Gate map (M4.4): covers post::post (haas.cps), post::machine (rotary
//! mirror), app::posting (MACHINES registry).

use super::haas_fourth_axis_support::*;
use camcraft_app::cl::MoveKind;
use camcraft_app::machine::parse_mch;
use camcraft_app::post::{cnc, machine};
use serde_json::{Value, json};

#[test]
fn a_tilt_the_a_axis_cannot_reach_is_refused() {
    refused(&mirrored(HRT), &tilted_stream([30.0, 15.0, 0.0]), "the A axis about X cannot reach it");
    refused(&mirrored(HRT), &tilted_stream([0.0, 0.0, 45.0]), "the A axis about X cannot reach it");
}

#[test]
fn an_a_past_travel_is_refused() {
    let mut m = mirrored(HRT);
    m["kinematics"]["static"]["rotaries"][0]["travel"] = json!([-100.0, 100.0]);
    refused(&m, &tilted_stream([180.0, 0.0, 0.0]), "A-180. in operation TILTED is beyond the A axis travel -100 to 100 degrees");
    let ok = run(&m, &tilted_stream([90.0, 0.0, 0.0]));
    assert!(ok.warnings.is_empty(), "A-90 is inside: {:?}", ok.warnings);
}

/// #2473: a move with no A word inside an operation indexed away from A0
/// states no turn; it is refused, never posted as A0 under the part.
#[test]
fn a_move_with_no_a_inside_an_indexed_operation_is_refused() {
    let mut recs = head();
    open_section(&mut recs, "MIXED");
    recs.push(mv(MoveKind::Rapid, world(90.0, [0.0, 0.0, 40.0]), None, Some([90.0, 0.0, 0.0])));
    recs.push(mv(MoveKind::Feed, [10.0, 0.0, 22.0], Some(500.0), None));
    recs.push(cnc::Record::Section { begin: false });
    refused(&mirrored(HRT), &cnc::serialize(&recs), "states no A angle while the operation holds A-90.");
}

#[test]
fn an_arc_on_an_indexed_a_is_refused() {
    let mut recs = head();
    open_section(&mut recs, "ARC");
    // A true half circle: R5 about (10, -40), both ends on it.
    recs.push(mv(MoveKind::Rapid, [5.0, -40.0, 0.0], None, Some([90.0, 0.0, 0.0])));
    recs.push(cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 15.0,
        y: -40.0,
        z: 0.0,
        feed: Some(500.0),
        center: Some((10.0, -40.0)),
        ccw: true,
        plane: Default::default(),
        abc: Some([90.0, 0.0, 0.0]),
    }));
    recs.push(cnc::Record::Section { begin: false });
    refused(&mirrored(HRT), &cnc::serialize(&recs), "arc move on an indexed A in operation ARC");
}

#[test]
fn a_tilt_on_a_machine_with_no_a_about_x_is_refused() {
    refused(&mirrored("Haas VF-2"), &tilted_stream([90.0, 0.0, 0.0]), "states no A rotary about X");
    let mut m = mirrored(HRT);
    m["kinematics"]["static"]["rotaries"][0]["direction"] = json!([0.0, 1.0, 0.0]);
    refused(&m, &tilted_stream([90.0, 0.0, 0.0]), "states no A rotary about X");
}

/// The lift is G53 to the machine's stated safe Z; a machine that states
/// none is refused by name, never guessed at Z0.
#[test]
fn an_index_on_a_machine_with_no_safe_z_is_refused() {
    let mut v: Value = serde_json::from_str(shipped_text(HRT)).expect("the HRT210 file is JSON");
    // #4124: the table slides come first under the base, then Z with the head.
    let z = v.pointer_mut("/kinematics/default/parts/0/parts/1").and_then(Value::as_object_mut).expect("the Z part");
    assert_eq!(z.get("name"), Some(&json!("Z")));
    assert_eq!(z.remove("safe_retract"), Some(json!(0.0)));
    let m = machine::mirror(&parse_mch(&v.to_string()).expect("reads without a safe Z"));
    refused(&m, &tilted_stream([90.0, 0.0, 0.0]), "states no safe Z retract");
}
