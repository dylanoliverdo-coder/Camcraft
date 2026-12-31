#![cfg(test)]
//! Two cuts at Z 5 under stock to Z 10, on a 10 mm pitch, with a link on the plane Z 8 between them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{LIFTED_NOTE, Lifts, PriorCell, across, judged, lift, may_lift, posts};
use crate::cl::{CompSide, CompSpan, Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::operation::{KindInfo, seed_params};
use crate::verify::Warning;

const CLEARANCE: f64 = 20.0;
/// No way down of [`two_cuts`] ends under this top.
const LIFTS: Lifts = Lifts { clearance: CLEARANCE, stock_top: 6.0, radius: 3.0, corner: 0.0 };

/// `(rapid, x, z)` for each end point after the start.
fn path(start: (f64, f64), ends: &[(bool, f64, f64)]) -> Toolpath {
    let at = |(x, z): (f64, f64)| Point3::new(x, 0.0, z);
    let mut from = at(start);
    let mut out = Toolpath::default();
    for &(rapid, x, z) in ends {
        let to = at((x, z));
        let (kind, feed) = if rapid { (MoveKind::Rapid, None) } else { (MoveKind::Feed, Some(600.0)) };
        out.moves.push(Move::new(kind, from, to, feed));
        from = to;
    }
    out
}

/// The approach is moves 0 and 1, the first cut 2 and 3, the link 4 to 6, and the second cut 7 and 8.
fn two_cuts() -> Toolpath {
    path(
        (0.0, 30.0),
        &[
            (true, 0.0, CLEARANCE),
            (true, 0.0, 11.0),
            (false, 0.0, 5.0),
            (false, 10.0, 5.0),
            (true, 10.0, 8.0),
            (true, 20.0, 8.0),
            (true, 20.0, 6.0),
            (false, 20.0, 5.0),
            (false, 30.0, 5.0),
        ],
    )
}

fn heights(p: &Toolpath) -> Vec<(f64, f64)> {
    p.moves.iter().map(|m| (m.to.x, m.to.z)).collect()
}

fn cuts(p: &Toolpath) -> Vec<Move> {
    p.moves.iter().filter(|m| m.kind != MoveKind::Rapid).cloned().collect()
}

const RAPID: Warning = Warning::RapidInStock { at: 5 };

/// [`judged`] with no program ahead.
fn judge(lifts: Option<&Lifts>, mut law: impl FnMut(Toolpath) -> Result<(Toolpath, Vec<Warning>), GenError>) -> Result<(Toolpath, Vec<Warning>), GenError> {
    judged(two_cuts(), lifts, &mut PriorCell::new(None), |p, _| law(p))
}

/// A law that finds a rapid that crosses under Z 10, and what `more` finds in the path.
fn law(more: impl Fn(&Toolpath) -> Vec<Warning>) -> impl Fn(Toolpath) -> Result<(Toolpath, Vec<Warning>), GenError> {
    move |p| {
        let low = |m: &Move| m.kind == MoveKind::Rapid && across(m) && m.from.z.min(m.to.z) < 10.0;
        let struck = p.moves.iter().enumerate().filter(|(_, m)| low(m));
        let mut warns: Vec<Warning> = struck.map(|(at, _)| Warning::RapidInStock { at }).collect();
        warns.extend(more(&p));
        Ok((p, warns))
    }
}

#[test]
fn a_link_through_stock_goes_up_across_and_down_to_its_own_end() {
    let plan = two_cuts();
    let (up, index) = lift(plan.clone(), CLEARANCE, &[RAPID]).expect("lifted");
    let link = &heights(&up)[4..7];
    assert_eq!(link, [(10.0, 20.0), (20.0, 20.0), (20.0, 6.0)]);
    assert_eq!(cuts(&up), cuts(&plan));
    assert_eq!(index, [0, 1, 2, 3, 4, 4, 4, 7, 8]);
}

#[test]
fn a_link_that_the_law_does_not_name_is_lifted_with_the_one_that_it_names() {
    let mut plan = two_cuts();
    let tail = path((30.0, 5.0), &[(true, 30.0, 8.0), (true, 40.0, 8.0), (false, 40.0, 5.0)]);
    plan.moves.extend(tail.moves.iter().cloned());
    let (up, index) = lift(plan, CLEARANCE, &[RAPID]).expect("lifted");
    assert!(up.moves.iter().filter(|m| across(m) && m.kind == MoveKind::Rapid).all(|m| m.from.z == CLEARANCE));
    assert_eq!(up.moves.len(), 13, "the last link comes down by a rapid of its own");
    assert_eq!(index.last(), Some(&12));
}

#[test]
fn a_link_that_runs_over_the_clearance_plane_keeps_its_height() {
    let plan = path((0.0, 5.0), &[(true, 0.0, 25.0), (true, 10.0, 8.0), (false, 10.0, 5.0)]);
    let (up, _) = lift(plan, CLEARANCE, &[Warning::RapidInStock { at: 1 }]).expect("lifted");
    assert_eq!(heights(&up), [(0.0, 25.0), (10.0, 25.0), (10.0, 8.0), (10.0, 5.0)]);
    let from_over_it = path((0.0, 25.0), &[(true, 10.0, 8.0)]);
    let (up, _) = lift(from_over_it, CLEARANCE, &[Warning::RapidInStock { at: 0 }]).expect("lifted");
    assert_eq!(heights(&up), [(10.0, 25.0), (10.0, 8.0)]);
    let to_over_it = path((0.0, 8.0), &[(true, 10.0, 25.0)]);
    let (up, _) = lift(to_over_it, CLEARANCE, &[Warning::RapidInStock { at: 0 }]).expect("lifted");
    assert_eq!(heights(&up), [(0.0, 25.0), (10.0, 25.0)]);
}

#[test]
fn a_link_along_y_is_a_crossing_too_and_its_height_is_on_the_lattice_of_the_path() {
    let mut plan = two_cuts();
    for m in &mut plan.moves {
        (m.from, m.to) = (Point3::new(0.0, m.from.x, m.from.z), Point3::new(0.0, m.to.x, m.to.z));
    }
    let (up, _) = lift(plan, CLEARANCE + 1e-7, &[RAPID]).expect("lifted");
    assert_eq!(up.moves[5].from.z, CLEARANCE);
    assert_eq!((up.moves[5].from.y, up.moves[5].to.y), (10.0, 20.0));
}

#[test]
fn nothing_is_lifted_for_a_finding_that_a_lift_does_not_end() {
    // No rapid in stock; one on the way down to the first cut; one that crosses on the clearance plane.
    assert!(lift(two_cuts(), CLEARANCE, &[Warning::PlungeNotJudged { at: 5 }]).is_none());
    assert!(lift(two_cuts(), CLEARANCE, &[RAPID, Warning::RapidInStock { at: 1 }]).is_none());
    let on_the_plane = path((0.0, 5.0), &[(true, 0.0, CLEARANCE), (true, 10.0, CLEARANCE), (true, 10.0, 6.0), (false, 10.0, 5.0)]);
    assert!(lift(on_the_plane, CLEARANCE, &[Warning::RapidInStock { at: 1 }]).is_none());
    // A path that the planner of the links does not edit: the table is turned.
    let mut turned = two_cuts();
    turned.moves[3].rotary = Some(90.0);
    assert!(lift(turned, CLEARANCE, &[RAPID]).is_none());
}

#[test]
fn a_link_inside_a_compensated_span_is_not_lifted() {
    let mut plan = two_cuts();
    let span = |first, last| CompSpan { side: CompSide::Left, radius: 3.0, wear: false, first, last, programmed: Vec::new() };
    plan.comps = vec![span(2, 4)];
    assert!(lift(plan.clone(), CLEARANCE, &[RAPID]).is_none());
    plan.comps = vec![span(6, 8)];
    assert!(lift(plan.clone(), CLEARANCE, &[RAPID]).is_none());
    plan.comps = vec![span(2, 3), span(7, 8)];
    let (up, _) = lift(plan, CLEARANCE, &[RAPID]).expect("the spans are beside the link");
    assert_eq!(up.comps.iter().map(|c| (c.first, c.last)).collect::<Vec<_>>(), [(2, 3), (7, 8)]);
}

#[test]
fn the_lifted_path_goes_out_only_where_it_posts_with_no_new_finding() {
    let index = [0, 1, 2, 3, 4, 4, 4, 9];
    let note = |at| Warning::EngagementExceeded { at, measured_deg: 113.5, limit_deg: 90.0 };
    assert!(posts(&[], &[RAPID], &index));
    assert!(!posts(&[Warning::RapidInStock { at: 4 }], &[RAPID], &index), "a rapid is still in the stock");
    assert!(posts(&[note(9)], &[RAPID, note(7)], &index), "the plan has it at the same move");
    assert!(!posts(&[note(7)], &[RAPID, note(7)], &index), "the plan has it at another move");
    assert!(!posts(&[note(9)], &[RAPID], &index), "the plan does not have it");
}

#[test]
fn the_judge_reads_the_plan_and_then_the_lifted_path() {
    let (out, warns) = judge(Some(&LIFTS), law(|_| Vec::new())).expect("judged");
    assert!(warns.is_empty() && out.notes == [LIFTED_NOTE]);
    assert_eq!(cuts(&out), cuts(&two_cuts()));
}

/// The plan, with its own findings and no note.
fn assert_plan(got: Result<(Toolpath, Vec<Warning>), GenError>, found: usize) {
    let (out, warns) = got.expect("the plan");
    assert_eq!(heights(&out), heights(&two_cuts()));
    assert!(out.notes.is_empty() && warns.len() == found, "{:?} {warns:?}", out.notes);
}

#[test]
fn the_plan_goes_out_where_the_lifted_path_does_not_post() {
    let high = |p: &Toolpath| {
        let at = p.moves.iter().position(|m| across(m) && m.from.z >= CLEARANCE);
        at.map(|at| Warning::RapidInPart { at }).into_iter().collect()
    };
    assert_plan(judge(Some(&LIFTS), law(high)), 1);
    let refuses = |p: Toolpath| match p.moves[5].from.z >= CLEARANCE {
        true => Err(GenError::Invalid("no".into())),
        false => law(|_| Vec::new())(p),
    };
    assert_plan(judge(Some(&LIFTS), refuses), 1);
    // The law finds nothing in the lifted path, but no cut opened the place where the link comes down under the top of the stock.
    let closed = Lifts { stock_top: 10.0, ..LIFTS };
    assert_plan(judge(Some(&closed), law(|_| Vec::new())), 1);
}

#[test]
fn the_way_down_is_read_with_the_shape_of_the_tool() {
    let mut tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog").1;
    tool.corner_r = 1.0;
    let read = |t: &crate::tools::Tool| {
        let l = Lifts::of(t, 20.0, 10.0);
        (l.clearance, l.stock_top, l.radius, l.corner)
    };
    assert_eq!(read(&tool), (20.0, 10.0, 3.0, 0.0), "a flat end has no corner");
    tool.kind = crate::tools::ToolKind::BullNose;
    assert_eq!(read(&tool), (20.0, 10.0, 3.0, 1.0));
}

#[test]
fn a_clearance_plane_under_the_top_of_the_stock_lifts_nothing() {
    let lifts = |over: f64| Lifts { clearance: CLEARANCE, stock_top: CLEARANCE + over, radius: 3.0, corner: 0.0 };
    let mut open = PriorCell::of_grids(None, Some(low_stock()));
    let mut out = |over| judged(two_cuts(), Some(&lifts(over)), &mut open, |p, _| law(|_| Vec::new())(p));
    assert_plan(out(0.001), 1);
    assert_eq!(out(0.0).expect("judged").0.notes, [LIFTED_NOTE]);
}

/// What the program ahead left: Z 5.
fn low_stock() -> crate::stock_sim::Dexel {
    let mut left = crate::stock_sim::Dexel::block(-10.0, -10.0, 40.0, 10.0, 10.0, 0.5).expect("grid");
    left.fill(5.0);
    left
}

/// The way down of the link ends under the top of the stock, in a place that the program ahead cut to Z 5.
#[test]
fn the_stock_ahead_can_open_the_way_down() {
    let lifts = Lifts { stock_top: 10.0, ..LIFTS };
    let mut ahead = PriorCell::of_grids(None, Some(low_stock()));
    let (out, _) = judged(two_cuts(), Some(&lifts), &mut ahead, |p, _| law(|_| Vec::new())(p)).expect("judged");
    assert_eq!(out.notes, [LIFTED_NOTE]);
}

#[test]
fn a_plan_that_no_rapid_holds_is_judged_once() {
    let other = Warning::PlungeNotJudged { at: 7 };
    for (lifts, found) in [(None, vec![RAPID]), (Some(&LIFTS), Vec::new()), (Some(&LIFTS), vec![other])] {
        let mut asked = 0;
        let got = judge(lifts, |p| {
            asked += 1;
            Ok((p, found.clone()))
        });
        assert_plan(got, found.len());
        assert_eq!(asked, 1, "{} {found:?}", lifts.is_some());
    }
}

#[test]
fn five_kinds_may_lift_their_links() {
    let world = crate::world::new_world();
    let lifts = (0..KindInfo::ALL.len()).filter(|&kind| may_lift(&world, "P1", &seed_params(kind)));
    let labels: Vec<&str> = lifts.map(|kind| KindInfo::ALL[kind].label).collect();
    assert_eq!(labels, ["2D Contour", "2D Pocket", "2D Adaptive", "2D Offset", "Circular"]);
}

#[test]
fn a_cancel_during_a_judgement_ends_the_generation() {
    for during in [1, 2] {
        let flag = Arc::new(AtomicBool::new(false));
        let _scope = camcraft_motion::cancel::Scope::install(flag.clone());
        let mut asked = 0;
        let got = judge(Some(&LIFTS), |p| {
            asked += 1;
            flag.store(asked == during, Ordering::Relaxed);
            law(|_| Vec::new())(p)
        });
        assert!(matches!(got, Err(GenError::Cancelled)), "during {during}");
        assert_eq!(asked, during);
    }
}
