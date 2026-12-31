//! Steel that stands still beside a table that turns in one move of the operation and stands in another
//! one (review 8210100917 of #9880).
//! Provenance: the job of that review; the machines of the parent module.

use super::*;

/// Steel on the shank half way to the pole, at the B 0 that the table holds.
fn on_the_way() -> FixtureBox {
    on_the_tool(15.0, 45.0, 0.0)
}

/// The table stands still while the head goes to A 90, and turns in a different move: later, before, or not at
/// all. The strike on the way to the pole is the same one. A box at the stated B is not on the way.
#[test]
fn a_turn_of_the_table_in_another_move_does_not_hide_a_clamp() {
    let m = endless_b_table();
    type Row<'a> = (&'a str, &'a [[f64; 2]], &'a [usize]);
    let rows: [Row; 3] = [
        ("no turn", &[[0.0, 0.0], [90.0, 90.0]], &[1]),
        ("a later turn", &[[0.0, 0.0], [90.0, 90.0], [0.0, 0.0], [0.0, 0.0], [30.0, 40.0]], &[1, 2]),
        ("a turn before", &[[30.0, 40.0], [0.0, 0.0], [90.0, 90.0]], &[2]),
    ];
    for (kind, (name, poses, want)) in KINDS.into_iter().flat_map(|k| rows.map(|r| (k, r))) {
        for joints in [true, false] {
            assert_eq!(struck_as(&m, &swing(kind, poses), on_the_way(), (true, 3.0), joints), want, "{kind:?}, {name}, joints: {joints}");
        }
    }
    for kind in KINDS {
        let path = swing(kind, rows[1].1);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 45.0, 90.0), true, 3.0), Vec::<usize>::new(), "{kind:?}: the stated B");
    }
}

/// The same on a table A under a head B: at B 90 the table keeps its A, and the head alone goes there.
#[test]
fn a_head_b_swings_past_a_clamp_with_the_table_at_zero() {
    let m = a_table_b_head(Some(false));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [0.0, 90.0], [0.0, 0.0], [40.0, 0.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 0.0, 45.0), true, 3.0), vec![1, 2], "{kind:?}");
    }
}

/// Haas and Tormach write A alone, so a B table under an A head never turns: from the upright to A 120 the tool
/// goes over A 90. The letters say A 60 B 180, and the joints of the solver turn the table.
#[test]
fn a_post_that_writes_a_alone_leaves_the_b_table_at_zero() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [60.0, 180.0]]);
        let steel = on_the_tool(15.0, 90.0, 0.0);
        assert_eq!(struck_as(&m, &path, steel, (true, 3.0), false), vec![1], "{kind:?}: A goes over 90");
    }
    // The law of a feed puts an upright column round a leaning holder, so the control is a rapid.
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [60.0, 180.0]]);
    assert_eq!(struck_as(&m, &path, on_the_tool(15.0, 90.0, 0.0), (true, 3.0), true), Vec::<usize>::new(), "the joints stop at A 60");
}

/// Stacked rotaries have a track with the joints of each move. Its steel is read there, and not again on the
/// pieces of a turn, whose numbers are not those of the moves.
#[test]
fn a_stacked_chain_is_read_on_its_track_and_not_on_the_pieces() {
    use crate::verify::{ChainLink, ChainSpan, RotaryAxis, TurningChain};
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 3.0, holder_len: 20.0 };
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [90.0, 90.0]]);
    let tip = path.moves[0].to;
    let link = |name: &str, dir| ChainLink { name: name.into(), line: RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir } };
    // The track of move 1 holds the tool upright at the tip.
    let span = |at| ChainSpan { at, tip: [tip; 2], axis: [[0.0, 0.0, 1.0]; 2], joints: [vec![0.0; 2], vec![0.0; 2]] };
    let chain = TurningChain { links: vec![link("A", [1.0, 0.0, 0.0]), link("C", [0.0, 0.0, 1.0])], track: vec![span(0), span(1)] };
    let struck = |steel: FixtureBox| {
        let steel = [steel];
        let wh = Workholding { a_turn_short: false, turning: &[], fixed: &steel, axis: None, chain: Some(&chain) };
        let (hits, _) = swept_hits(&world, &op, &path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), true).expect("judged");
        crate::fixture_struck::warned_moves(&hits)
    };
    assert!(struck(on_the_tool(15.0, 0.0, 0.0)).contains(&1), "on the track");
    assert_eq!(struck(on_the_way()), Vec::<usize>::new(), "on the pieces only");
}
