//! #8647 pins, continued from `contour_zig_traverse_carried` (its height
//! grid and cases): the lifted zig-zag on a slot crosses at the carried
//! top plus the plunge height, and the traverse to a straight chord on an
//! island bore rises straight up and crosses over the core.
//!
//! Gate map (#8647): covers camcraft_motion::machining2d
//! (contour_step, start_plane, contour_params, contour_bore).
//! Provenance: our own height-grid reading of the path; the inputs are
//! cases of a seeded probe of the issue's class; no vendor material.

use camcraft_motion::cl::MoveKind;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Point2;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{Lead, contour};

use super::contour_zig_traverse_carried::{Case, RAPID_SLACK, island, per_move, read, slot, traverses_to};

/// A slot, D8, transition 45 deg, at a plunge height `ph` and a retract
/// plane `retract` under the carried top: the lifted zig-zag on the lead-in
/// takes each lower level (no stand-in). Returns the Z of each traverse
/// that ends on the lead-in's start of a lower level, the deepest carried
/// stock that a rapid meets with that rapid's index, and the carried top.
fn lifted_slot(ph: f64, retract: f64) -> (Vec<(usize, f64)>, f64, usize, f64) {
    let c = Case {
        tool: 8.0,
        top: 15.431968187008525,
        step: 3.033415236614232,
        depth: 12.455542906890441,
        material: 22.11605856427569,
        retract,
        clearance: 27.460274853749482,
        entry: Entry3D::Ramp,
        ramp_angle: 45.0,
        ramp_max_len: 0.0,
        plunge_height: ph,
        overlap: 3.0,
        lead: Lead::Perpendicular { length: 2.68766667568668 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 0.9715707285781029,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&slot(8.206277993057833, 9.221530946088599), &p).expect("the contour posts");
    assert!(!tp.notes.iter().any(|n| n.contains("fed straight down to the level above")), "no stand-in: {:?}", tp.notes);
    // The lead-in's start: where the first descent comes down.
    let first = tp.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a cut");
    let start = Point2::new(first.from.x, first.from.y);
    let (_, rapid, at) = read(&tp, c.tool / 2.0, 35.0, c.material);
    (traverses_to(&tp, start, c.clearance), rapid, at, c.material)
}

/// The retract plane is 5.72 mm under the carried top. The lifted zig-zag
/// crosses at the carried top plus the plunge height, exactly: not at the
/// bare top (which a rapid only grazes).
#[test]
fn the_lifted_zig_zag_crosses_at_the_top_plus_the_plunge_height() {
    let (crossings, rapid, at, material) = lifted_slot(3.0, 16.395771302897447);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 3.0)).abs() < 1e-9, "move {i} crosses at Z {z:.4}, not the carried top plus the plunge height");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The same slot with the retract plane 0.3 mm under the carried top and
/// a 0.5 mm plunge height: the crossing plane stands only 0.8 mm over the
/// retract plane, and the zig-zag still rises to it.
#[test]
fn the_lifted_zig_zag_rises_even_just_under_the_plane() {
    let (crossings, rapid, at, material) = lifted_slot(0.5, 22.11605856427569 - 0.3);
    assert!(!crossings.is_empty(), "lower levels cross to the lead-in");
    for (i, z) in crossings {
        assert!((z - (material + 0.5)).abs() < 1e-9, "move {i} crosses at Z {z:.4}");
    }
    assert!(rapid <= RAPID_SLACK, "a rapid meets {rapid:.3} mm at move {at}");
}

/// The probe's focused case 2600: an island bore, D2, Helix entry, Ramp
/// transition at 60 deg, the retract plane 1.96 mm under the carried top.
/// Its lower levels keep the straight chord. The tool rises straight up to
/// the crossing plane and crosses to the chord's start on it: no rapid
/// climbs across, and none meets the carried stock (1.96 mm before #8840).
#[test]
fn the_traverse_to_a_chord_rises_straight_up_over_the_core() {
    let c = Case {
        tool: 2.0,
        top: 24.83369828595958,
        step: 2.5910585155805257,
        depth: 24.83369828595958 - 16.380461012289167,
        material: 27.206499464961723,
        retract: 25.24720186755024,
        clearance: 34.41724295164276,
        entry: Entry3D::Helix,
        ramp_angle: 60.0,
        ramp_max_len: 4.292735769416009,
        plunge_height: 1.0,
        overlap: 0.5,
        lead: Lead::Perpendicular { length: 5.540820892461766 },
        tabs: false,
        stock_to_leave: 0.0,
        helix_radius: 2.2165491427994564,
        pass: Link::Retract,
    };
    let p = c.params();
    let tp = contour(&island(13.189507073504902, 3.88413896854345, -0.3340805457991687, 0.6698973548083504), &p).expect("the contour posts");
    let chords = tp
        .moves
        .windows(2)
        .skip(2)
        .filter(|w| {
            w[0].kind == MoveKind::Rapid
                && w[1].kind == MoveKind::Feed
                && w[1].arc.is_none()
                && w[1].from.z > w[1].to.z + 0.05
                && (w[1].to.x - w[1].from.x).hypot(w[1].to.y - w[1].from.y) > 1.0
        })
        .count();
    assert!(chords >= 1, "a lower level keeps its straight chord");
    // Every traverse is level or straight up and down, never a climb across.
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        let across = (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
        assert!(!across || (m.to.z - m.from.z).abs() < 1e-9, "move {i} climbs across: {m:?}");
    }
    let deep = per_move(&tp, c.tool / 2.0, 30.0, c.material);
    for (i, m) in tp.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid) {
        assert!(deep[i] <= RAPID_SLACK, "move {i} meets {:.3} mm of carried stock: {m:?}", deep[i]);
    }
}
