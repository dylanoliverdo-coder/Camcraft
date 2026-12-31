//! The steel that rides the part, on a machine whose record leaves open which rotary of its A/B pair turns
//! the part (#10211).
//! Provenance: the rows and the numbers of the issue; the machines of the parent module.

use super::posted::said;
use super::*;
use crate::cl::{axis_to_angles, tilt_chain::chain_axis};

#[path = "fixture_open_record_random_tests.rs"]
mod random;

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const RIDES: bool = false;
const STANDS: bool = true;

/// A pair about X and Y with no limit of travel. `turns` says for A and B if it turns the part, and
/// `rollover` holds for the two. A `turns` of true and false is the A table under a B head of the issue.
fn pair(turns: [Option<bool>; 2], rollover: Option<bool>) -> Machine {
    let mut m = a_table_b_head(None);
    for r in m.axes.iter_mut().filter(|r| r.rotary) {
        let k = usize::from(r.name == "B");
        (r.turns_part, r.axis, r.rollover, r.travel, r.parent) = (turns[k], Some([X, Y][k]), rollover, None, None);
    }
    m
}

/// `m` with no axis for its rotary `name`.
fn no_line(mut m: Machine, name: &str) -> Machine {
    m.axes.iter_mut().filter(|r| r.rotary && r.name == name).for_each(|r| r.axis = None);
    m
}

/// One turn on the spot between two tool axes.
fn turn(kind: MoveKind, from: [f64; 3], to: [f64; 3]) -> Toolpath {
    let mut path = swing(kind, &[[0.0, 0.0], [0.0, 0.0]]);
    (path.moves[0].axis, path.moves[1].axis) = (Some(from), Some(to));
    path
}

/// The jaw on the tool at the joints A and B of a chain with A outside.
fn at_joints(up: f64, joints: [f64; 2]) -> FixtureBox {
    let [a, b, _] = axis_to_angles(chain_axis(joints));
    on_the_tool(up, a, b)
}

fn refused(said: Result<Vec<usize>, String>, says: &str) {
    let why = said.expect_err("not judged");
    assert!(why.starts_with("a fixture that rides the part is not judged") && why.contains(says), "{says}: {why}");
}

/// The two paths of the issue, each with its jaw.
fn of_the_issue(kind: MoveKind) -> [(Toolpath, FixtureBox); 2] {
    [
        (turn(kind, chain_axis([0.0, 0.0]), chain_axis([60.0, 60.0])), at_joints(28.0, [30.0, 30.0])),
        (swing(kind, &[[120.0, 0.0], [-120.0, 0.0]]), on_the_tool(15.0, 30.0, 0.0)),
    ]
}

/// The table of the issue: the control row finds the jaw, and each of the six rows is refused by the name of
/// the rotary, as the same box is when it stands still. A record that says nothing for the two is refused too.
#[test]
fn a_jaw_on_a_turn_of_an_open_record_is_refused_by_name() {
    for (path, jaw) in KINDS.into_iter().flat_map(of_the_issue) {
        let stated = pair([Some(true), Some(false)], Some(false));
        assert_eq!(said(&stated, &path, jaw, RIDES, true), Ok(vec![1]), "the control row");
        for (turns, open) in [([None, Some(false)], "A"), ([Some(true), None], "B")] {
            let m = pair(turns, Some(false));
            for m in [m.clone(), no_line(m.clone(), "A"), no_line(m, "B")] {
                refused(said(&m, &path, jaw, RIDES, true), &format!("and not for {open} - load the machine again"));
                let why = said(&m, &path, jaw, STANDS, true).expect_err("it stands still");
                assert!(why.contains(&format!("and not for {open} - load the machine again")), "{why}");
            }
        }
        for m in [pair([None, None], Some(false)), no_line(pair([None, None], Some(false)), "A")] {
            refused(said(&m, &path, jaw, RIDES, true), "whether its rotaries A and B turn the part - load the machine again");
        }
    }
}

/// From a tilt of the table alone to a tilt of the head alone. Each pose is right on each chain, so the
/// machine check has no problem, and the way between them is not known.
#[test]
fn a_turn_from_one_rotary_to_the_other_is_refused_too() {
    let jaw = at_joints(28.0, [30.0, 30.0]);
    for kind in KINDS {
        let path = turn(kind, chain_axis([60.0, 0.0]), chain_axis([0.0, 60.0]));
        let hits = said(&pair([Some(true), Some(false)], Some(false)), &path, jaw, RIDES, true).expect("judged");
        assert!(hits.contains(&1), "{kind:?}: {hits:?}");
        for (turns, open) in [([None, Some(false)], "for A"), ([Some(true), None], "for B"), ([None, None], "A and B")] {
            let m = pair(turns, Some(false));
            let mut check = machine::MachineCheck::default();
            check.check_path(&m, None, &path, [0.0; 3], [false; 3], false);
            assert_eq!(check.problems.iter().filter(|p| p.contains("tilted move")).count(), 0, "{:?}", check.problems);
            refused(said(&m, &path, jaw, RIDES, true), open);
        }
    }
}

/// The verdict for the second test of the issue: the turn of one rotary alone is the same on each chain that
/// the record can be, so it is judged as before. A jaw on the way is found, and a job with a jaw beside it posts.
#[test]
fn a_turn_of_one_rotary_alone_is_judged_on_an_open_record() {
    let far = on_the_tool(400.0, 0.0, 90.0);
    for (kind, rollover) in KINDS.into_iter().flat_map(|k| [Some(false), Some(true), None].map(|r| (k, r))) {
        for turns in [[None, Some(false)], [None, Some(true)], [Some(true), None], [Some(false), None], [None, None]] {
            let m = pair(turns, rollover);
            for m in [m.clone(), no_line(m.clone(), "A"), no_line(m, "B")] {
                for poses in [[[0.0, 0.0], [60.0, 0.0]], [[0.0, 0.0], [0.0, 60.0]], [[60.0, 0.0], [60.0, 0.0]]] {
                    let path = swing(kind, &poses);
                    let [a, b] = [0, 1].map(|k| 0.5 * (poses[0][k] + poses[1][k]));
                    assert_eq!(said(&m, &path, far, RIDES, true), Ok(vec![]), "{turns:?} {rollover:?} {poses:?}");
                    let hits = said(&m, &path, on_the_tool(15.0, a, b), RIDES, true).expect("judged");
                    assert!(hits.contains(&1), "{turns:?} {rollover:?} {poses:?}: {hits:?}");
                }
                assert_eq!(said(&m, &swing(kind, &[[0.0, 0.0], [0.0, 0.0]]), far, RIDES, true), Ok(vec![]), "upright");
            }
        }
    }
}

/// B120 to B-120 goes through B0 as posted, and a control that wraps can take a table through B180 (#9929).
/// The record does not say if the B is that table. A head, or a table with `rollover: false`, has one way.
#[test]
fn the_other_way_round_of_a_table_that_is_not_stated_is_refused() {
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 120.0], [0.0, -120.0]]);
        let jaw = on_the_tool(15.0, 0.0, 180.0);
        assert_eq!(said(&pair([Some(false), Some(true)], None), &path, jaw, RIDES, true), Ok(vec![1]), "{kind:?}: stated");
        for turns in [[None, Some(true)], [Some(false), None], [Some(true), None], [None, None]] {
            refused(said(&pair(turns, None), &path, jaw, RIDES, true), "load the machine again");
            assert_eq!(said(&pair(turns, Some(false)), &path, jaw, RIDES, true), Ok(vec![]), "{kind:?} {turns:?}: one way");
        }
        assert_eq!(said(&pair([None, Some(false)], None), &path, jaw, RIDES, true), Ok(vec![]), "{kind:?}: the B is a head");
    }
}

/// A post that writes A alone, over the pole from A70 to A110. The way is about X on each chain. With the two
/// lines stated it is read, and with one line missing it is refused.
#[test]
fn a_post_that_writes_a_alone_is_read_or_refused_on_an_open_record() {
    let jaw = on_the_tool(15.0, 90.0, 0.0);
    for kind in KINDS {
        let over = swing(kind, &[[70.0, 0.0], [110.0, 0.0]]);
        let past = swing(kind, &[[100.0, 0.0], [110.0, 0.0]]);
        for (turns, open) in [([None, Some(false)], "for A"), ([Some(true), None], "for B")] {
            let m = pair(turns, Some(false));
            let hits = said(&m, &over, jaw, RIDES, false).expect("judged");
            assert!(hits.contains(&1), "{kind:?} {turns:?}: {hits:?}");
            refused(said(&no_line(m.clone(), "B"), &over, jaw, RIDES, false), open);
            assert_eq!(said(&no_line(m, "B"), &past, on_the_tool(400.0, 0.0, 90.0), RIDES, false), Ok(vec![]), "{kind:?}");
        }
    }
}

/// Two tables, or two heads, and a rotary with no line: the record says what each one turns, and the solver
/// has no pair. The letters are right where B is outside. Where A is outside, or the record does not say it,
/// the turn of the two is refused.
#[test]
fn two_tables_or_two_heads_with_no_line_are_read_by_their_order() {
    let jaw = at_joints(28.0, [30.0, 30.0]);
    let path = turn(MoveKind::Rapid, chain_axis([0.0, 0.0]), chain_axis([60.0, 60.0]));
    let chain = |table: bool, carried: Option<(&str, &str)>| {
        let mut m = pair([Some(table); 2], Some(false));
        if let Some((on, under)) = carried {
            m.axes.iter_mut().filter(|r| r.name == on).for_each(|r| r.parent = Some(under.to_owned()));
        }
        m
    };
    // The outer rotary of a table chain is the one next to the part, and of a head chain the one that carries.
    let rows = [(true, Some(("A", "B")), true), (true, Some(("B", "A")), false), (false, Some(("B", "A")), true), (false, Some(("A", "B")), false), (true, None, true), (false, None, true)];
    for (table, carried, held) in rows {
        for name in ["A", "B"] {
            let said = said(&no_line(chain(table, carried), name), &path, jaw, RIDES, true);
            if held { refused(said, &format!("its {name} rotary states no axis")) } else { assert_eq!(said, Ok(vec![]), "{table} {carried:?}: B is outside, and the jaw is not on its way") }
        }
    }
    // B outside, and a post that writes A alone: A goes over the pole, and the letters do not.
    let b_table = no_line(pair([Some(false), Some(true)], Some(false)), "B");
    let over = swing(MoveKind::Rapid, &[[70.0, 0.0], [110.0, 0.0]]);
    refused(said(&b_table, &over, on_the_tool(15.0, 90.0, 0.0), RIDES, false), "its B rotary states no axis");
}

/// The clearance report measures along the letters. Where the post gate does not judge the jaw, the report says
/// so and does not pass.
#[test]
fn the_clearance_report_does_not_pass_a_jaw_that_is_not_judged() {
    use crate::commands::{GenerateOperation, ImportModel, TagFixture};
    let (world, mut h, _) = seam_world();
    let far = on_the_tool(400.0, 90.0, 0.0);
    h.execute(&world, ImportModel::from_mesh("jaw", crate::geometry::cube(far.min, far.max)));
    h.execute(&world, TagFixture::new(&world, "jaw", None).expect("a fixture"));
    let mut m = no_line(pair([Some(true), None], Some(false)), "B");
    // With no travel of Z the machine states no table. A table stands still, and has its own refusal.
    m.axes.iter_mut().filter(|r| r.name == "Z").for_each(|r| r.travel = None);
    machine::set(&world, "m.mch", Some(&m));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let why = |to: [f64; 2]| {
        e.entity_view(&world).set(crate::schema::Toolpath::new(turn(MoveKind::Feed, chain_axis([0.0, 0.0]), chain_axis(to)), Vec::new()));
        let report = crate::fixture_clearance::for_setup(&world, None);
        let op = report.operations.iter().find(|o| o.key == "OP").expect("the row of the operation");
        (op.not_checked_reason.clone().unwrap_or_default(), report.status)
    };
    let (said, status) = why([60.0, 60.0]);
    assert!(said.starts_with("OP: a fixture that rides the part is not judged") && said.contains("not for B"), "{said}");
    assert_ne!(status, crate::fixture_clearance::ClearanceStatus::Pass);
    assert!(!why([60.0, 0.0]).0.contains("not judged"), "one rotary alone");
}
