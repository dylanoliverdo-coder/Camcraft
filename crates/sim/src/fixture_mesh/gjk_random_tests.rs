//! Random pairs of a tool and a target against a judge that shares no code
//! with the search (#9941). A "clear" with a point of the target in the tool,
//! or nearer than the margin, is wrong; a "hit" with a gap that a plane proves
//! is a hit in the air. The distance of the clearance read is judged the same
//! way: it may never be more than the true one.
//!
//! Provenance: our own test design (see `gjk_judge`).

use super::super::super::distance::gjk_distance_bounded;
use super::super::{separated, Boxed, SweptBand, Tri, UP};
use super::judge::{along, length, normal, Judge, Rng, P};

/// The margin of the fixture laws in the counted reviews of #9905, mm.
const MARGIN: f64 = 0.05;

/// How a pair is made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Free,
    /// A triangle square to the tool axis: a level face in 3+2 work.
    Square,
    /// A side of 1e-9 to 1e-2 mm.
    Thin,
    /// All corners on one line, or two in one place.
    Flat,
    Box,
    /// A point of the triangle is 1 mm or more in the tool.
    Overlap,
    /// The same, and the triangle is square to the axis.
    SquareOverlap,
    /// The tool leans 1e-12 to 1e-2.
    Upright,
}

const KINDS: [Kind; 8] = [Kind::Free, Kind::Square, Kind::Thin, Kind::Flat, Kind::Box, Kind::Overlap, Kind::SquareOverlap, Kind::Upright];

/// The size of all lengths of a pair.
const SIZES: [f64; 5] = [1.0, 1.0, 1.0, 1e-3, 1e4];

struct Pair {
    band: SweptBand,
    corners: Vec<P>,
    size: f64,
}

fn pair(kind: Kind, size: f64, rng: &mut Rng) -> Pair {
    let a = if kind == Kind::Upright {
        let lean = 10f64.powf(rng.within(-12.0, -2.0));
        let turn = rng.within(0.0, std::f64::consts::TAU);
        [lean.sin() * turn.cos(), lean.sin() * turn.sin(), lean.cos()]
    } else {
        rng.direction()
    };
    let l = length(a);
    let a = a.map(|c| c / l);
    let r = if rng.unit() < 0.5 { 8.0 } else { 31.5 };
    let (lo, hi) = (0.0, 40.0);
    let p0 = rng.point(40.0);
    // No sweep, a short one, a long one, one along the axis.
    let p1 = match (rng.unit() * 6.0) as u32 {
        0..=2 => p0,
        3 => along(p0, rng.direction(), 10f64.powf(rng.within(-9.0, 0.0))),
        4 => along(p0, rng.direction(), rng.within(1.0, 60.0)),
        _ => along(p0, a, rng.within(-30.0, 30.0)),
    };
    let start = along(p0, along(p1, p0, -1.0), rng.unit());
    // A place in the tool, 1 mm or more from each side of it.
    let e = normal(a, rng.direction());
    let e = e.map(|c| c / length(e).max(1e-9));
    let f = normal(a, e);
    let inside = along(along(start, a, rng.within(lo + 1.0, hi - 1.0)), e, rng.within(0.0, r - 1.0));
    let level = |at: P, rng: &mut Rng| -> P {
        let (x, y) = (rng.within(-60.0, 60.0), rng.within(-60.0, 60.0));
        along(along(at, e, x), f, y)
    };
    let corners: Vec<P> = match kind {
        Kind::Free | Kind::Upright => (0..3).map(|_| rng.point(70.0)).collect(),
        Kind::Square => {
            let end = if rng.unit() < 0.5 { lo - rng.within(-1.0, 6.0) } else { hi + rng.within(-1.0, 6.0) };
            let at = along(start, a, end);
            (0..3).map(|_| level(at, rng)).collect()
        }
        Kind::Thin => {
            let (x, y) = (rng.point(70.0), rng.point(70.0));
            let z = along(y, rng.direction(), 10f64.powf(rng.within(-9.0, -2.0)));
            vec![x, y, z]
        }
        Kind::Flat => {
            let (x, d) = (rng.point(70.0), rng.point(60.0));
            let t = if rng.unit() < 0.3 { 1.0 } else { rng.within(-1.0, 2.0) };
            vec![x, along(x, d, 1.0), along(x, d, t)]
        }
        Kind::Box => {
            let (x, d) = (rng.point(70.0), [0; 3].map(|_| rng.within(0.0, 50.0)));
            (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { x[k] + d[k] } else { x[k] })).collect()
        }
        Kind::Overlap | Kind::SquareOverlap => {
            let (x, y) = if kind == Kind::Overlap { (rng.point(70.0), rng.point(70.0)) } else { (level(inside, rng), level(inside, rng)) };
            // `inside` is the point with the weights 1/s and the rest.
            let (u, v) = (rng.within(0.05, 0.45), rng.within(0.05, 0.45));
            let w = 1.0 - u - v;
            vec![x, y, [0, 1, 2].map(|k| (inside[k] - u * x[k] - v * y[k]) / w)]
        }
    };
    let big = |p: P| p.map(|c| c * size);
    Pair {
        band: SweptBand { p0: big(p0), p1: big(p1), a, lo: lo * size, hi: hi * size, r: r * size },
        corners: corners.into_iter().map(big).collect(),
        size,
    }
}

/// What the search said that the judge can prove wrong.
#[derive(Debug, Default)]
struct Tally {
    clear: usize,
    /// "Clear" with a point of the target in the tool, and the deepest, mm.
    in_steel: usize,
    deepest: f64,
    /// "Clear" with a point of the target nearer than the margin.
    too_near: usize,
    /// "Hit" with a gap that a plane proves, and the largest, mm.
    in_air: usize,
    widest: f64,
    /// A distance that is more than that of a real point, and by how much.
    too_far: usize,
    by: f64,
}

fn compare(kind: Kind, pairs: usize, seed: u64) -> Tally {
    let mut rng = Rng(seed);
    let mut out = Tally::default();
    for i in 0..pairs {
        let Pair { band, corners, size } = pair(kind, SIZES[i % SIZES.len()], &mut rng);
        let margin = MARGIN * size;
        let (said, far) = if kind == Kind::Box {
            let b = Boxed { lo: corners[0], hi: corners[7] };
            (separated(&band, &b, margin), gjk_distance_bounded(&band, &b, f64::INFINITY))
        } else {
            let t = Tri([corners[0], corners[1], corners[2]]);
            (separated(&band, &t, margin), gjk_distance_bounded(&band, &t, f64::INFINITY))
        };
        let judge = Judge { p0: band.p0, p1: band.p1, a: band.a, lo: band.lo, hi: band.hi, r: band.r, corners: &corners };
        // Rounding of the judge itself.
        let slack = 1e-9 * size;
        let gap = judge.apart(&mut rng, 120);
        out.clear += usize::from(said);
        if !said && gap > margin + slack {
            out.in_air += 1;
            out.widest = out.widest.max(gap / size);
        }
        let short = if far > gap + slack || said && gap <= margin + slack { judge.apart(&mut rng, 4000).max(gap) } else { gap };
        if far > short + slack || said && short <= margin {
            let near = judge.near(&mut rng, 4000);
            if said && near < 0.0 {
                out.in_steel += 1;
                out.deepest = out.deepest.max(-near / size);
            }
            out.too_near += usize::from(said && near < margin - slack);
            if far > near.max(0.0) + slack {
                out.too_far += 1;
                out.by = out.by.max((far - near.max(0.0)) / size);
            }
        }
    }
    out
}

fn judged(pairs: usize) {
    let kinds: Vec<(usize, Kind)> = KINDS.into_iter().enumerate().collect();
    let all: Vec<(Kind, Tally)> = std::thread::scope(|scope| {
        let runs: Vec<_> = kinds
            .chunks(2)
            .map(|two| scope.spawn(move || two.iter().map(|&(i, kind)| (kind, compare(kind, pairs, 0x9941_0000_0001 + i as u64))).collect::<Vec<_>>()))
            .collect();
        runs.into_iter().flat_map(|run| run.join().expect("the comparison ran")).collect()
    });
    let lines: Vec<String> = all.iter().map(|(kind, t)| format!("{kind:?}: {t:?}")).collect();
    println!("{}", lines.join("\n"));
    let wrong = all.iter().filter(|(_, t)| t.in_steel + t.too_near + t.in_air + t.too_far > 0).count();
    assert!(wrong == 0, "the judge proves answers of {wrong} kinds wrong:\n{}", lines.join("\n"));
}

#[test]
fn random_pairs_are_answered_as_the_judge_proves() {
    judged(1_000);
}

#[test]
#[ignore = "heavy lane: 1,200,000 pairs against the judge, minutes in release"]
fn a_million_random_pairs_are_answered_as_the_judge_proves() {
    judged(150_000);
}

#[test]
fn the_judge_reads_a_known_gap_and_a_known_depth() {
    let corners = [[-5.0, -5.0, -2.0], [5.0, -5.0, -2.0], [0.0, 5.0, -2.0]];
    let mut j = Judge { p0: [0.0; 3], p1: [0.0; 3], a: UP, lo: 0.0, hi: 40.0, r: 8.0, corners: &corners };
    let mut rng = Rng(7);
    assert!((j.apart(&mut rng, 200) - 2.0).abs() < 1e-9 && (j.near(&mut rng, 400) - 2.0).abs() < 1e-9);
    (j.p0, j.p1) = ([0.0, 0.0, -5.0], [1.0, 0.0, -5.0]);
    assert!(j.apart(&mut rng, 200) < 0.0 && (j.near(&mut rng, 400) + 3.0).abs() < 1e-6);
}
