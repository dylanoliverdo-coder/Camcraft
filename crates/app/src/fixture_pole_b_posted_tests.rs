//! The steel that rides the part on the posted turn of an A table under a B head (#9934).
//! Provenance: the numbers of the issue and of the reviews of #9964; the machines of the parent module.

use super::*;
use crate::cl::{axis_to_angles, tilt_chain::chain_axis};

/// #9934: the posted turn of an A table under a B head, from A 120 to A -120 through A 0. The letters of the
/// two ends are A 60 B 180 and A -60 B 180, and they do not go that way: they swing over +X while A is
/// positive and over -X while it is negative. That older reading still holds a jaw there, so the control
/// stands on the other side.
#[test]
fn a_jaw_on_the_posted_turn_of_an_a_table_is_found() {
    for kind in KINDS {
        let path = swing(kind, &[[120.0, 0.0], [-120.0, 0.0]]);
        for rollover in [Some(false), Some(true), None] {
            let m = a_table_b_head(rollover);
            for at in [-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0] {
                let mut jaw = on_the_tool(15.0, at, 0.0);
                assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![1], vec![]), "{kind:?} {rollover:?} at A{at}");
                if at == 0.0 {
                    continue;
                }
                let side = -10.0 * f64::signum(at);
                (jaw.min.x, jaw.max.x) = (jaw.min.x + side, jaw.max.x + side);
                assert_eq!(struck_on(&m, &path, (&[jaw], &[]), 3.0), (vec![], vec![]), "{kind:?} {rollover:?} beside A{at}");
            }
        }
        let far = on_the_tool(15.0, 180.0, 0.0);
        assert_eq!(struck_on(&a_table_b_head(Some(false)), &path, (&[far], &[]), 3.0), (vec![], vec![]), "{kind:?} at A180");
    }
}

/// #9934: at A 120 the X of the tool axis is a zero, and its sign decides if the letters say B 180 or B -180.
/// The jaw on the posted turn is found for each sign. The older reading by the letters holds a place where this
/// machine never goes, and that place moves with the sign: with equal signs it is A 180.
#[test]
fn a_jaw_on_the_posted_turn_is_found_for_each_sign_of_a_zero() {
    let m = a_table_b_head(Some(false));
    let jaw_at = |a: f64, dx: f64| {
        let mut jaw = on_the_tool(15.0, a, 0.0);
        (jaw.min.x, jaw.max.x) = (jaw.min.x + dx, jaw.max.x + dx);
        jaw
    };
    for (kind, from, to) in KINDS.into_iter().flat_map(|k| [(0.0, -0.0), (-0.0, 0.0), (0.0, 0.0), (-0.0, -0.0)].map(|(f, t)| (k, f, t))) {
        let mut path = swing(kind, &[[120.0, 0.0], [-120.0, 0.0]]);
        for (mv, x) in path.moves.iter_mut().zip([from, to]) {
            mv.axis.as_mut().expect("stated")[0] = x;
        }
        let held = |jaw: FixtureBox| struck_on(&m, &path, (&[jaw], &[]), 3.0).0 == vec![1];
        for at in [-60.0, 30.0, 90.0] {
            assert!(held(jaw_at(at, 0.0)), "{kind:?} {from:?} {to:?} at A{at}");
        }
        let same = f64::is_sign_positive(from) == f64::is_sign_positive(to);
        let plus = !same && f64::is_sign_positive(from);
        let old = [jaw_at(180.0, 0.0), jaw_at(30.0, 10.0), jaw_at(30.0, -10.0)].map(held);
        assert_eq!(old, [same, plus, !same && !plus], "{kind:?} {from:?} {to:?}: the letters");
    }
}

/// #9934: the table and the head turn together, from the upright to A 60 B 60. Halfway the tool is at A 30 B 30
/// of the joints, and the letters are on another way there. A pair whose lines do not permit that reading is
/// refused by name, with one way round too, and so is a held tilt of the two where the solver has no pair. A
/// turn of the table alone, one of the head alone and a held tilt of one need no such reading, and the job
/// posts as before.
#[test]
fn a_turn_of_an_a_table_and_its_head_is_read_by_the_joints_or_refused() {
    let axis = |a: f64, b: f64| {
        let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
        [sb, -sa * cb, ca * cb]
    };
    let turn = |from: [f64; 2], to: [f64; 2]| {
        let mut path = swing(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 0.0]]);
        (path.moves[0].axis, path.moves[1].axis) = (Some(axis(from[0], from[1])), Some(axis(to[0], to[1])));
        path
    };
    let both = turn([0.0, 0.0], [60.0, 60.0]);
    let [a, b, _] = axis_to_angles(axis(30.0, 30.0));
    let jaw = on_the_tool(28.0, a, b);
    assert_eq!(struck_on(&a_table_b_head(Some(false)), &both, (&[jaw], &[]), 3.0), (vec![1], vec![]));

    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let no_pair = "do not turn about X and Y";
    for (name, line, says) in [
        ("A", Some([0.9992, 0.04, 0.0]), "table rotary is not along"),
        ("B", Some([0.04, 0.9992, 0.0]), "head rotary is not along"),
        ("A", Some([h, h, 0.0]), no_pair),
        ("B", Some([0.0, h, h]), no_pair),
        ("A", None, "its A rotary states no axis"),
        ("B", None, "its B rotary states no axis"),
    ] {
        let mut m = a_table_b_head(Some(false));
        m.axes.iter_mut().find(|x| x.rotary && x.name == name).expect("a rotary").axis = line;
        machine::set(&world, "m.mch", Some(&m));
        let said = |path: &Toolpath| crate::fixture_struck::op_hits(&world, &op, path, &[jaw], &[], &[]);
        let mut open = both.clone();
        open.moves[0].axis = None;
        let mut refused = vec![both.clone(), open, turn([60.0, 20.0], [40.0, 20.0])];
        let mut posts = vec![
            ("the table alone", turn([0.0, 0.0], [60.0, 0.0])),
            ("the head alone", turn([0.0, 0.0], [0.0, 60.0])),
            ("a held tilt", turn([60.0, 0.0], [60.0, 0.0])),
        ];
        // The joints of this turn leave the head at zero. With no pair the post writes B 180.
        let round = turn([120.0, 0.0], [-120.0, 0.0]);
        if name == "B" && says != no_pair && line.is_some() { posts.push(("round, the head at zero", round)) } else { refused.push(round) }
        // With no pair the post writes the letters of this tilt, and the machine then holds a different one
        // (10 deg). #10196 has the program itself. The solver writes the joints of the tilt for a pair.
        let tilt = turn([60.0, 20.0], [60.0, 20.0]);
        if says.starts_with("table") || says.starts_with("head") { posts.push(("a held tilt of the two", tilt)) } else { refused.push(tilt) }
        for path in &refused {
            let why = said(path).expect_err("a pair that cannot be read");
            assert!(why.starts_with("a fixture that rides the part is not judged") && why.contains(says), "{name} {line:?}: {why}");
        }
        for (what, path) in posts {
            assert!(said(&path).is_ok(), "{name} {line:?}: {what}, as before: {:?}", said(&path));
        }
    }
}

/// [`a_table_b_head`] that goes one way round, with the line of its rotary `name` as given.
fn with_line(name: &str, line: Option<[f64; 3]>) -> Machine {
    let mut m = a_table_b_head(Some(false));
    m.axes.iter_mut().find(|x| x.rotary && x.name == name).expect("a rotary").axis = line;
    m
}

/// What the post gate says on `m` of one box that rides the part, or that stands still.
pub(super) fn said(m: &Machine, path: &Toolpath, steel: FixtureBox, stands_still: bool, joints: bool) -> Result<Vec<usize>, String> {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let steel = [steel];
    let steel = if stands_still { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
    crate::fixture_struck::op_hits_by(&world, None, &op, path, steel, &[], joints).map(|w| crate::fixture_struck::warned_moves(&w))
}

/// The first move states no axis, and the second one turns to the joints A 60 B 60. The tool stands upright on
/// the first move, for each reader of a turn: the jaw on the joint way is found where the pair is stated, the
/// job is refused where a rotary states no line, and each verdict is the one of a stated upright.
#[test]
fn a_path_that_opens_with_no_axis_turns_from_the_upright() {
    let [a, b, _] = axis_to_angles(chain_axis([30.0, 30.0]));
    let jaw = on_the_tool(28.0, a, b);
    for kind in KINDS {
        let mut stated = swing(kind, &[[0.0, 0.0], [0.0, 0.0]]);
        stated.moves[1].axis = Some(chain_axis([60.0, 60.0]));
        let mut open = stated.clone();
        open.moves[0].axis = None;
        for name in ["A", "B"] {
            let m = with_line(name, None);
            let why = said(&m, &open, jaw, false, true).expect_err("the turn cannot be read");
            assert!(why.contains(&format!("its {name} rotary states no axis")), "{kind:?}: {why}");
            assert_eq!(said(&m, &stated, jaw, false, true), Err(why), "{kind:?} {name}");
        }
        for (rollover, stands_still) in [Some(false), Some(true), None].into_iter().flat_map(|r| [(r, false), (r, true)]) {
            let m = a_table_b_head(rollover);
            let of = |path: &Toolpath| said(&m, path, jaw, stands_still, true);
            assert_eq!(of(&open), of(&stated), "{kind:?} {rollover:?}, stands still: {stands_still}");
            assert!(stands_still || of(&open) == Ok(vec![1]), "{kind:?} {rollover:?}: the jaw on the way");
        }
    }
}

/// The letters of a program have a step of 0.001 deg. A letter under it is zero in the program, so the tilt is
/// one of the table alone. One over it is a tilt of the two. An axis that is no number is not read as zero.
#[test]
fn a_letter_that_is_zero_in_the_program_is_zero() {
    let m = with_line("A", None);
    let far = on_the_tool(400.0, 0.0, 90.0);
    let to = |b: f64| said(&m, &swing(MoveKind::Rapid, &[[60.0, 0.0], [60.0, b]]), far, false, true);
    assert_eq!([to(1e-13), to(4e-4)], [Ok(vec![]), Ok(vec![])], "under the step");
    assert!(to(6e-4).is_err(), "0.001 in the program");
    let mut path = swing(MoveKind::Rapid, &[[60.0, 0.0], [60.0, 0.0]]);
    path.moves[1].axis.as_mut().expect("stated")[0] = f64::NAN;
    assert!(said(&m, &path, far, false, true).is_err(), "no number");
}

/// A held tilt of the two on a chain that has no pair: the jaw stands on the tool where the machine holds it,
/// and the letters of the path are 10 deg beside it. It was clear with no message.
#[test]
fn a_jaw_on_a_held_tilt_that_the_machine_does_not_hold_is_refused() {
    let [a, b, _] = axis_to_angles(chain_axis([60.0, 20.0]));
    let jaw = on_the_tool(38.0, a, b);
    for (kind, name) in KINDS.into_iter().flat_map(|k| [(k, "A"), (k, "B")]) {
        let why = said(&with_line(name, None), &swing(kind, &[[60.0, 20.0], [60.0, 20.0]]), jaw, false, true).expect_err("a different tilt");
        assert!(why.starts_with("a fixture that rides the part is not judged") && why.contains(&format!("its {name} rotary states no axis")), "{why}");
    }
}

/// A line that the turn does not use is not read: these jobs are right, and they post. The last three have a
/// post that writes A alone.
#[test]
fn a_line_that_the_turn_does_not_use_is_not_read() {
    let far = on_the_tool(400.0, 0.0, 90.0);
    let round = swing(MoveKind::Rapid, &[[120.0, 0.0], [-120.0, 0.0]]);
    let past = swing(MoveKind::Rapid, &[[70.0, 0.0], [110.0, 0.0]]);
    let under = swing(MoveKind::Rapid, &[[100.0, 0.0], [110.0, 0.0]]);
    let head_off = with_line("B", Some([0.04, 0.9992, 0.0]));
    for (what, m, path, joints) in [
        ("the head stays at zero", &head_off, &round, true),
        ("A alone, and a head that is a little off", &head_off, &round, false),
        ("A alone, along -X", &with_line("A", Some([-1.0, 0.0, 0.0])), &past, false),
        ("A alone, past 90, and a head with no line", &with_line("B", None), &under, false),
    ] {
        assert_eq!(said(m, path, far, false, joints), Ok(vec![]), "{what}");
    }
    // The line of the table is in use.
    let why = said(&with_line("A", Some([0.9992, 0.04, 0.0])), &past, far, false, false).expect_err("a table a little off");
    assert!(why.contains("table rotary is not along X"), "{why}");
}

/// Steel that stands still does not get the refusal of the steel that rides the part. The clamp is far away
/// along X, so no turn about X brings it to the tool.
#[test]
fn a_clamp_alone_does_not_get_the_refusal_of_a_jaw_on_the_part() {
    let mut steel = on_the_tool(15.0, 0.0, 0.0);
    (steel.min.x, steel.max.x) = (900.0, 901.0);
    let m = with_line("A", Some([0.9992, 0.04, 0.0]));
    // B 180 by the letters, and A 180 for a post that writes A alone.
    let path = swing(MoveKind::Rapid, &[[0.0, 0.0], [0.0, 180.0]]);
    assert!(said(&m, &path, steel, false, false).is_err_and(|why| why.contains("rides the part")), "on the part");
    assert_eq!(said(&m, &path, steel, true, false), Ok(vec![]), "standing still");
}
