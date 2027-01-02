//! Issue #9355: the microlift plan's crossing check reads only the chord
//! pairs that can decide a piece, is held to a counted budget (`budget`,
//! law 4) and can be cancelled. The fixture is the issue's: a 24-sided
//! boss of R5 in a square stock 2.4 mm wider a side, a 3 mm tool at 15 %
//! load - one of its four corner areas was planned for a minute.
//! Gate map: covers motion::machining2d::adaptive (budget, guard, lift,
//! lift_coarse). Provenance: our own regressions; no vendor material.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::budget::{PAIRS_MAX, Work};
use super::guard::{TOUCH, crossed, crosses, crossing_pairs, proper};
use super::lift::{LiftSpec, lift};
use super::lift_coarse::coarsen;
use super::lift_split::Piece;
use super::*;
use crate::geo2d::Loop;
use crate::machining2d::pocket_hsm::components;

/// The area to clear as the app hands it on: the stock's outline ...
const STOCK: &[(f64, f64)] = &[(7.4, 6.9375), (7.4, 7.4), (-6.9375, 7.4), (-7.4, 7.4), (-7.4, 6.9375), (-7.4, -7.4), (-6.9375, -7.4), (7.4, -7.4)];

/// ... and the boss, with the points the section's facets add.
#[rustfmt::skip]
const BOSS: &[(f64, f64)] = &[
    (0.0, -5.0), (-1.148509, -4.848796), (-1.294095, -4.829629), (-2.364335, -4.386321), (-2.5, -4.330127), (-3.419036, -3.624926),
    (-3.535534, -3.535534), (-4.330127, -2.500001), (-4.330127, -2.5), (-4.773435, -1.42976), (-4.829629, -1.294095), (-4.980833, -0.145586),
    (-5.0, 0.0), (-4.848796, 1.148509), (-4.829629, 1.294095), (-4.386321, 2.364335), (-4.330127, 2.5), (-3.624926, 3.419036),
    (-3.535534, 3.535534), (-2.500001, 4.330127), (-2.5, 4.330127), (-1.294096, 4.829629), (-1.294095, 4.829629), (-1e-06, 5.0),
    (0.0, 5.0), (1.148509, 4.848796), (1.294095, 4.829629), (2.364335, 4.386321), (2.5, 4.330127), (3.419036, 3.624926),
    (3.535534, 3.535534), (4.330127, 2.500001), (4.330127, 2.5), (4.829629, 1.294096), (4.829629, 1.294095), (5.0, 1e-06),
    (5.0, 0.0), (4.829629, -1.294094), (4.829629, -1.294095), (4.330127, -2.499999), (4.330127, -2.5), (4.240735, -2.616498),
    (3.624926, -3.419036), (3.535534, -3.535534), (3.419036, -3.624926), (2.500001, -4.330127), (2.5, -4.330127), (1.294096, -4.829629),
    (1.294095, -4.829629), (1e-06, -5.0),
];

/// Sides of a control boss, and its walks' points and length (um) on `main`.
const CONTROLS: &[(u32, (usize, i64))] = &[(12, (2000, 40_345)), (15, (3021, 184_523)), (16, (12_871, 933_441)), (60, (1437, 33_041))];

fn region(loops: &[&[(f64, f64)]]) -> Region {
    let l = loops.iter().map(|l| Loop::new(l.iter().map(|&(x, y)| Point2::new(x, y)).collect())).collect::<Result<Vec<_>, _>>();
    let Ok(l) = l else { panic!("loops") };
    let Ok(r) = Region::new(l) else { panic!("region") };
    r
}

/// The four corner areas the tool's center reaches, as `pocket_hsm` plans
/// them.
fn corners() -> Vec<(Region, Region, AdaptiveSpec)> {
    areas(&region(&[STOCK, BOSS]), 0.15)
}

fn areas(part: &Region, load: f64) -> Vec<(Region, Region, AdaptiveSpec)> {
    let r = 1.5;
    let Ok(center) = part.offset(-r) else { panic!("center") };
    let Ok(comps) = components(&center) else { panic!("pieces") };
    comps
        .into_iter()
        .map(|c| {
            let (Some(seed), Ok(reach)) = (crate::entry::dive_room(&c, 0.0), c.offset(r)) else { panic!("room") };
            let s = AdaptiveSpec { r, load, tol: 0.05, climb: true, seed, start: seed, bore: r, helix_r: 0.0, smooth: 0.75 };
            (c, reach, s)
        })
        .collect()
}

/// The marks the pairs of [`crossing_pairs`] give: what the plan was
/// decided on before issue #9355.
fn marks(walks: &[Vec<Point2>], m: usize, own: impl Fn(usize) -> usize) -> Vec<bool> {
    let mut hit = vec![false; m];
    for (a, b) in crossing_pairs(walks) {
        for (x, y) in [(a, b), (b, a)] {
            if x < m && y != own(x) {
                hit[x] = true;
            }
        }
    }
    hit
}

/// xorshift64*, 0..1.
fn dice(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The marks read pair by pair are the marks of the whole pair list:
/// scattered walks, walks that ride one wall microns apart (collinear
/// chords, shared vertices), a walk crossing itself, a non-finite point.
#[test]
fn the_marks_are_those_of_the_whole_pair_list() {
    let mut rnd = dice(0x9355_4f6c_dd1d_2545);
    let (mut set, mut clear) = (0, 0);
    for round in 0..600 {
        let m = 1 + (rnd() * 6.0) as usize;
        let rest = m + (rnd() * 4.0) as usize;
        let riding = round % 2 == 0;
        let mut walks: Vec<Vec<Point2>> = (0..m + rest)
            .map(|w| {
                let (x0, n) = (rnd() * 8.0, 2 + (rnd() * 6.0) as usize);
                (0..n.max(if w == 0 || w == m { 4 } else { 2 }))
                    .map(|k| {
                        if riding {
                            let step = [0.0, 1e-12, 1e-6, 2.5e-3][(rnd() * 4.0) as usize];
                            Point2::new(k as f64, 0.1 * k as f64 + (w % 3) as f64 * step)
                        } else {
                            Point2::new(x0 + rnd() * 1.5, rnd() * 10.0)
                        }
                    })
                    .collect()
            })
            .collect();
        if round % 50 == 7 {
            walks[0][3].x = f64::NAN;
        }
        if round % 50 == 8 {
            walks[m][3].y = f64::INFINITY;
        }
        let work = Work::default();
        let Ok(Some(got)) = crossed(&walks, m, |x| m + x, &work) else { panic!("round {round}: read") };
        assert_eq!(got, marks(&walks, m, |x| m + x), "round {round}");
        set += got.iter().filter(|&&h| h).count();
        clear += got.iter().filter(|&&h| !h).count();
    }
    assert!(set > 300 && clear > 300, "both answers are exercised: {set} marked, {clear} not");
}

/// The crossing law as it was read before the signs came first: each end
/// by its side of the other chord, a [`TOUCH`] of an end point reading 0.
fn by_sides(a: Point2, b: Point2, c: Point2, d: Point2) -> bool {
    let side = |a: Point2, b: Point2, p: Point2| -> i8 {
        if [a, b].iter().any(|q| (p.x - q.x).hypot(p.y - q.y) <= TOUCH) {
            return 0;
        }
        let o = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        i8::from(o > 0.0) - i8::from(o < 0.0)
    };
    side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0
}

/// Reading the signs first changes no answer, on the knife edge too (ends
/// a rounding apart, nearly collinear chords).
#[test]
fn the_crossing_law_answers_as_it_did() {
    let mut rnd = dice(0x1048_9355_1b87_3593);
    let (mut yes, mut touched) = (0, 0);
    for _ in 0..200_000 {
        let mut near = |q: Point2| {
            let m = [0.0, 1e-15, 1e-12, 9e-10, 2e-9, 1e-6][(rnd() * 6.0) as usize];
            Point2::new(q.x + (rnd() - 0.5) * m, q.y + (rnd() - 0.5) * m)
        };
        let (a, b) = (near(Point2::new(0.1, 0.2)), near(Point2::new(3.1, 1.7)));
        let c = near([a, b, Point2::new(1.6, 0.95), Point2::new(1.0, 2.0)][(a.x.to_bits() % 4) as usize]);
        let d = near([b, a, Point2::new(1.6, 0.95), Point2::new(2.0, -1.0)][(b.y.to_bits() % 4) as usize]);
        let want = by_sides(a, b, c, d);
        assert_eq!(crosses(a, b, c, d), want, "{a:?} {b:?} {c:?} {d:?}");
        yes += usize::from(want);
        touched += usize::from(!want && proper(a, b, c, d));
    }
    assert!(yes > 1000 && touched > 1000, "crossings {yes}, touches {touched}");
}

/// `n` pieces that ride one wall a micron apart, each wavering across its
/// neighbours: every one of them crosses every other near it.
fn riders(n: usize) -> Vec<Piece> {
    let mut rnd = dice(0x2545_f491_9355_dd1d);
    (0..n)
        .map(|k| {
            let pts = (0..=100).map(|i| Point2::new(0.1 * f64::from(i), 1e-6 * k as f64 + 4e-3 * rnd())).collect();
            Piece { pts, lead: Vec::new(), tail: Vec::new(), fine: None }
        })
        .collect()
}

/// The pieces of a long grown walk ride the same walls: the pairs of
/// their chords grow with the square of their number, and so did the
/// check (753 million pairs, 113 million crossings listed, on the area
/// below). It reads a few pairs a piece now.
#[test]
fn pieces_that_ride_one_wall_are_decided_on_few_pairs() {
    let n = 600;
    let mut pieces = riders(n);
    let work = Work::default();
    assert_eq!(coarsen(&mut pieces, &[], &work), Ok(true));
    assert!(pieces.iter().all(|p| p.fine.is_none()), "each crosses its neighbours: all keep their own chords");
    let read = work.pairs();
    eprintln!("{n} riders: {read} pairs read");
    assert!(read > 0 && read < 200 * n as u64, "{read} pairs read for {n} pieces");
}

/// Past the budget the check says so and decides nothing, and it stops at
/// a set cancel flag.
#[test]
fn the_check_stops_at_its_budget_and_at_a_cancel() {
    let mut pieces = riders(40);
    let work = Work::with_pairs(10);
    assert_eq!(coarsen(&mut pieces, &[], &work), Ok(false));
    assert!(work.pairs() < 10_000, "it stops there: {}", work.pairs());
    assert!(work.over_pairs().is_some_and(|w| w.starts_with("is refused: ") && w.contains("planning budget") && w.contains("more than 10 pairs")));
    assert!(pieces.iter().all(|p| p.fine.is_none()));
    let within = Work::default();
    assert!(within.add_pairs(PAIRS_MAX) && within.over_pairs().is_none(), "the limit itself is within");
    assert!(!within.add_pairs(1) && within.over_pairs().is_some());
    let _s = crate::cancel::Scope::install(Arc::new(AtomicBool::new(true)));
    assert_eq!(coarsen(&mut pieces, &[], &Work::default()), Err(GenError::Cancelled));
}

/// Only a piece that crosses keeps its fine chords: one clear of the
/// others takes its longer ones, also where the others all cross.
#[test]
fn a_piece_clear_of_the_crossing_ones_still_takes_longer_chords() {
    let mut pieces = riders(20);
    let arc = (0..=60).map(|i| 0.01 * f64::from(i)).map(|a| Point2::new(50.0 + 5.0 * a.cos(), 5.0 * a.sin())).collect();
    pieces.push(Piece { pts: arc, lead: Vec::new(), tail: Vec::new(), fine: None });
    // A long chord over a bend crosses its own fine walk, which is no
    // crossing: in the second round that walk has another place in the list.
    let bend = (0..=400).map(|i| 0.02 * f64::from(i)).map(|t| Point2::new(70.0 + t, (t + 0.3).sin())).collect();
    pieces.push(Piece { pts: bend, lead: Vec::new(), tail: Vec::new(), fine: None });
    assert_eq!(coarsen(&mut pieces, &[], &Work::default()), Ok(true));
    assert!(pieces[..20].iter().all(|p| p.fine.is_none()), "each of these crosses its neighbours");
    assert!(pieces[20].fine.is_some(), "the arc crosses nothing");
    assert!(pieces[21].fine.is_some(), "the bend crosses only its own fine walk");
}

/// A dense grid cell can hold every chord, so the check asks for a cancel
/// at each chord it reads, not at each cell.
#[test]
fn the_check_asks_for_a_cancel_at_every_chord() {
    // Side by side, nothing crosses: every chord is read to its end.
    let walks: Vec<Vec<Point2>> = (0..40).map(|w| (0..=20).map(|i| Point2::new(f64::from(i), 1e-3 * f64::from(w))).collect()).collect();
    let before = crate::cancel::inner_points_reached();
    let Ok(Some(hit)) = crossed(&walks, 40, |_| usize::MAX, &Work::default()) else { panic!("read") };
    assert!(!hit.contains(&true));
    let points = crate::cancel::inner_points_reached().wrapping_sub(before);
    assert!(points >= 800, "{points} cancel points at 800 chords");
}

/// The schedule of the pieces has its own cancel point: two cuts with air
/// between them, too few points to thin, so the crossing check reads none.
#[test]
fn a_cancel_ends_the_schedule_of_the_pieces() {
    let block = region(&[&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]]);
    let center = region(&[&[(5.0, 5.0), (55.0, 5.0), (55.0, 35.0), (5.0, 35.0)]]);
    let Ok(mut ras) = Raster::from_region(&block, 0.1, 5.0) else { panic!("raster") };
    let rim = crate::quality::rim_for(10.0, 0.1);
    ras.walk(&[Point2::new(5.0, 20.0), Point2::new(55.0, 20.0)], 5.0, rim, 0.5);
    let walk: Vec<Point2> = [(10.0, 20.0), (10.0, 24.0), (10.0, 20.0), (45.0, 20.0), (45.0, 24.0), (45.0, 20.0)].iter().map(|&(x, y)| Point2::new(x, y)).collect();
    let s = LiftSpec { r: 5.0, rim, step: 0.5, bite: crate::load::deg_at_rim(0.005, 10.0, rim), bound: 180.0, laps: (5, 5), orbit: (Point2::new(0.0, 0.0), 0.0) };
    let Ok(Some(l)) = lift(&walk, &ras, &center, &s, &Work::default()) else { panic!("lifted") };
    assert!(l.passes.len() > 1, "{} pieces", l.passes.len());
    let _s = crate::cancel::Scope::install(Arc::new(AtomicBool::new(true)));
    assert!(matches!(lift(&walk, &ras, &center, &s, &Work::default()), Err(GenError::Cancelled)));
}

/// The issue's own area: grown whole, planned and not refused, its
/// check at a hundredth of the budget at most (0.2 million pairs measured).
/// Before, this one plan spent most of a minute in the check in release.
#[test]
fn the_24_sided_boss_is_planned_far_inside_the_crossing_budget() {
    let all = corners();
    assert_eq!(all.len(), 4, "one area a corner");
    let (center, reach, s) = &all[0];
    let Ok(pl) = plan_within(reach, center, s, Work::with_pairs(PAIRS_MAX / 100)) else { panic!("plan") };
    assert!(pl.refused.is_none(), "{:?}", pl.refused);
    assert!(!pl.passes.is_empty() && pl.passes.iter().flatten().all(|p| p.x.is_finite() && p.y.is_finite()));
}

/// Past the budget the plan is refused by name with no passes, so the
/// Offset rings take the area (a higher load:
/// the same corner in fewer revolutions).
#[test]
fn a_plan_past_the_crossing_budget_is_refused_by_name() {
    let all = corners();
    let (center, reach, s) = &all[0];
    let s = AdaptiveSpec { load: 0.25, ..*s };
    let Ok(pl) = plan_within(reach, center, &s, Work::with_pairs(10)) else { panic!("plan") };
    assert!(pl.refused.as_ref().is_some_and(|w| w.contains("checking its cuts for crossings") && w.contains("planning budget")), "{:?}", pl.refused);
    assert!(pl.passes.is_empty() && pl.joins.is_empty(), "a refused plan has no passes");
    let Ok(pl) = plan(reach, center, &s) else { panic!("plan") };
    assert!(pl.refused.is_none() && !pl.passes.is_empty(), "within the real budget it is planned: {:?}", pl.refused);
}

/// Controls: bosses of 12, 15, 16 and 60 sides in the same stock, at a load
/// that plans in moments. The walks are those `main` gave before issue #9355
/// (points, and the length in micrometres, of the first corner area).
#[test]
fn bosses_of_other_side_counts_keep_their_walks() {
    for (sides, want) in CONTROLS {
        let boss: Vec<(f64, f64)> = (0..*sides).rev().map(|k| (std::f64::consts::TAU * f64::from(k) / f64::from(*sides)).sin_cos()).map(|(y, x)| (5.0 * x, 5.0 * y)).collect();
        let (mut points, mut length) = (0, 0.0);
        for (center, reach, s) in areas(&region(&[STOCK, &boss]), 0.33).iter().take(1) {
            let Ok(pl) = plan(reach, center, s) else { panic!("plan") };
            assert!(pl.refused.is_none(), "{sides} sides: {:?}", pl.refused);
            points += pl.passes.iter().map(Vec::len).sum::<usize>();
            length += pl.passes.iter().flat_map(|p| p.windows(2)).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum::<f64>();
        }
        let got = (points, (length * 1e3).round() as i64);
        assert_eq!(got, *want, "{sides} sides");
    }
}
