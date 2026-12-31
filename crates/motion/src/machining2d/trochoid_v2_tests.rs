//! #4897: the V2 Trochoidal Slot read off its moves: the contact angle, the
//! walls, the floor and the returns; each setting that it does not plan is
//! refused by name.

use super::*;
use crate::quality::{QualitySpec, measure};
use angle::true_angle;

#[path = "trochoid_v2_angle_tests.rs"]
mod angle;

fn params(width: f64, step: f64) -> TrochoidParams {
    TrochoidParams {
        tool_diameter: 6.0,
        width,
        loop_width: None,
        step,
        max_engagement: 90.0,
        ret: TrochoidReturn::Microlift { height: 0.2 },
        smoothing: 0.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(5.0),
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        return_feed: 1200.0,
        plunge_feed: 200.0,
        climb: true,
        stock_top: None,
    }
}

const A: Point2 = Point2 { x: 5.0, y: 3.0 };
const B: Point2 = Point2 { x: 21.0, y: 15.0 };

fn text(r: Result<Toolpath, GenError>) -> String {
    match r {
        Ok(p) => panic!("refused by name, got {} moves", p.moves.len()),
        Err(e) => e.to_string(),
    }
}

/// The path clears its slot, stays in it and holds the limit: read here one
/// more time, with the readers of this module's judge.
fn proven(p: &TrochoidParams) -> Toolpath {
    let path = trochoid_v2(A, B, p).expect("plans");
    let s = Slot::new(A, B, 3.0, 0.5 * p.width - 3.0 - p.stock_to_leave).expect("slot");
    let wall = s.wall(64).expect("wall");
    let deg = check::load(&s, &wall, &path, p.max_engagement).expect("load");
    assert!(deg > 20.0, "the tool cuts: {deg}");
    check::covers(&s, &path, p.bottom_z).expect("covers");
    path
}

#[test]
fn a_slot_is_cleared_to_its_walls_within_the_engagement_limit() {
    std::thread::scope(|s| {
        for (w, step) in [(9.0, 0.5), (12.0, 1.2), (16.0, 1.2), (24.0, 1.2)] {
            s.spawn(move || proven(&params(w, step)));
        }
    });
}

#[test]
fn a_coarse_step_is_cut_to_hold_the_limit_and_the_note_says_so() {
    let path = trochoid_v2(A, B, &params(12.0, 1.2)).expect("plans");
    assert!(path.notes.iter().any(|n| n.contains("the forward step was cut from 1.200 to")), "{:?}", path.notes);
    let fine = trochoid_v2(A, B, &params(12.0, 0.5)).expect("plans");
    assert!(fine.notes.iter().all(|n| !n.contains("was cut from") && !n.contains("smoothing")), "{:?}", fine.notes);
    // The seeded smoothing radius plans the same path, and a note says so.
    let round = trochoid_v2(A, B, &TrochoidParams { smoothing: 1.0, ..params(12.0, 0.5) }).expect("plans");
    assert_eq!(round.moves, fine.moves);
    assert!(round.notes.iter().any(|n| n.contains("the smoothing radius (1.000 mm) is not used")), "{:?}", round.notes);
}

#[test]
fn the_returns_are_lifted_by_the_user_setting() {
    let feeds_at = |p: &Toolpath, z: f64| p.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some() && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9).count();
    let mut p = params(12.0, 0.6);
    let lift = proven(&p);
    assert!(feeds_at(&lift, -1.8) > 10, "arcs at the lift height");
    p.ret = TrochoidReturn::Retract;
    let hop = proven(&p);
    assert_eq!(feeds_at(&hop, -1.8), 0);
    let hops = hop.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.from.z - 5.0).abs() < 1e-9 && (m.to.z - 5.0).abs() < 1e-9).count();
    assert!(hops > 10, "{hops} hops at the retract plane");
}

#[test]
fn each_level_is_cleared_and_stock_to_leave_stays_on_the_walls() {
    let p = TrochoidParams { stock_to_leave: 0.3, bottom_z: -4.0, ..params(12.0, 0.6) };
    let path = proven(&p);
    let s = Slot::new(A, B, 3.0, 2.7).expect("slot");
    check::covers(&s, &path, -2.0).expect("the first level is cleared too");
}

#[test]
fn a_missing_lap_and_a_move_past_the_wall_are_seen() {
    let p = params(12.0, 0.6);
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let wall = s.wall(64).expect("wall");
    let (whole, _) = level(&s, &p, -2.0, 0.0, 0.6).expect("level");
    let last_hop = whole.moves.iter().rposition(|m| m.kind == MoveKind::Rapid && m.to.z < 4.0).expect("the hop to the lap");
    let short = Toolpath::new(whole.moves[..last_hop].to_vec());
    let e = check::covers(&s, &short, -2.0).expect_err("the walls are not finished").to_string();
    assert!(e.contains("leave") && e.contains("of material"), "{e}");
    let narrow = Slot::new(A, B, 3.0, 2.9).expect("slot");
    let e = check::covers(&narrow, &whole, -2.0).expect_err("past the wall").to_string();
    assert!(e.contains("would cut into a wall"), "{e}");
    // A full-width pass along the centre line reads as a slot cut.
    let mut b = PathBuilder::new(Point3::new(A.x, A.y, -2.0));
    b.push(MoveKind::Feed, Point3::new(B.x, B.y, -2.0), Some(600.0));
    let mut st = check::stock(&s, &wall, 0.0, -2.0).expect("stock");
    let q = measure(&b.finish(), &mut st, &QualitySpec::new(6.0)).expect("measure");
    assert!(q.max_load() > 0.9, "{}", q.max_load());
}

#[test]
fn what_v2_does_not_plan_is_refused_by_name() {
    let ok = params(12.0, 0.6);
    let cases = [
        (TrochoidParams { climb: false, ..ok }, "conventional milling"),
        (TrochoidParams { loop_width: Some(4.0), ..ok }, "Loop width"),
        (TrochoidParams { width: 6.4, ..ok }, "no turn-back"),
        (TrochoidParams { max_engagement: 30.0, ..ok }, "above the limit 30.0 deg"),
    ];
    for (p, want) in cases {
        let e = text(trochoid_v2(A, B, &p));
        assert!(e.starts_with(V2_TROCHOIDAL_SLOT) || e.contains(V2_TROCHOIDAL_SLOT), "{e}");
        assert!(e.contains(want), "{want}: {e}");
    }
    assert!(text(trochoid_v2(A, A, &ok)).contains("two distinct"));
}

/// #8805 pre-read: a cut inside the circle of the helix counts too.
#[test]
fn a_deep_cut_inside_the_circle_of_the_helix_is_refused() {
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let wall = s.wall(64).expect("wall");
    let at = |along: f64, z: f64| {
        let q = s.place(along, 0.0);
        Point3::new(q.x, q.y, z)
    };
    // One turn down to the floor, no flat circle, then straight across it.
    let mut b = PathBuilder::new(at(2.9, 0.0));
    b.push_arc(MoveKind::Feed, at(-2.9, -1.0), Some(200.0), A, true);
    b.push_arc(MoveKind::Feed, at(2.9, -2.0), Some(200.0), A, true);
    b.push(MoveKind::Feed, at(-2.9, -2.0), Some(600.0));
    let path = b.finish();
    let q = measure(&path, &mut check::stock(&s, &wall, 0.0, -2.0).expect("stock"), &QualitySpec::new(6.0)).expect("measure");
    assert_eq!(q.max_deg, 0.0, "the meter itself counts the cut as entry");
    let e = check::load(&s, &wall, &path, 90.0).expect_err("over the limit").to_string();
    assert!(e.contains("above the limit 90.0 deg"), "{e}");
}

/// #8805 pre-read: a rapid on the floor clears nothing, and a plunge into
/// material is refused.
#[test]
fn a_rapid_on_the_floor_is_no_cut_and_a_plunge_needs_cleared_material() {
    let p = params(12.0, 0.6);
    let s = Slot::new(A, B, 3.0, 3.0).expect("slot");
    let (whole, _) = level(&s, &p, -2.0, 0.0, 0.6).expect("level");
    check::covers(&s, &whole, -2.0).expect("the feeds clear the level");
    let mut rapid = whole.clone();
    for m in rapid.moves.iter_mut().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z) {
        m.kind = MoveKind::Rapid;
    }
    let e = check::covers(&s, &rapid, -2.0).expect_err("rapids").to_string();
    assert!(e.contains("material"), "{e}");
    let mut b = PathBuilder::new(Point3::new(B.x, B.y, 1.0));
    b.push(MoveKind::Feed, Point3::new(B.x, B.y, -2.0), Some(200.0));
    let e = check::covers(&s, &b.finish(), -2.0).expect_err("solid").to_string();
    assert!(e.contains("would go into material"), "{e}");
}

/// #8805 pre-read: the whole path of a slot with a short last level, on a
/// stock that this test builds itself: nothing stands in the slot at each
/// depth, and the material beside it, with the allowance, is not cut.
#[test]
fn a_stock_of_its_own_shows_the_slot_cleared_at_each_depth_and_the_walls_whole() {
    std::thread::scope(|t| {
        for leave in [0.0, 0.3] {
            t.spawn(move || {
                let p = TrochoidParams { stock_to_leave: leave, bottom_z: -5.0, ..params(12.0, 0.6) };
                let path = trochoid_v2(A, B, &p).expect("plans");
                let half = 6.0 - leave;
                let spec = QualitySpec::new(6.0);
                let grid = 1.5 * spec.cell;
                let line = [vec![A, B]];
                let slot = |w: f64| Region::sweep(&line, w).expect("slot");
                let block = slot(half + 2.0);
                let beside = block.difference(&slot(half + grid)).expect("beside");
                for floor in [-2.0, -4.0, -5.0] {
                    // The levels down to `floor` only.
                    let end = path.moves.iter().rposition(|m| (m.to.z - floor).abs() < 1e-9).expect("the level");
                    let part = Toolpath::new(path.moves[..=end].to_vec());
                    let mut st = crate::quality::stock_for(&block, 0.0, -5.0, 6.0, &spec).expect("stock");
                    measure(&part, &mut st, &spec).expect("cut");
                    let rest = crate::quality::rest_area(&st, &slot(half - grid), floor).expect("rest");
                    assert_eq!(rest, 0.0, "leave {leave}, Z{floor}: {rest} mm2 stand in the slot");
                    let whole = crate::quality::rest_area(&st, &beside, -1e-3 - 1e-6).expect("beside");
                    assert!((whole - beside.area()).abs() < 0.02 * beside.area(), "leave {leave}, Z{floor}: {whole} of {} mm2 beside the slot", beside.area());
                }
            });
        }
    });
}

/// #8805 pre-read: a smaller step does not always lower the angle. The
/// refusal names the least angle that was read, and never the bound on the
/// strokes of a step that the planner made itself.
#[test]
fn a_limit_that_no_step_holds_is_refused_with_the_least_angle() {
    let p = TrochoidParams { max_engagement: 70.0, ..params(12.0, 0.6) };
    let far = Point2::new(A.x + 200.0, A.y);
    let e = text(trochoid_v2(A, far, &p));
    assert!(e.contains("above the limit 70.0 deg") && e.contains("the lowest of the steps"), "{e}");
    assert!(!e.contains("raise the forward step"), "{e}");
    // The bound on the strokes is the reason where the user's own step is over it.
    let e = text(trochoid_v2(A, far, &TrochoidParams { step: 0.3, ..p }));
    assert!(e.contains("raise the forward step"), "{e}");
}

/// The note names why the step was cut: no limit is over 180 degrees.
#[test]
fn a_step_that_was_cut_for_the_turn_back_does_not_blame_the_limit() {
    let path = trochoid_v2(A, B, &TrochoidParams { max_engagement: 180.0, ..params(12.0, 3.0) }).expect("plans");
    let note = path.notes.iter().find(|n| n.contains("the forward step was cut")).expect("the note");
    assert!(note.contains("no way to turn back") && !note.contains("engagement limit"), "{note}");
}

/// #8805 pre-read: the planner reads each path before it gives it out. A
/// path that is spoiled between the plan and the proofs is refused.
#[test]
fn the_planner_refuses_a_path_that_a_proof_does_not_pass() {
    let refused = |p: TrochoidParams, made: &dyn Fn(Toolpath) -> Toolpath| judged(A, B, &p, made).expect_err("refused").to_string();
    let one = params(12.0, 0.6);
    // The walls and the floor: the last cuts clear nothing.
    let e = refused(one, &|mut t| {
        let n = t.moves.len();
        t.moves[n - 9..].iter_mut().for_each(|m| m.kind = MoveKind::Rapid);
        t
    });
    assert!(e.contains("of material"), "{e}");
    // After the first flat cut at `z`: along the slot at `z` + `up`, and back.
    let detour = |t: Toolpath, z: f64, up: f64| {
        let k = t.moves.iter().position(|m| m.kind == MoveKind::Feed && m.from.z == z && m.to.z == z).expect("a flat cut");
        let at = t.moves[k].to;
        let mut b = PathBuilder::new(at);
        for to in [Point3::new(at.x, at.y, z + up), Point3::new(B.x, B.y, z + up), Point3::new(at.x, at.y, z + up), at] {
            if b.at() != to {
                b.push(MoveKind::Feed, to, Some(600.0));
            }
        }
        let mut moves = t.moves[..=k].to_vec();
        moves.extend(b.finish().moves);
        moves.extend_from_slice(&t.moves[k + 1..]);
        Toolpath::new(moves)
    };
    // A lifted return over stock that still stands.
    let e = refused(one, &|t| detour(t, -2.0, 0.2));
    assert!(e.contains("a lifted return at"), "{e}");
    // A cut at full width on the one level, and on the second level.
    for (p, z) in [(one, -2.0), (TrochoidParams { bottom_z: -4.0, ..one }, -4.0)] {
        let e = refused(p, &|t| detour(t, z, 0.0));
        assert!(e.contains("the tool is engaged") && e.contains("above the limit"), "{z}: {e}");
    }
}

/// #8837: the slots of the review of #8805, whose paths were up to 8 degrees
/// over the limit. The step is cut until the true angle holds it, or the slot
/// is refused by the angle. The step is pinned: a reader that reads low takes
/// a larger one (0.400, 0.640 and 0.768 mm for a reader 8.4 degrees low).
#[test]
fn the_slots_that_read_low_hold_their_limit_or_are_refused() {
    let cases = [(9.5, 0.8, 90.0, Some(0.52)), (12.0, 1.2, 90.0, Some(0.62)), (8.0, 0.4, 90.0, Some(0.33)), (20.0, 1.0, 60.0, None)];
    std::thread::scope(|s| {
        for (w, step, max_engagement, most) in cases {
            s.spawn(move || {
                let p = TrochoidParams { max_engagement, ret: TrochoidReturn::Retract, ..params(w, step) };
                let made = trochoid_v2(A, B, &p);
                println!("ROW slot {w}, {step} mm, limit {max_engagement}: {:?}", made.as_ref().map(|t| &t.notes));
                match made {
                    Ok(path) => {
                        assert!(most.is_some_and(|m| step_of(&path) <= m), "slot {w}: at most {most:?} mm: {:?}", path.notes);
                        let deg = true_angle(&path, w);
                        assert!(deg > 60.0 && deg <= max_engagement, "slot {w}: {deg:.1} deg, limit {max_engagement}");
                    }
                    Err(e) => assert!(most.is_none() && e.to_string().contains("that is the lowest of the steps that were tried (turn"), "slot {w}: {e}"),
                }
            });
        }
    });
}

/// Review of #8936: the result does not turn on the step that the user types.
/// The seed value of the operation (1.0 mm) was refused, 1.2 and 0.8 planned.
#[test]
fn a_narrow_slot_plans_from_each_typed_step() {
    std::thread::scope(|s| {
        for step in [1.2, 1.0, 0.8] {
            s.spawn(move || {
                let p = TrochoidParams { ret: TrochoidReturn::Retract, ..params(7.5, step) };
                let path = trochoid_v2(A, B, &p).unwrap_or_else(|e| panic!("step {step}: {e}"));
                assert!(true_angle(&path, 7.5) <= 90.0, "step {step}: {:?}", path.notes);
            });
        }
    });
}

/// Review of #8936: the swept area left loops that print as 0.0000 mm2 in a
/// narrow slot, and the finished path was refused for them.
#[test]
fn a_narrow_slot_is_not_refused_for_a_sliver_of_rounding() {
    std::thread::scope(|s| {
        for (tool, width, step) in [(8.0, 9.0, 0.4), (12.7, 14.2875, 0.635), (16.0, 18.0, 0.635)] {
            s.spawn(move || {
                let p = TrochoidParams { tool_diameter: tool, ret: TrochoidReturn::Retract, ..params(width, step) };
                trochoid_v2(A, Point2::new(A.x + 40.0, A.y), &p).unwrap_or_else(|e| panic!("{tool} in {width}: {e}"));
            });
        }
    });
}

/// The hints of the kernel speak of a strategy, which this kind has not.
#[test]
fn no_refusal_speaks_of_a_pocket_or_a_strategy() {
    let e = text(trochoid_v2(A, B, &params(6.4, 1.0)));
    assert!(e.contains("no turn-back") && e.contains("use the old planner"), "{e}");
    let hint = "take a smaller step or another first front, or plan this pocket with another strategy";
    assert_eq!(in_words(hint), "take a smaller step or another first front, or use the old planner");
}

/// The forward step that the note of the path states, mm.
fn step_of(path: &Toolpath) -> f64 {
    let note = path.notes.iter().find_map(|n| n.split_once("strokes a level at a ")).expect("the note of the step");
    note.1.split_once(" mm step").and_then(|(s, _)| s.parse().ok()).expect("a step in mm")
}

/// #8837: the angle can rise at one step and fall again at a smaller one (slot
/// 9.5 mm: 72 degrees at 0.256 mm, 73 at 0.205, 62 at 0.164). The search goes
/// on past the rise: a slot that a smaller step holds is not refused. The
/// typed step is the last one before the rise (#9506).
#[test]
fn the_search_goes_on_where_the_angle_rises_at_one_step() {
    std::thread::scope(|s| {
        for (w, step, max_engagement) in [(9.5, 0.256, 70.0), (10.0, 0.256, 65.0)] {
            s.spawn(move || {
                let p = TrochoidParams { max_engagement, ret: TrochoidReturn::Retract, ..params(w, step) };
                let path = trochoid_v2(A, B, &p).unwrap_or_else(|e| panic!("slot {w}: {e}"));
                assert!(step_of(&path) < 0.2, "slot {w}: {:?}", path.notes);
            });
        }
    });
}
