//! The table angle that a fixture that stands still is read at (#9778): a table that turns
//! without end, with upright moves between the leans, and the pad of the steel.
//! Provenance: the shipped tilt-head file with its B put under the part; our own paths.

use serde_json::{Value, json};

use super::*;
use crate::cl::{Move, MoveKind, angles_to_axis};
use crate::machine::parse_mch;
use crate::tools::ToolGeom;

/// The built-in tilt head with its B under the part. The B has no travel and unwinds.
pub(crate) fn endless_b_table() -> Machine {
    b_table(Some(false), None)
}

/// [`endless_b_table`] with the `rollover` and the travel of its B as given.
fn b_table(rollover: Option<bool>, travel: Option<(f64, f64)>) -> Machine {
    let mut m: Value = serde_json::from_str(include_str!("../../../assets/machines/tilthead.mch")).expect("mch");
    let parts = &mut m["kinematics"]["default"]["parts"][0]["parts"];
    let head = parts[1]["parts"][0]["parts"][0]["parts"][0].take();
    parts[1]["parts"][0]["parts"] = json!([head]);
    parts[0]["parts"][0]["parts"] = json!([{
        "id": "tlb", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0], "resolution": 0.001
    }]);
    let b = &mut parts[0]["parts"][0]["parts"][0];
    if let Some(r) = rollover {
        b["rollover"] = json!(r);
    }
    if let Some((min, max)) = travel {
        b["travel"] = json!({ "min": min, "max": max });
    }
    parse_mch(&m.to_string()).expect("parses")
}

/// A rapid that stays at X10, one for each pose [A, B].
fn at_x10(poses: &[[f64; 2]]) -> Toolpath {
    let p = Point3::new(10.0, 0.0, 0.0);
    Toolpath::new(poses.iter().map(|[a, b]| Move { axis: angles_to_axis([*a, *b, 0.0]), ..Move::new(MoveKind::Rapid, p, p, None) }).collect())
}

fn run(poses: &[[f64; 2]]) -> MachinePath {
    let m = endless_b_table();
    let (tilt, table) = table_and_head(&m).expect("a B table under an A head");
    let mut runs = read(&m, tilt, table, &at_x10(poses), Point3::new(0.0, 0.0, 0.0)).expect("read").expect("the table turns");
    assert_eq!(runs.len(), 1, "`rollover: false` has one way");
    runs.remove(0)
}

/// The tips of the pieces of source move `at`.
fn tips(run: &MachinePath, at: usize) -> Vec<Point3> {
    run.path.moves.iter().zip(&run.source).filter(|(_, s)| **s == at).map(|(m, _)| m.to).collect()
}

/// At A 90 each B holds the same tool axis, so the post keeps the held B. After an upright
/// move that is B 0, not the B 90 of the lean before it.
#[test]
fn an_upright_move_takes_the_table_back_before_the_next_pole() {
    let run = run(&[[30.0, 90.0], [0.0, 0.0], [90.0, 0.0]]);
    let end = *tips(&run, 2).last().expect("the pole move");
    assert!((end.x - 10.0).abs() < 1e-6 && end.z.abs() < 1e-6, "B0: the part stands as drawn, {end:?}");
}

/// From the upright the table turns the short way to B -90, and not on from the B 90 before.
#[test]
fn the_sweep_after_an_upright_move_starts_from_it() {
    let run = run(&[[30.0, 90.0], [0.0, 0.0], [30.0, -90.0]]);
    // A tip at X10 stands at X10 cos B, Z10 sin B: B 0 to -90 keeps it at Z 0 or under it.
    let turn = tips(&run, 2);
    assert!(turn.len() > 4 && turn.iter().all(|p| p.z < 1e-6 && p.x > -1e-6), "{turn:?}");
}

/// A lean at B 190 (letters B -170) goes back to the upright at B 360: on, and not back.
#[test]
fn a_table_past_a_half_turn_goes_on_to_the_whole_turn() {
    let run = run(&[[30.0, 90.0], [30.0, 170.0], [30.0, -170.0], [0.0, 0.0]]);
    let turn = tips(&run, 3);
    // B 190 to 360: under the line all the way.
    assert!(turn.len() > 4 && turn.iter().all(|p| p.z < 1e-6), "{turn:?}");
}

/// The steel grows by the pad of the path: the true tip can stand that far off it.
#[test]
fn the_steel_grows_by_the_pad() {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 10.0, holder_len: 20.0 };
    let stack = camcraft_tools::holder_profile::HolderStack::cylinder(&tool);
    // The holder ends at X10. The box starts 0.5 mm past it.
    let steel = FixtureBox { min: Point3::new(10.5, -5.0, 22.0), max: Point3::new(20.0, 5.0, 35.0) };
    // The same box with its closed mesh: a mesh only acquits, and must not acquit inside the pad.
    let mesh = MeshedFixture::new("Clamp", steel, crate::geometry::cube(steel.min, steel.max).facets);
    for (kind, meshes) in [("box", &[][..]), ("mesh", std::slice::from_ref(&mesh))] {
        let hits = |pad: f64| {
            let run = MachinePath { path: at_x0(), source: vec![7], pad };
            standing_hits(&[run], (&tool, &stack), &[steel], None, meshes, 0.0)
        };
        assert_eq!(hits(0.0), vec![], "{kind}: clear of the holder");
        assert!(matches!(hits(1.0)[..], [(Warning::FixtureHit { at: 7, .. }, false)]), "{kind}: {:?}", hits(1.0));
    }
}

/// The moves that strike a box round `at` when the tip stands 100 mm from the line of the
/// table and the table goes through `angles` with the head at A30.
fn struck(m: &Machine, angles: &[f64], at: [f64; 3]) -> Vec<usize> {
    struck_by_way(m, angles, at).into_iter().map(|(at, _)| at).collect()
}

/// [`struck`], and for each move if the posted way is clear.
fn struck_by_way(m: &Machine, angles: &[f64], at: [f64; 3]) -> Vec<(usize, bool)> {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 10.0, holder_len: 20.0 };
    let stack = camcraft_tools::holder_profile::HolderStack::cylinder(&tool);
    let tip = Point3::new(100.0, 0.0, 0.0);
    let path = Toolpath::new(angles.iter().map(|b| Move { axis: angles_to_axis([30.0, *b, 0.0]), ..Move::new(MoveKind::Rapid, tip, tip, None) }).collect());
    let runs = on_machine(m, &path, || [0.0; 3]).expect("read").expect("the table turns");
    let steel = FixtureBox { min: Point3::new(at[0] - 5.0, at[1] - 5.0, at[2] - 5.0), max: Point3::new(at[0] + 5.0, at[1] + 5.0, at[2] + 5.0) };
    standing_hits(&runs, (&tool, &stack), &[steel], None, &[], 0.0)
        .into_iter()
        .map(|w| match w {
            (Warning::FixtureHit { at, .. }, other) => (at, other),
            w => panic!("{w:?}"),
        })
        .collect()
}

/// Where the tip stands at B180 and at B0.
const AT_B180: [f64; 3] = [-100.0, 0.0, 0.0];
const AT_B0: [f64; 3] = [100.0, 0.0, 0.0];

/// #9841: from B120 to B-120 a control that wraps goes 120 deg through B180, and one that
/// does not wrap goes 240 deg through B0. Nothing says which one a table does that states
/// `rollover: true` or nothing: the steel on each way is found.
#[test]
fn a_table_that_can_wrap_is_judged_on_both_ways() {
    for rollover in [Some(true), None] {
        for travel in [None, Some((-360.0, 360.0))] {
            let m = b_table(rollover, travel);
            // The posted way is the one through B0.
            assert_eq!(struck_by_way(&m, &[120.0, -120.0], AT_B180), [(1, true)], "{rollover:?} {travel:?}");
            assert_eq!(struck_by_way(&m, &[120.0, -120.0], AT_B0), [(1, false)], "{rollover:?} {travel:?}");
            assert_eq!(struck(&m, &[120.0, -120.0], [0.0, 100.0, 0.0]), Vec::<usize>::new(), "clear of both ways");
        }
    }
}

/// `rollover: false` keeps the one way of the posted angles.
#[test]
fn a_table_that_states_no_rollover_keeps_its_way() {
    let endless = b_table(Some(false), None);
    assert_eq!(struck(&endless, &[120.0, -120.0], AT_B180), [1], "it goes on to B240");
    assert_eq!(struck(&endless, &[120.0, -120.0], AT_B0), Vec::<usize>::new());
    let limited = b_table(Some(false), Some((-360.0, 360.0)));
    assert_eq!(struck(&limited, &[120.0, -120.0], AT_B180), Vec::<usize>::new());
    assert_eq!(struck(&limited, &[120.0, -120.0], AT_B0), [1], "it goes back through B0");
}

/// A stated `rollover` decides, whatever the travel says. When it is not stated, a travel
/// shorter than a whole turn by more than one step of the control has no room for the other way.
#[test]
fn a_stated_rollover_decides_and_a_short_travel_only_without_it() {
    let short = [(-150.0, 150.0), (-179.0, 180.0), (-179.98, 180.0)];
    let whole = [(-179.99, 180.0), (-179.999, 180.0), (-180.0, 180.0)];
    let rows = short.map(|t| (t, false)).into_iter().chain(whole.map(|t| (t, true)));
    for (travel, wraps) in rows {
        for (rollover, both) in [(Some(true), true), (None, wraps), (Some(false), false)] {
            let m = b_table(rollover, Some(travel));
            let at_b180 = if both { vec![1] } else { vec![] };
            assert_eq!(struck(&m, &[120.0, -120.0], AT_B180), at_b180, "{rollover:?} {travel:?}");
            assert_eq!(struck(&m, &[120.0, -120.0], AT_B0), [1], "{rollover:?} {travel:?}: the posted way");
        }
    }
}

/// The note names the keys that end the hold. For a table with no travel, `rollover: false` alone
/// makes the posted way go on through B180: the travel is necessary too.
#[test]
fn the_note_names_the_keys_that_end_the_hold() {
    let bare = b_table(None, None);
    assert_eq!(struck_by_way(&bare, &[120.0, -120.0], AT_B180), [(1, true)]);
    let note = |m: &Machine| other_way(table_and_head(m).expect("a B table under an A head").1);
    assert!(note(&bare).contains("state rollover false and the travel for B"), "{}", note(&bare));
    assert_eq!(struck_by_way(&b_table(Some(false), None), &[120.0, -120.0], AT_B180), [(1, false)], "rollover alone");
    let stated = Some((-360.0, 360.0));
    assert_eq!(struck_by_way(&b_table(Some(false), stated), &[120.0, -120.0], AT_B180), [], "the two keys");
    assert!(note(&b_table(None, stated)).contains("state rollover false for B"));
}

/// A turn under a half turn has one way on each machine, and is not refused.
#[test]
fn a_turn_under_a_half_turn_is_judged_one_way() {
    for rollover in [Some(true), None, Some(false)] {
        let m = b_table(rollover, None);
        assert_eq!(struck(&m, &[60.0, -60.0], AT_B0), [1], "{rollover:?}");
        assert_eq!(struck(&m, &[60.0, -60.0], AT_B180), Vec::<usize>::new(), "{rollover:?}");
    }
}

/// #9841 with #9847: a table that can wrap comes to the last pose on two ways, and the pose is
/// the same. So one [`up_at_end`] is straight up on the machine at the end of each way.
#[test]
fn up_at_the_end_is_straight_up_on_each_way_round() {
    let b_under_a = b_table(None, None);
    let mut a_under_b = b_under_a.clone();
    for a in a_under_b.axes.iter_mut().filter(|a| a.turns_part.is_some()) {
        (a.turns_part, a.travel) = (a.turns_part.map(|t| !t), None);
    }
    for (m, poses) in [(&b_under_a, [[30.0, 120.0], [30.0, -120.0]]), (&a_under_b, [[90.0, 30.0], [-90.0, 30.0]])] {
        let mut path = at_x10(&poses);
        let up = up_at_end(m, &path).expect("read");
        let last = *path.moves.last().expect("a move");
        let to = Point3::new(last.to.x + 50.0 * up[0], last.to.y + 50.0 * up[1], last.to.z + 50.0 * up[2]);
        path.moves.push(Move { axis: last.axis, ..Move::new(MoveKind::Rapid, last.to, to, None) });
        assert_eq!(up_at_end(m, &path), Ok(up), "the way up keeps the pose");
        let runs = on_machine(m, &path, || [0.0; 3]).expect("read").expect("the table turns");
        assert_eq!(runs.len(), 2, "the posted way and the other one");
        for run in &runs {
            let rise = run.path.moves.last().expect("the way up");
            let went = [rise.to.x - rise.from.x, rise.to.y - rise.from.y, rise.to.z - rise.from.z];
            assert!(went.iter().zip([0.0, 0.0, 50.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{went:?}");
        }
    }
}

/// One upright feed along Y at X0.
fn at_x0() -> Toolpath {
    let p = |y: f64| Point3::new(0.0, y, 0.0);
    Toolpath::new(vec![Move::new(MoveKind::Feed, p(-1.0), p(1.0), Some(100.0))])
}

/// What the gate says of one lean at B 180 on `endless_b_table` after `change` of its (A, B).
fn said(change: impl FnOnce(&mut AxisLimits, &mut AxisLimits)) -> Result<bool, String> {
    let mut m = endless_b_table();
    let at = |m: &Machine, n: &str| m.axes.iter().position(|a| a.rotary && a.name == n).expect("a rotary");
    let (ia, ib) = (at(&m, "A"), at(&m, "B"));
    let (mut a, mut b) = (m.axes[ia].clone(), m.axes[ib].clone());
    change(&mut a, &mut b);
    (m.axes[ia], m.axes[ib]) = (a, b);
    on_machine(&m, &at_x10(&[[0.0, 180.0]]), || [0.0; 3]).map(|run| run.is_some())
}

/// The post writes A0 B180 when one rotary of the pair does not state what it turns.
#[test]
fn a_pair_that_states_one_rotary_only_is_refused_by_name() {
    assert_eq!(said(|_, _| {}), Ok(true), "the two stated: read on the machine");
    for keep in [true, false] {
        let why = said(|a, b| { a.turns_part = None; b.turns_part = Some(keep); }).expect_err("A is not stated");
        assert!(why.starts_with("a fixture that stands still is not judged") && why.contains("not for A"), "{why}");
        let why = said(|a, b| { a.turns_part = Some(keep); b.turns_part = None; }).expect_err("B is not stated");
        assert!(why.starts_with("a fixture that stands still is not judged") && why.contains("not for B"), "{why}");
    }
    assert_eq!(said(|a, b| { a.turns_part = None; b.turns_part = None; }), Ok(false), "a job saved before #804 (#9702)");
    let mut m = endless_b_table();
    m.axes.iter_mut().find(|a| a.name == "A").expect("A").turns_part = None;
    assert!(on_machine(&m, &at_x0(), || [0.0; 3]).expect("no lean").is_none(), "an upright path turns nothing");
}

/// Each line of the table that the reading does not know is a refusal, never a clear verdict.
#[test]
fn a_table_line_that_cannot_be_read_is_refused_by_name() {
    let no_pair = "its A and B rotaries do not turn about X and Y";
    let not_level = "the line of its table rotary is not along +X or +Y";
    let head_off = "the line of its head rotary is not along +X or +Y";
    let moved = "moves the line off the WCS origin";
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let rows: [(&str, Result<bool, String>); 5] = [
        (no_pair, said(|_, b| b.axis = Some([0.0, h, h]))),
        (not_level, said(|_, b| b.axis = Some([0.03, 0.9995, 0.0]))),
        (head_off, said(|a, _| a.axis = Some([0.9995, 0.03, 0.0]))),
        (moved, said(|_, b| b.pivot = Some([1.0, 0.0, 0.0]))),
        (moved, said(|_, b| b.offset = Some([0.0, 0.0, 1.0]))),
    ];
    for (want, got) in rows {
        let why = got.expect_err(want);
        assert!(why.starts_with("a fixture that stands still is not judged") && why.contains(want), "{want}: {why}");
    }
}

/// #9847: up on the machine, as a direction on the part. Where the table does the whole
/// tilt it is the tool itself, and past that the tool leans by the angle of the head alone.
#[test]
fn up_goes_round_with_the_table_and_not_with_the_head() {
    // The cosine of the lean of the tool on the machine, at the angles that its rotaries have.
    // The table is the outer turn: Rx(A) Ry(B) Z on an A table, Ry(B) Rx(A) Z on a B table.
    let lean = |m: &Machine, a: f64, b: f64| {
        let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
        let (tilt, _) = table_and_head(m).expect("a table under a head");
        let axis = match tilt {
            HeadTilt::A => [ca * sb, -sa, ca * cb],
            HeadTilt::B => [sb, -sa * cb, ca * cb],
        };
        let p = Point3::new(10.0, 0.0, 0.0);
        let path = Toolpath::new(vec![Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, p, p, None) }]);
        up_at_end(m, &path).expect("read").iter().zip(axis).map(|(u, v)| u * v).sum::<f64>()
    };
    let b_table = endless_b_table();
    let mut a_table = b_table.clone();
    for a in &mut a_table.axes {
        a.turns_part = a.turns_part.map(|t| !t);
    }
    // (machine, A, B, angle that the head has in the posted pose)
    for (m, a, b, head) in [
        (&b_table, 0.0, 120.0, 0.0),
        // The letters keep A in -90..90: this tool posts as A70 with the table at B180.
        (&b_table, 110.0, 0.0, 70.0),
        (&b_table, 110.0, 40.0, 70.0),
        (&b_table, 30.0, 170.0, 30.0),
        (&a_table, 50.0, 0.0, 0.0),
        (&a_table, 0.0, 110.0, 110.0),
        // A-140 B70 is the same tool, and past the travel of A.
        (&a_table, 40.0, 110.0, 110.0),
        (&a_table, 112.0, 46.0, 46.0),
    ] {
        let read = lean(m, a, b).clamp(-1.0, 1.0).acos().to_degrees();
        assert!((read - head).abs() < 0.01, "A{a} B{b}: the head leans {head} degrees, read {read}");
    }
    let mut half = b_table.clone();
    half.axes.iter_mut().filter(|a| a.name == "A").for_each(|a| a.turns_part = None);
    let why = |m: &Machine, pose: [f64; 2]| up_at_end(m, &at_x10(&[pose])).map_err(|(what, _)| what);
    assert_eq!(why(&half, [0.0, 120.0]), Err(InTheWay::PoseNotRead), "a pair that is half stated is not read");
    // A line along -Y is stated in full: the machine file is not what is wrong.
    let mut minus = b_table.clone();
    minus.axes.iter_mut().filter(|a| a.name == "B").for_each(|a| a.axis = Some([0.0, -1.0, 0.0]));
    assert_eq!(why(&minus, [0.0, 120.0]), Err(InTheWay::LineNotRead));
    assert_eq!(why(&minus, [30.0, 0.0]), Ok([0.0, 0.0, 1.0]), "the head reaches it with the table at 0");
}

/// #9847: only a tilting rotary that states nothing asks for the machine file.
#[test]
fn a_rotary_that_states_nothing_is_known() {
    let mut m = endless_b_table();
    assert!(!unstated(&m));
    m.axes.iter_mut().filter(|a| a.name == "A").for_each(|a| a.turns_part = None);
    assert!(unstated(&m));
}
