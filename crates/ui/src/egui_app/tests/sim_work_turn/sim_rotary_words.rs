//! #4500: on a tilt-chain timeline the playback card states the
//! machine's JOINT words the seg's chain solve commands
//! (`Frame::rot`), never a letter reading - and on a seg that carries
//! none (a machine without the chain) it keeps the stage-G letter
//! reading, the exact string `sim_place_names_the_op_and_the_verb`
//! pins.
//! Provenance: our own tests over our own playback card.

use camcraft_app::geometry::Point3;
use camcraft_app::sim;
use camcraft_app::units::Unit;

use crate::egui_app::shell::sim_place;

/// A 2 s seg at the pose letters [10, 20, 0], whose rotary leg runs the
/// whole block: the place line reads the frame at `t` of it.
fn seg(rot: Option<([f64; 3], [f64; 3])>) -> sim::Script {
    let mut sc = sim::Script { ops: vec!["H".into()], ..Default::default() };
    sc.segs.push(sim::Seg {
        from: Point3::new(0.0, 0.0, 0.0),
        to: Point3::new(10.0, 0.0, 0.0),
        arc: None,
        secs: 2.0,
        dwell: 0.0,
        feed: Some(600.0),
        op: 0,
        abc: ([0.0; 3], [10.0, 20.0, 0.0]),
        pl: 1.0,
        rl: 2.0,
        rot,
        work: None,
    });
    sc.cum.push(2.0);
    sc.total = 2.0;
    sc
}

#[test]
fn sim_place_states_the_joint_words_the_chain_turns() {
    let solved = Some(([0.0; 3], [10.628, 19.683, 0.0]));
    // The solved seg: the machine's joint words at the word's 0.001
    // deg - the numbers the post wrote, not the letters' 10 and 20.
    let s = sim_place(&seg(solved), 2.0, Unit::Millimeters);
    assert!(s.contains("· A11 B20 C0"), "the joint words: {s}");
    // Mid-turn, the words ride the rotary clock.
    let m = sim_place(&seg(solved), 1.0, Unit::Millimeters);
    assert!(m.contains("· A5 B10 C0"), "mid-turn: {m}");
    // The no-chain seg: the stage-G letter reading, unchanged.
    let n = sim_place(&seg(None), 2.0, Unit::Millimeters);
    assert!(n.contains("· A10 B20 C0"), "the letter reading: {n}");
}
