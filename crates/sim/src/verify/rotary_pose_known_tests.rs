//! More pins of the posted words (#7667): which moves leave them known, and
//! what the flute pass leaves to the field law. Our own fixtures.

use super::*;

/// The flute pass alone beside the flange, 0.1 mm short of its wall.
fn flute_beside(turns: &RotaryTurns, p: &Toolpath) -> Vec<Warning> {
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    rotary_flute_hits(turns, p, &x_axis, (None, &flanged()), &tool(10.0), &FluteLaw { cell: 0.25, step: 0.25, allow: 0.01 })
}

#[test]
fn a_rapid_is_not_the_flute_passes_to_judge() {
    // The half turn whose posted way goes through the block, as a rapid:
    // a rapid is the field law's, with the whole tool.
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let axes = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    let read = |p: &Toolpath| rotary_flute_hits(&RotaryTurns::LoneA, p, &x_axis, (None, &block(1.0)), &tool(30.0), &FluteLaw { cell: 0.25, step: 0.25, allow: 0.01 });
    let mut p = turn_beside(1.0, &axes);
    assert_eq!(read(&p), vec![Warning::Gouge { at: 1 }]);
    p.moves[1].kind = MoveKind::Rapid;
    assert_eq!(read(&p), vec![]);
}

#[test]
fn float_dust_in_a_pose_leaves_its_words_known() {
    // 1e-7 along X is under the 0.001 degree of the stream: the post turns
    // A alone, and so does the read of the step onto Y after it.
    let [a, b] = onto_y();
    let dust = [1e-7, a[1], a[2]];
    assert!(axis_to_angles(dust)[1] != 0.0, "the letter B holds the dust");
    let p = path_of(2.9, &[dust, b]);
    assert_eq!(flute_beside(&RotaryTurns::LoneA, &p), vec![]);
    assert_eq!(flute_beside(&RotaryTurns::Letters, &p), vec![Warning::Gouge { at: 1 }]);
}

#[test]
fn a_rapid_that_changes_the_branch_leaves_the_words_known() {
    // A joint A of -175 and then 78.75 has no continuous way inside 200
    // degrees of travel: a cut there is refused, a rapid is posted. The
    // cut after it steps onto Y with A alone.
    let [a, b] = onto_y();
    let mut p = path_of(2.9, &[radial(265.0), a, b]);
    p.moves[1].kind = MoveKind::Rapid;
    assert_eq!(flute_beside(&a_outer(), &p), vec![]);
    p.moves[1].kind = MoveKind::Feed;
    assert!(flute_beside(&a_outer(), &p).contains(&Warning::Gouge { at: 2 }), "a cut there leaves no known words");
}

#[test]
fn a_joint_b_that_turns_where_the_letters_do_not_matters() {
    // A runs from 0 to 200 only: A-20 is posted as A160 B180, and the
    // upright pose after it as A0 B0. The letters turn 20 degrees about X.
    let mut chain = serde_json::json!([
        { "name": "A", "direction": [1.0, 0.0, 0.0], "travel": [0.0, 200.0], "turnsPart": false },
        { "name": "B", "direction": [0.0, 1.0, 0.0], "travel": [-200.0, 200.0], "turnsPart": false, "parent": "A" },
    ]);
    let of = |c: &serde_json::Value| RotaryTurns::AOuter(Box::new(Chain::from_rotaries(c)));
    let axes = [radial(70.0), radial(90.0)];
    assert_eq!(words(&of(&chain), &axes), [Some([160.0, 180.0]), Some([0.0, 0.0])]);
    let p = path_of(0.0, &axes);
    assert!(rotary_turns_matter(&of(&chain), &p));
    chain[0]["travel"] = serde_json::json!([-200.0, 200.0]);
    for turns in [of(&chain), RotaryTurns::LoneA, RotaryTurns::Letters] {
        assert!(!rotary_turns_matter(&turns, &p), "{turns:?}");
    }
}
