//! #4500 on the shipped fixture: the replay of a pose with A and B
//! both turning shows (in `Seg::rot`) and TIMES the joint angles the
//! post's `chainAngles` solves - the same `machine::tilt_chain`
//! answer the travel check judges - not the stream letters
//! themselves. The machine file is the real `assets/machines/
//! tilthead.mch` head (A carries B), through the same mirror
//! `sim_script` feeds `Traverse::from_machine`.
//!
//! Provenance: RS-274 modal rotary words; the joint law is
//! `cl::tilt_chain`'s, the post's own rule.

use camcraft_app::cl::{Move, MoveKind, Toolpath, angles_to_axis};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::parse_mch;
use camcraft_app::posting;
use camcraft_app::sim::{self, Traverse};

#[test]
fn the_tilthead_replay_turns_the_joint_angles_the_post_judges() {
    let head = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch"),
    )
    .expect("read tilthead");
    let m = parse_mch(&head).expect("the tilthead parses");
    let tr = Traverse::from_machine(&posting::machine_value_for(&("tilthead.mch".into(), Some(m.clone()))));
    assert!(tr.chain.has_pair(), "the tilthead states the A/B pair");
    // The pose letters [10, 20]: the joint angles the check judges for
    // the same pose on this machine - not the letters.
    let judged = camcraft_app::machine::tilt_chain::joint_angles(&m, [10.0, 20.0, 0.0])
        .expect("the pose solves");
    assert!(
        (judged[0] - 10.0).abs() > 0.1 && (judged[1] - 20.0).abs() > 0.1,
        "on this head chain the joints differ from the letters: {judged:?}"
    );
    // A feed at that pose: linear 10 mm at 6000 (0.1 s), the rotary
    // leg paces the block on the joint change.
    let feed = Move::new(
        MoveKind::Feed,
        Point3 { x: 0.0, y: 0.0, z: 0.0 },
        Point3 { x: 10.0, y: 0.0, z: 0.0 },
        Some(6000.0),
    )
    .with_axis(angles_to_axis([10.0, 20.0, 0.0]).expect("a direction"));
    let tp = Toolpath::new(vec![feed]);
    let sc = sim::script([("F1", &tp)], &tr);
    let seg = &sc.segs[0];
    assert_eq!(seg.abc.1, [10.0, 20.0, 0.0], "the seg keeps the pose letters for the axis law");
    assert_eq!(seg.rot, Some(([0.0; 3], judged)), "the band shows the joint words: {:?}", seg.rot);
    // The leg time divides the JOINT change at the cut rate 2000
    // deg/min - never the letters' 20 deg = 0.6 s.
    let want = 60.0 * judged[0].abs().max(judged[1].abs()) / 2000.0;
    assert!(
        (seg.rl - want).abs() < 1e-9 && (seg.secs - want).abs() < 1e-9,
        "the leg divides the joint change: rl {} secs {} want {want}",
        seg.rl,
        seg.secs
    );
    assert!(
        (seg.rl - 0.6).abs() > 1e-3,
        "the letter law would have said 0.6 s: {}",
        seg.rl
    );
    // The frame at the block's end carries the joint words the
    // transport readout shows.
    assert_eq!(sc.at(sc.total).rot, Some(judged));
}
