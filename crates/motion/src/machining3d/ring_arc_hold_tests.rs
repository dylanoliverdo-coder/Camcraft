//! #8881 on a made-up level: a 10 x 10 pocket floor with a square post in
//! it, a 2 mm tool, and hand-made arcs that bow toward the walls by a
//! known amount. A module of `ring_arc_hold`.
//! Provenance: our own fixtures; no vendor material consulted.

use super::super::level_side::ring_arcs;
use super::super::params::{Entry3D, Pocket3DParams};
use super::{Finish, RING_ARC_REACH, beside_edge, vertices};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};
use crate::machining2d::{ARC_FIT_TOL, PocketStrategy, Seg, fit_arcs_ends};
use camcraft_sim::verify::ToolGeom;

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]).unwrap()
}

const R: f64 = 1.0;

/// A post on 4..6 x 4..6, from Z 0 to Z 5.
fn post() -> Vec<Triangle> {
    cube(Point3::new(4.0, 4.0, 0.0), Point3::new(6.0, 6.0, 5.0)).facets.to_vec()
}

fn finish<'a>(facets: &'a [Triangle], footprint: &'a Region, leave: f64, corner: f64) -> Finish<'a> {
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 10.0, shank_radius: R, shank_len: 0.0, holder_radius: R, holder_len: 0.0 };
    Finish { facets, footprint, tool, corner, leave, shell: false, first: 0 }
}

/// `f` over hand-made fits of `passes`, each arc ending on the first
/// vertex at its end: what they become, and how many arcs went back.
fn put_back(f: &Finish, area: &Region, passes: &[Vec<Point2>], runs: &[Vec<Seg>]) -> (Vec<Vec<Seg>>, usize) {
    let fits: Vec<Vec<(Seg, usize)>> = passes
        .iter()
        .zip(runs)
        .map(|(pass, run)| {
            let mut at = 0;
            let mut end = |seg: &Seg| {
                at = match seg {
                    Seg::Line(qs) => at + qs.len(),
                    Seg::Arc { to, .. } => (at + 1..pass.len()).find(|&j| pass[j] == *to).unwrap(),
                };
                (seg.clone(), at)
            };
            run.iter().map(&mut end).collect()
        })
        .collect();
    let mut out = runs.to_vec();
    let held = f.hold(area, passes, &fits, &mut out, 2.0);
    (out, held)
}

/// The three vertices x = `xs` on the line at `y`, and the centre of the
/// arc through the outer two that bows `sag` up from it.
fn bow(xs: [f64; 3], y: f64, sag: f64) -> (Vec<Point2>, Point2) {
    let half = (xs[2] - xs[0]).abs() * 0.5;
    let r = (half * half + sag * sag) / (2.0 * sag);
    (xs.map(|x| pt(x, y)).to_vec(), pt(xs[1], y + sag - r))
}

fn footprint() -> Region {
    Region::new(vec![rect(0.0, 0.0, 10.0, 10.0)]).unwrap()
}

/// The centre area beside the post: the tool's radius and `leave` off it.
fn area(leave: f64) -> Region {
    let d = R + leave;
    Region::new(vec![rect(d, d, 10.0 - d, 10.0 - d), rect(4.0 - d, 4.0 - d, 6.0 + d, 6.0 + d)]).unwrap()
}

/// An arc along the post's south side that bows toward it: held exactly
/// where the verifier's 0.01 mm is passed, whichever way it runs. A leave
/// is room it may spend, and a negative one widens the allowance.
#[test]
fn an_arc_is_held_only_where_it_cuts_past_the_allowance() {
    let (part, foot) = (post(), footprint());
    for (leave, sag, kept) in [(0.0, 0.004, true), (0.0, 0.009, true), (0.0, 0.0125, false), (0.005, 0.0125, true), (0.005, 0.0175, false), (-0.1, 0.004, true), (-0.1, 0.0125, false)] {
        for (ccw, xs) in [(false, [4.5, 5.0, 5.5]), (true, [5.5, 5.0, 4.5])] {
            let (pass, c) = bow(xs, 4.0 - R - leave, sag);
            let run = vec![Seg::Arc { center: c, ccw, to: pass[2] }];
            let want = if kept { run.clone() } else { vec![Seg::Line(pass[1..].to_vec())] };
            let out = put_back(&finish(&part, &foot, leave, 0.0), &area(leave), &[pass], &[run]);
            assert_eq!(out, (vec![want], usize::from(!kept)), "leave {leave} sag {sag} ccw {ccw}");
        }
    }
}

/// The pocket's own outline is a wall too, with no part standing there.
#[test]
fn an_arc_past_the_footprint_is_held() {
    let foot = footprint();
    let (pass, c) = bow([4.5, 5.0, 5.5], 10.0 - R, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let out = put_back(&finish(&post(), &foot, 0.0, 0.0), &area(0.0), std::slice::from_ref(&pass), &[run]);
    assert_eq!(out, (vec![vec![Seg::Line(pass[1..].to_vec())]], 1));
}

/// The tool's true tip is read: beside a step 0.1 mm over the tip a ball
/// stands clear, and a square end does not.
#[test]
fn a_ball_is_read_by_its_own_tip() {
    let foot = footprint();
    let step = cube(Point3::new(4.0, 4.0, 0.0), Point3::new(6.0, 6.0, 2.1)).facets.to_vec();
    let (pass, c) = bow([4.5, 5.0, 5.5], 4.0 - R, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    for (corner, kept) in [(R, true), (0.0, false)] {
        let (_, held) = put_back(&finish(&step, &foot, 0.0, corner), &area(0.0), std::slice::from_ref(&pass), std::slice::from_ref(&run));
        assert_eq!(held == 0, kept, "corner {corner}");
    }
}

/// Only the convicted arc of a level goes back to lines: the arc before it
/// on the same pass, and another pass, stay.
#[test]
fn only_the_convicted_arc_goes_back_to_lines() {
    let (part, foot) = (post(), footprint());
    let (a, ca) = bow([4.0, 4.4, 4.8], 3.0, 0.004);
    let (b, cb) = bow([5.0, 5.4, 5.8], 3.0, 0.0125);
    let pass = [vec![pt(3.5, 2.5)], a.clone(), b.clone(), vec![pt(6.5, 2.5)]].concat();
    let run = vec![
        Seg::Line(vec![a[0]]),
        Seg::Arc { center: ca, ccw: false, to: a[2] },
        Seg::Line(vec![b[0]]),
        Seg::Arc { center: cb, ccw: false, to: b[2] },
        Seg::Line(vec![pt(6.5, 2.5)]),
    ];
    let (other, co) = bow([4.5, 5.0, 5.5], 3.0, 0.006);
    let two = vec![Seg::Arc { center: co, ccw: false, to: other[2] }];
    let mut want = run.clone();
    want[3] = Seg::Line(b[1..].to_vec());
    let out = put_back(&finish(&part, &foot, 0.0, 0.0), &area(0.0), &[pass, other], &[run, two.clone()]);
    assert_eq!(out, (vec![want, two], 1));
}

/// A pass that runs through one point twice: the fit's arc ends on the
/// later copy, and it goes back to every vertex up to that copy. Only
/// that arc: the arc before it, which also ends on a repeated point, and
/// the walk after it stay.
#[test]
fn an_arc_that_ends_on_a_repeated_vertex_goes_back_whole() {
    let pass = [pt(0.0, 0.0), pt(1.0, 0.0), pt(2.0, 0.0), pt(2.000001, 0.0), pt(2.0, 0.0), pt(3.0, 1.0)];
    let arc = Seg::Arc { center: pt(1.0, -9.0), ccw: false, to: pass[2] };
    let fit = [(arc.clone(), 4), (Seg::Line(vec![pass[5]]), 5)];
    assert_eq!(vertices(&pass, &fit, pass[0], &arc), Some(&pass[1..=4]));
    assert_eq!(vertices(&pass, &fit, pass[1], &arc), None, "another start is another arc");
    let other = Seg::Arc { center: pt(1.0, 9.0), ccw: true, to: pass[2] };
    assert_eq!(vertices(&pass, &fit, pass[0], &other), None, "no piece of the fit");

    let (part, foot) = (post(), footprint());
    let (a, ca) = bow([4.0, 4.4, 4.8], 3.0, 0.004);
    let (b, cb) = bow([5.0, 5.4, 5.8], 3.0, 0.0125);
    let twice = |p: Point2| vec![pt(p.x + 1e-6, p.y), p];
    let pass = [a.clone(), twice(a[2]), b.clone(), twice(b[2]), vec![pt(6.5, 2.5)]].concat();
    let arc = |c, to| Seg::Arc { center: c, ccw: false, to };
    let run = vec![arc(ca, a[2]), Seg::Line(vec![b[0]]), arc(cb, b[2]), Seg::Line(vec![pt(6.5, 2.5)])];
    let fit: Vec<(Seg, usize)> = run.iter().cloned().zip([4, 5, 9, 10]).collect();
    let mut out = vec![run.clone()];
    assert_eq!(finish(&part, &foot, 0.0, 0.0).hold(&area(0.0), std::slice::from_ref(&pass), &[fit], &mut out, 2.0), 1);
    let mut want = run;
    want[2] = Seg::Line(pass[6..=9].to_vec());
    assert_eq!(out, vec![want]);
}

/// The arc through `n` vertices `step` apart along x on the circle of
/// radius `r` that peaks at (5, `peak`), bowing up (`up`) or down.
fn crown(n: usize, r: f64, chord: f64, peak: f64, up: bool) -> Vec<Point2> {
    let half = (chord / (2.0 * r)).asin();
    let turn = |k: usize| (2.0 * k as f64 - (n - 1) as f64) * half;
    (0..n).map(|k| pt(5.0 + r * turn(k).sin(), peak - (1.0 - turn(k).cos()) * if up { r } else { -r })).collect()
}

/// The fit itself says which copy of a repeated vertex an arc ends on.
#[test]
fn the_fit_names_the_vertex_each_piece_ends_on() {
    let ring = crown(6, 10.0, 0.85, 3.0, true);
    let end = ring[5];
    let pass = [ring, vec![pt(end.x + 1e-6, end.y), end, pt(end.x, 1.0)]].concat();
    for side in [None, Some(true), Some(false)] {
        let fit = fit_arcs_ends(&pass, ARC_FIT_TOL, side);
        let mut at = 0;
        for (seg, to) in &fit {
            match seg {
                Seg::Line(qs) => assert_eq!(qs[..], pass[at + 1..=*to], "{fit:?}"),
                Seg::Arc { to: p, .. } => assert!(*p == pass[*to] && *to > at, "{fit:?}"),
            }
            at = *to;
        }
        assert_eq!(at, pass.len() - 1, "{fit:?}");
    }
    let fit = fit_arcs_ends(&pass, ARC_FIT_TOL, None);
    assert!(matches!(fit[0], (Seg::Arc { .. }, 7)), "the later copy: {fit:?}");
    // More than half a turn is posted as two arcs, each with its own end.
    let ring: Vec<_> = (0..=30).map(|i| (f64::from(i) * std::f64::consts::PI / 24.0).sin_cos()).map(|(y, x)| pt(3.0 * x, 3.0 * y)).collect();
    let ends: Vec<usize> = fit_arcs_ends(&ring, ARC_FIT_TOL, None).iter().map(|&(_, end)| end).collect();
    assert_eq!(ends, [15, 30]);
}

/// A post 0.4 wide, so that only the crown of an arc stands near it, and
/// an arc whose chords stand 0.004 inside the area's true edge (the
/// offset's own join chords) and whose crown bows 0.009 more: convicted.
fn crowned() -> (Vec<Triangle>, Region, Vec<Point2>) {
    let part = cube(Point3::new(4.8, 4.0, 0.0), Point3::new(5.2, 6.0, 5.0)).facets.to_vec();
    let area = Region::new(vec![rect(1.0, 1.0, 9.0, 9.0), rect(3.8, 3.0, 6.2, 7.0)]).unwrap();
    (part, area, crown(4, 10.0, 0.85, 3.013, true))
}

fn level(f: &Finish, area: &Region, passes: &[Vec<Point2>], read: bool) -> (Vec<Vec<Seg>>, Option<String>) {
    ring_arcs(area, passes, (2.0, 5.0, 1000.0), |_| None, |fits, runs| if read { f.hold(area, passes, fits, runs, 2.0) } else { 0 })
}

fn arcs(run: &[Seg]) -> usize {
    run.iter().filter(|s| matches!(s, Seg::Arc { .. })).count()
}

/// The crossing law speaks first: two arcs that cross each other both go
/// back to chords, the convicted one among them, and nothing is left to
/// hold. The level is the one posted without the hold, note and all.
#[test]
fn an_arc_the_crossing_law_puts_back_is_not_held() {
    let ((part, area, low), foot) = (crowned(), footprint());
    let f = finish(&part, &foot, 0.0, 0.0);
    let alone = level(&f, &area, std::slice::from_ref(&low), true);
    assert_eq!(arcs(&alone.0[0]), 0, "convicted by itself: {alone:?}");
    let passes = [low, crown(4, 10.0, 0.85, 3.006, false)];
    let main = level(&f, &area, &passes, false);
    assert_eq!((arcs(&main.0[0]), arcs(&main.0[1])), (0, 0), "{main:?}");
    assert!(main.1.as_deref().is_some_and(|n| n.contains(" 0 could not be proved") && n.contains(" 2 would cross")), "{main:?}");
    assert_eq!(level(&f, &area, &passes, true), main);
}

/// A held arc's chords are read by the crossing law again: a vertex that
/// stood 0.004 off the arc reaches the arc of the ring beside it, which
/// goes back too. Each is counted once.
#[test]
fn the_chords_of_a_held_arc_answer_to_the_crossing_law() {
    let foot = footprint();
    let part = cube(Point3::new(4.5, 4.0, 0.0), Point3::new(4.7, 6.0, 5.0)).facets.to_vec();
    let area = Region::new(vec![rect(1.0, 1.0, 9.0, 9.0), rect(3.5, 3.0, 5.7, 7.0)]).unwrap();
    let f = finish(&part, &foot, 0.0, 0.0);
    let mut held = crown(5, 10.0, 0.8, 3.0195, true);
    // Off the arc along its own normal there, toward the ring beside it.
    let (n, tilt) = (held[3], (held[3].x - 5.0) / 10.0);
    let off = |d: f64| pt(n.x + d * tilt, n.y + d * (1.0 - tilt * tilt).sqrt());
    held[3] = off(0.004);
    let beside = |gap: f64| {
        let c = off(1.0 + gap);
        [-0.2f64, -0.2 / 3.0, 0.2 / 3.0, 0.2].map(|t| pt(c.x + (t - tilt).sin(), c.y - (t - tilt).cos())).to_vec()
    };
    for (gap, crossed) in [(0.0025, 1), (0.02, 0)] {
        let passes = [held.clone(), beside(gap)];
        let main = level(&f, &area, &passes, false);
        assert_eq!((arcs(&main.0[0]), arcs(&main.0[1]), &main.1), (1, 1, &None), "gap {gap}: {main:?}");
        let (runs, note) = level(&f, &area, &passes, true);
        assert_eq!((arcs(&runs[0]), arcs(&runs[1])), (0, 1 - crossed), "gap {gap}: {runs:?}");
        let says = format!("of 2 fitted arcs, 1 could not be proved inside the cutter-centre area, 0 would add a kink and {crossed} would cross");
        assert!(note.as_deref().is_some_and(|n| n.contains(&says)), "gap {gap}: {note:?}");
    }
}

/// A level the verifier cannot judge (a model with a hole in its wall)
/// keeps its arcs: only a conviction puts one back, and the check of the
/// posted program rules on that level.
#[test]
fn an_unjudged_level_keeps_its_arcs() {
    let foot = footprint();
    let open: Vec<Triangle> = post().into_iter().take(5).collect();
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.009);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    assert_eq!(put_back(&finish(&open, &foot, 0.0, 0.0), &area(0.0), &[pass], std::slice::from_ref(&run)), (vec![run], 0));
}

/// Only arcs that are posted are read: none of a shell level, and none of
/// the first pass where an engagement limit settles on its points.
#[test]
fn an_arc_that_is_not_posted_is_not_held() {
    let (part, foot) = (post(), footprint());
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.0125);
    let arc = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let line = vec![Seg::Line(pass[1..].to_vec())];
    let (passes, runs) = ([pass.clone(), pass], [arc.clone(), arc.clone()]);
    for (limit, shell, want) in [(0.0, false, [&line, &line]), (0.5, false, [&arc, &line]), (0.0, true, [&arc, &arc])] {
        let mut links = crate::links::Links::ROUGH3D;
        links.approach.tool_flute = 10.0;
        links.approach.max_engagement = limit;
        let p = Pocket3DParams {
            pass_start: Default::default(),
            links,
            tool_diameter: 2.0 * R,
            stepover: 1.0,
            stock_to_leave: 0.0,
            clearance_z: 10.0,
            top_z: 5.0,
            bottom_z: 0.0,
            stepdown: 1.0,
            feed: 1000.0,
            plunge_feed: 300.0,
            climb: true,
            strategy: PocketStrategy::Waterline,
            retract_z: None,
            entry: Entry3D::Plunge,
            helix_radius: 0.5,
            optimal_load: 0.3,
        };
        let (out, held) = put_back(&Finish::new(&part, &foot, &p, shell), &area(0.0), &passes, &runs);
        assert_eq!((out, held), (want.map(Clone::clone).to_vec(), want.iter().filter(|w| **w == &line).count()), "limit {limit} shell {shell}");
    }
}

/// A caller that states no tool (Multi-Axis Rough, Rotary Offset) gets no
/// verdict: the arc a square end would be convicted of stays.
#[test]
fn no_arc_is_held_for_a_tool_that_is_not_stated() {
    let (part, foot) = (post(), footprint());
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let mut f = finish(&part, &foot, 0.0, 0.0);
    f.tool.flute_len = crate::approach::Approach::DEFAULT.tool_flute;
    assert_eq!(put_back(&f, &area(0.0), &[pass], std::slice::from_ref(&run)), (vec![run], 0));
}

/// The arcs that are read: within the reach (0.02 mm) of an edge of the
/// area, on either side of it, and none beyond. An edge with one end
/// inside the circle and one outside meets it.
#[test]
fn an_arc_is_read_within_the_reach_of_an_edge() {
    assert_eq!(RING_ARC_REACH, 0.02);
    let area = Region::new(vec![rect(-10.0, -10.0, 10.0, 10.0)]).unwrap();
    let o = pt(0.0, 0.0);
    // Half a circle about the middle, over the top and over the bottom.
    let half = |r: f64, s: f64| [0.0f64, 0.25, 0.5, 0.75, 1.0].map(|t| (t * std::f64::consts::PI * s).sin_cos()).map(|(y, x)| pt(r * x, r * y));
    for s in [1.0, -1.0] {
        for (r, read) in [(10.0, true), (9.981, true), (9.979, false), (5.0, false), (14.0, true), (14.161, true), (14.163, false), (15.0, false)] {
            let run = half(r, s);
            assert_eq!(beside_edge(&area, run[0], &run[1..], o), read, "r {r} side {s}");
        }
    }
    // About a corner: each edge there runs from far inside to far outside.
    let (c, run) = (pt(10.0, 10.0), [pt(5.0, 10.0), pt(10.0 - 12.5f64.sqrt(), 10.0 - 12.5f64.sqrt()), pt(10.0, 5.0)]);
    assert!(beside_edge(&area, run[0], &run[1..], c));
    // Only the arc itself, not the rest of its circle: this one is short
    // and in the middle, and its circle runs through the area's side.
    let run = [-0.1f64, 0.0, 0.1].map(|t| pt(9.0 - 9.0 * t.cos(), 9.0 * t.sin()));
    assert!(!beside_edge(&area, run[0], &run[1..], pt(9.0, 0.0)));
    let run = run.map(|p| pt(p.y, p.x));
    assert!(!beside_edge(&area, run[0], &run[1..], pt(0.0, 9.0)), "nor across it");
    // Its start counts: this one leaves the area's side there.
    let run = [0.0f64, 0.5, 1.0].map(|t| pt(10.0 - 5.0 * t.sin(), 5.0 - 5.0 * t.cos()));
    assert!(beside_edge(&area, run[0], &run[1..], pt(10.0, 5.0)));
    // An arc that bows up to an edge its own vertices stand off.
    for (y, read) in [(9.0, true), (8.9, false)] {
        let run = [pt(-5.0, y), pt(5.0, y)];
        assert_eq!(beside_edge(&area, run[0], &run[1..], pt(0.0, y - 12.0)), read, "y {y}");
    }
}

/// The leave is read against the same bound: just under it an arc that
/// bows past the leave and the allowance is held, at it none is.
#[test]
fn a_leave_of_the_reach_holds_the_bow_by_itself() {
    let (part, foot) = (post(), footprint());
    for (leave, held) in [(0.019, 1), (0.02, 0)] {
        let (pass, c) = bow([4.5, 5.0, 5.5], 4.0 - R - leave, leave + 0.0125);
        let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
        assert_eq!(put_back(&finish(&part, &foot, leave, 0.0), &area(leave), &[pass], &[run]).1, held, "leave {leave}");
    }
}

#[path = "ring_arc_hold_bound_tests.rs"]
mod bounds; // the bounds of what is read
