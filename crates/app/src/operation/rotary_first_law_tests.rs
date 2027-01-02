//! Pins of the first turn at the post gate (#9914): the rates of the machine
//! decide the order of the axes, the advice is itself clear, and which
//! scripts write this rapid.
//! Provenance: our own fixtures, an r 6 bar along X and the built-in tilt head.

use super::*;
use crate::geometry::Triangle;
use crate::verify::{Cutter, RotaryAxis, RotaryLaw};

/// The built-in tilt head (A carries B) with an A travel of 200 degrees and
/// the rapid rates of Z and of the rotaries.
fn machine(z: Option<f64>, turn: f64) -> Machine {
    let mut m: serde_json::Value = serde_json::from_str(include_str!("../../../../assets/machines/tilthead.mch")).expect("mch");
    m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"][0]["travel"] = serde_json::json!({ "min": -200.0, "max": 200.0 });
    let rates = &mut m["controller"]["synced_configuration"]["parts"];
    for (letter, rate) in [("Z", z), ("A", Some(turn)), ("B", Some(turn))] {
        rates[letter]["max_rapid_speed"] = serde_json::json!(rate);
    }
    crate::machine::parse_mch(&m.to_string()).expect("machine")
}

fn bar(r: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let sides = (0..32).map(|j| [v(j, -16.0), v(j + 1, -16.0), v(j, 16.0), v(j + 1, 16.0)]);
    sides.flat_map(|[a, b, c, d]| [Triangle::new(a, b, d), Triangle::new(a, d, c)]).collect()
}

fn read() -> FirstTurnLaw {
    let cutter = Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 40.0, holder_radius: 10.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.5, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    FirstTurnLaw::new(&ax, (Some(&bar(7.0)), None), &bar(6.0), &cutter, &law).unwrap_or_else(|e| panic!("{e}"))
}

/// The turn to A `deg` with the tip at radius 12, from the clearance Z30.
fn start<'a>(read: &'a FirstTurnLaw, machine: &'a Machine, deg: f64) -> Start<'a> {
    let axis = crate::cl::tilt_chain::chain_axis([deg, 0.0]);
    let to = Point3::new(0.0, 12.0 * axis[1], 12.0 * axis[2]);
    Start { read, proof: None, steel: None, machine, turn: FirstTurn { to, from_z: 30.0, joints: [deg, 0.0], a_outer: true }, axis, clearance: 30.0, zero: 0.0 }
}

#[test]
fn z_that_arrives_first_strikes_where_the_slow_z_is_clear() {
    let read = read();
    let (fast, slow, silent) = (machine(Some(60000.0), 1000.0), machine(Some(1000.0), 60000.0), machine(None, 60000.0));
    assert!(!start(&read, &fast, 130.0).clear(&start(&read, &fast, 130.0).turn));
    assert!(start(&read, &slow, 130.0).clear(&start(&read, &slow, 130.0).turn));
    assert_eq!(ways(&silent, &start(&read, &silent, 130.0).turn).len(), 4, "a rate that is not stated reads the two ends and the places between them");
    assert!(!start(&read, &silent, 130.0).clear(&start(&read, &silent, 130.0).turn));
}

#[test]
fn a_height_that_is_named_is_clear_and_the_height_before_it_is_not() {
    // Z passes the bar while A is near 7 degrees: Z has to start higher.
    let (read, m) = (read(), machine(Some(4000.0), 1000.0));
    let s = start(&read, &m, 130.0);
    assert!(!s.clear(&s.turn));
    let z = s.clear_height().expect("a height that is clear");
    let at = |z: f64| s.clear(&FirstTurn { from_z: z, ..s.turn });
    assert!(z > 30.0 && at(z), "Z{z}");
    assert!(!at(30.0 + (z - 30.0) / 2.0) || z == 31.0, "Z{z} is the first of the search");
}

#[test]
fn no_height_is_named_past_the_travel_of_z() {
    let (read, mut m) = (read(), machine(Some(4000.0), 1000.0));
    let z = start(&read, &m, 130.0).clear_height().expect("clear with the full travel");
    for a in m.axes.iter_mut().filter(|a| a.name == "Z") {
        a.travel = Some((-500.0, z - 1.0));
    }
    assert_eq!(start(&read, &m, 130.0).clear_height(), None);
}

/// The travel is that of the program: a work zero that is 40 mm up gives
/// 40 mm more of the document, and one that is 40 mm down takes them.
#[test]
fn the_travel_of_z_is_read_from_the_work_zero() {
    let (read, mut m) = (read(), machine(Some(4000.0), 1000.0));
    let z = start(&read, &m, 130.0).clear_height().expect("clear with the full travel");
    for (top, zero, want) in [(z - 40.0, 40.0, Some(z)), (z - 41.0, 40.0, None), (z + 1.0, -40.0, None), (z + 40.0, -40.0, Some(z))] {
        for a in m.axes.iter_mut().filter(|a| a.name == "Z") {
            a.travel = Some((-500.0, top));
        }
        let got = Start { zero, ..start(&read, &m, 130.0) }.clear_height();
        assert_eq!(got, want, "travel to Z{top}, work zero at Z{zero}");
    }
}

#[test]
fn a_first_pose_that_is_named_is_clear_and_in_the_travel() {
    let (read, m) = (read(), machine(None, 60000.0));
    let s = start(&read, &m, 180.0);
    assert!(!s.clear(&s.turn) && s.clear_height().is_none());
    let [a, b] = s.clear_pose().expect("a pose that is clear");
    let named = start(&read, &m, a);
    assert!(b == 0.0 && a.abs() < 180.0 && named.clear(&named.turn), "A{a} B{b}");
    let mut short = machine(None, 60000.0);
    for r in short.axes.iter_mut().filter(|r| r.name == "A") {
        r.travel = Some((a.abs() - 180.0, 180.0));
    }
    let held = Start { machine: &short, ..start(&read, &short, 180.0) }.clear_pose();
    assert!(held.is_none_or(|[a, _]| (a.abs() - 180.0..=180.0).contains(&a)), "{held:?}");
}

/// Only Rotary Flow has settings that move its first pose. A step that the
/// kind does not have is not named.
#[test]
fn the_step_that_is_named_is_one_that_the_kind_has() {
    let (read, m) = (read(), machine(None, 60000.0));
    let words = Words { origin: [0.0; 3], sign: [1.0; 3], from: "" };
    let cure = |flow: bool| start(&read, &m, 180.0).cure(&words, flow);
    let (flow, other) = (cure(true), cure(false));
    assert!(flow.contains("change Climb or the order of the two edges") && !flow.contains("no setting"), "{flow}");
    assert!(other.contains("this operation has no setting for it: cut this side in a second setup") && !other.contains("Climb"), "{other}");
}

#[test]
fn the_scripts_that_turn_on_the_way_down() {
    let shipped = crate::posting::shipped_posts().expect("the shipped posts read");
    let ours: Vec<&str> = shipped.iter().filter(|(_, t)| turns_going_down(t)).map(|(n, _)| *n).collect();
    assert_eq!(ours, ["Fanuc", "Doosan DNM"]);
    // A user's own script that says nothing is read the strict way.
    assert!(turns_going_down("function onRapid() {}"));
    assert!(!turns_going_down("rotariesBeforeTraverse = true;"));
}

/// A lone A has no B: a pose under the part is one turn about X, to the same
/// tool axis. The letters of that pose are A and B180.
#[test]
fn a_lone_a_reads_a_pose_as_one_turn() {
    let mut m = machine(None, 60000.0);
    let pose = |m: &Machine, deg: f64| {
        let axis = crate::cl::tilt_chain::chain_axis([deg, 0.0]);
        let mv = Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, Point3::ZERO, Point3::ZERO, None) };
        joints_at(m, &mv).expect("a turn")
    };
    m.axes.retain(|a| a.name != "B");
    for deg in [-170.0, -135.0, -30.0, 30.0, 135.0, 170.0] {
        let [a, b] = pose(&m, deg);
        assert!((a - deg).abs() < 1e-9 && b == 0.0, "A{deg}: A{a} B{b}");
    }
    // Straight down, also with the last digit of Y to each side.
    for y in [0.0, -0.0, 1e-17, -1e-17] {
        let mv = Move { axis: Some([0.0, y, -1.0]), ..Move::new(MoveKind::Rapid, Point3::ZERO, Point3::ZERO, None) };
        assert_eq!(joints_at(&m, &mv), Some([180.0, 0.0]), "Y{y:e}");
    }
}

/// #10108: a start is clear also where only the proof says so. The turn is that
/// of the issue on the bar of 20 x 100 mm, with no rate stated.
#[test]
fn a_start_that_is_proven_clear_can_be_named() {
    let at = |k: usize| Point3::new(if k & 1 == 0 { -25.0 } else { 25.0 }, if k & 2 == 0 { -10.0 } else { 10.0 }, if k & 4 == 0 { -50.0 } else { 50.0 });
    let sides = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    let part: Vec<Triangle> = sides.iter().flat_map(|&[a, b, c, d]| [Triangle::new(at(a), at(b), at(c)), Triangle::new(at(a), at(c), at(d))]).collect();
    let cutter = Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 90.0, holder_radius: 31.5, holder_len: 60.0, body: None, neck: None, undercut: None, pilot: None, outline: None };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 2.0, step: 0.25, allow: 0.01, rapid_allow: 0.1 };
    let read = FirstTurnLaw::new(&ax, (None, None), &part, &cutter, &law).unwrap_or_else(|e| panic!("{e}"));
    let proof = FirstTurnProof::new(&ax, (None, None), &part, &cutter, None).expect("a proof");
    let mut m = machine(None, 1000.0);
    for a in &mut m.axes {
        a.rapid = None;
    }
    let (s, c) = 80.485f64.to_radians().sin_cos();
    let turn = FirstTurn { to: Point3::new(-28.0, -61.0 * s, -61.0 * c), from_z: 61.0, joints: [80.485, 180.0], a_outer: false };
    let bare = Start { read: &read, proof: None, steel: None, machine: &m, turn, axis: [0.0, -s, -c], clearance: 61.0, zero: 0.0 };
    assert!(!bare.clear(&turn), "too many places without the proof");
    assert!(Start { proof: Some(&proof), ..bare }.clear(&turn));
}
