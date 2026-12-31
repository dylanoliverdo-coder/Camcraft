//! #10191: a wall of a hole that leans more than `WALL_LEAN`: a neck, a cone,
//! a chamfer, a countersink and the point of a blind hole. The named rows, and
//! random jobs against a judge that paints the metal on a grid and floods it
//! into lumps: it has no line, no piece and no code of the check.

use super::*;

/// 45 degrees and 118 degrees: how much a cone gets wider in each mm.
const HALF: f64 = 1.0;
const TIP: f64 = 1.0 / POINT;

/// An upper ear at D1 from 20 to 12, and `lower` under it.
fn under(lower: &[(f64, f64)]) -> Vec<(f64, f64)> {
    [&[(D1, 20.0), (D1, 12.0), GAP], lower].concat()
}

#[test]
fn a_neck_with_no_thread_is_held_at_each_lean() {
    for per_mm in [0.15, 0.2, 0.258, 0.31, 0.58, HALF, TIP, 4.0] {
        for off in [0.0, -0.05, 0.015, 0.05] {
            let (neck, wide) = (D1 + off, D1 + off + 5.0 * per_mm);
            let shapes = [
                ("at the foot", vec![(wide, 5.0), (neck, 0.0)]),
                ("at the mouth", vec![(neck, 5.0), (wide, 0.0)]),
                ("in the middle", vec![(wide, 10.0), (neck, 5.0), (wide, 0.0)]),
            ];
            for (where_, lower) in shapes {
                assert!(bare(&under(&lower), 12.0), "{per_mm} in each mm, the neck {where_} at {off:+}");
                // The thread goes through it, and the neck is at the D1 of it.
                if off.abs() < 0.02 {
                    assert!(!bare(&under(&lower), -3.0), "{per_mm} in each mm, the neck {where_} at {off:+}, with a thread");
                }
            }
        }
        // The neck has the size of the drill.
        assert!(!bare(&under(&[(DRILL + 5.0 * per_mm, 5.0), (DRILL, 0.0)]), 12.0), "{per_mm} in each mm");
    }
}

#[test]
fn a_chamfer_of_the_threaded_hole_is_free_at_each_lean() {
    for per_mm in [0.258, 0.58, HALF, TIP, 4.0] {
        let high = 0.8 / per_mm;
        let both = [(D1 + 0.8, 20.0), (D1, 20.0 - high), (D1, 8.0 + high), (D1 + 0.8, 8.0)];
        // A thread mill whose thread is the straight part only, and a tap.
        for thread in [[8.0 + high, 20.0 - high], [8.0, 20.0], [8.0, f64::INFINITY]] {
            let facets = turned(&both);
            let drill = DrillCut { r: DRILL, reach: REACH, tip: -3.0, cot: 0.0, tol: TOL };
            assert!(!unthreaded_wall(&[&facets], [0.0, 0.0], &[ThreadWall { thread, ..WALL }], drill), "{per_mm} in each mm, {thread:?}");
        }
        // The thread stops over a relief that opens, and over one that closes.
        let relief = |r: f64| [(D1, 20.0), (D1, 10.0), (r, 10.0 - (r - D1).abs() / per_mm), (r, 2.0)];
        assert!(!bare(&relief(4.0), 11.0), "{per_mm} in each mm, a relief");
        assert!(bare(&relief(D1 - 0.06), 11.0), "{per_mm} in each mm, the hole gets narrower");
    }
}

#[test]
fn a_short_thread_in_two_chamfered_ears_is_a_thread_of_each() {
    // Two plates of 1 mm. Only 0.4 mm of each hole is straight, and each has
    // its own milled thread in the straight part.
    let plate = |top: f64| [(D1 + 0.3, top), (D1, top - 0.3), (D1, top - 0.7), (D1 + 0.3, top - 1.0)];
    let facets = turned(&[&plate(20.0)[..], &[GAP], &plate(17.0)[..]].concat());
    let drill = DrillCut { r: DRILL, reach: REACH, tip: -3.0, cot: 0.0, tol: TOL };
    let ask = |threads: &[ThreadWall]| unthreaded_wall(&[&facets], [0.0, 0.0], threads, drill);
    let (upper, lower) = (ThreadWall { thread: [19.3, 19.7], ..WALL }, ThreadWall { thread: [16.3, 16.7], ..WALL });
    assert!(!ask(&[upper, lower]) && ask(&[upper]) && ask(&[lower]));
    // One tap through the two: its floor is the end of the straight wall of
    // the lower plate, over the chamfer. A tap that stops higher is too short.
    let tap = |low: f64| ThreadWall { thread: [low, f64::INFINITY], ..WALL };
    assert!(!ask(&[tap(16.3)]) && ask(&[tap(16.4)]));
}

#[test]
fn the_point_of_a_blind_hole_is_no_neck() {
    // The hole ends in a cone of 118 degrees, and the thread ends over it.
    let blind = [(D1, 20.0), (D1, 6.0), (0.001, 6.0 - POINT * D1)];
    let apex = 6.0 - POINT * D1;
    assert!(!held(&[&blind], 9.0, apex, POINT), "the point is at the drawn point");
    assert!(!held(&[&blind], 9.0, apex + 1.0, POINT), "the drill stops over it");
    assert!(held(&[&blind], 9.0, apex - 0.2, POINT), "it cuts the drawn cone");
    // A drawn point of 140 degrees: the drill goes into the middle of it only.
    // The reduced drill cuts that too, and its verdict stands.
    let flat = [(D1, 20.0), (D1, 6.0), (0.001, 6.0 - 0.364 * D1)];
    assert!(!held(&[&flat], 9.0, 6.0 - 0.364 * D1 - 0.05, POINT), "not in the ring");
}

#[test]
fn an_oblique_hole_that_meets_the_threaded_one_is_part_of_it() {
    // The rim of an oblique hole rises 45 degrees from the wall at D1. The wall
    // goes past it on the other side: no end of the two lines is one point.
    let p = |r: f64, a: f64, z: f64| Point3::new(r * a.cos(), r * a.sin(), z);
    let mut facets = turned(&[(D1, 20.0), (D1, 0.0)]);
    facets.push(Triangle::new(p(D1, 0.0, 5.0), p(D1, 0.05, 5.0), p(D1 + 6.0, 0.0, 11.0)));
    let drill = DrillCut { r: DRILL, reach: REACH, tip: -3.0, cot: 0.0, tol: TOL };
    let thread = ThreadWall { thread: [10.0, f64::INFINITY], ..WALL };
    assert!(!unthreaded_wall(&[&facets], [0.0, 0.0], &[thread], drill), "under the end of the thread");
}

// ---- Random jobs -----------------------------------------------------------

/// A drawn job: the ears (rows of (r, z) from the mouth down), the thread, and
/// the drill.
struct Job {
    ears: Vec<Vec<(f64, f64)>>,
    thread: [f64; 2],
    tip: f64,
    cot: f64,
    /// Its kind, for the count of the jobs that are newly held.
    kind: &'static str,
}

/// The size of a cell of the picture, mm: in r, and in z.
const CELL: [f64; 2] = [0.005, 0.01];

/// The drawn radius of an ear at `z`; `None` outside it.
fn radius(ear: &[(f64, f64)], z: f64) -> Option<f64> {
    ear.windows(2).find(|w| z < w[0].1 && z >= w[1].1).map(|w| w[1].0 + (w[0].0 - w[1].0) * (z - w[1].1) / (w[0].1 - w[1].1))
}

/// What the picture says: whether the drill, `grow` mm smaller, cuts metal
/// that no thread answers for.
fn painted(job: &Job, grow: f64) -> bool {
    let (rows, cols) = ((23.0 / CELL[1]) as usize, (0.2 / CELL[0]) as usize);
    let mid = |c: usize| DRILL - TOL - grow - (c as f64 + 0.5) * CELL[0];
    let height = |k: usize| 21.0 - (k as f64 + 0.5) * CELL[1];
    // Metal inside the drill, and the part of it over the point of the drill.
    let is_metal = |k: usize, c: usize| job.ears.iter().any(|e| radius(e, height(k)).is_some_and(|wall| mid(c) > wall));
    let is_cut = |r: f64, z: f64| z - job.cot * (r + TOL + grow) > job.tip + TOL + grow;
    let mut seen = vec![false; rows * cols];
    let mut lumps: Vec<Vec<(f64, f64)>> = Vec::new();
    for start in 0..rows * cols {
        if seen[start] || !is_metal(start / cols, start % cols) {
            continue;
        }
        let (mut lump, mut todo) = (Vec::new(), vec![start]);
        seen[start] = true;
        while let Some(at) = todo.pop() {
            let (k, c) = (at / cols, at % cols);
            lump.push((mid(c), height(k)));
            let near = [(k.wrapping_sub(1), c), (k + 1, c), (k, c.wrapping_sub(1)), (k, c + 1)];
            for (k, c) in near.into_iter().filter(|(k, c)| *k < rows && *c < cols) {
                if !seen[k * cols + c] && is_metal(k, c) {
                    seen[k * cols + c] = true;
                    todo.push(k * cols + c);
                }
            }
        }
        lumps.push(lump);
    }
    let threaded = |z: f64| z > job.thread[0] && z < job.thread[1];
    lumps.iter().any(|lump| {
        // The innermost metal of it is at D1, also under the drill, and the
        // thread is in the cut. Metal inside D1 is cut in the height of the
        // thread only.
        let ends = lump.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], c| [lo.min(c.1 - 2.0 * CELL[1]), hi.max(c.1 + 2.0 * CELL[1])]);
        let inner = job.ears.iter().flatten().filter(|(_, z)| *z > ends[0] && *z < ends[1]).map(|p| p.0).fold(f64::INFINITY, f64::min);
        let cut: Vec<_> = lump.iter().filter(|(r, z)| is_cut(*r, *z)).collect();
        let narrow = cut.iter().any(|(r, z)| *r < D1 - 0.02 - grow && !threaded(*z));
        !cut.is_empty() && (inner > D1 + 0.02 || narrow || !cut.iter().any(|(_, z)| threaded(*z)))
    })
}

fn roll(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

/// A threaded hole of one of the usual kinds, with a lower ear in half of the
/// jobs: a cone, two cones, or a straight wall with a chamfer. The thread goes
/// 2 mm or more into the straight wall of the first ear.
fn random_job(seed: u64) -> Job {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..8 {
        roll(&mut state);
    }
    let mut next = |lo: f64, hi: f64| lo + (hi - lo) * roll(&mut state);
    let lean = next(0.03, 0.97);
    let per_mm = lean / (1.0 - lean * lean).sqrt();
    let size = next(0.3, 1.5);
    let foot = next(8.0, 13.0);
    let (kind, mouth) = match next(0.0, 5.0) as usize {
        0 => ("plain", vec![(D1, 20.0)]),
        1 => ("counterbore", vec![(6.0, 20.0), (6.0, 18.0), (D1, 18.0)]),
        2 => ("chamfer", vec![(D1 + size, 20.0), (D1, 20.0 - (size / per_mm).min(3.0))]),
        3 => ("countersink", vec![(D1 + 3.0, 20.0), (D1, 17.0)]),
        _ => ("chamfer in a counterbore", vec![(6.0, 20.0), (6.0, 18.5), (D1 + 0.5, 18.5), (D1, 18.0)]),
    };
    let mut ear = mouth;
    let low = next(foot, 14.5);
    let (mut tip, mut cot) = (-4.0, 0.0);
    let mut ears = Vec::new();
    if next(0.0, 1.0) < 0.3 {
        // A blind hole with the point of the drill, which stops at it or over it.
        ear.extend([(D1, foot), (0.001, foot - POINT * D1)]);
        (tip, cot) = (foot - POINT * D1 + next(0.0, 1.0), POINT);
        return Job { ears: vec![ear], thread: [low, 20.0], tip, cot, kind: "blind" };
    }
    if next(0.0, 1.0) < 0.5 {
        ear.extend([(D1, foot + 0.6), (D1 + 0.6 * per_mm.min(3.0), foot)]);
    } else {
        ear.push((D1, foot));
    }
    ears.push(ear);
    let mut deep = low;
    if next(0.0, 1.0) < 0.7 {
        let top = foot - next(0.5, 2.0);
        let end = top - next(1.0, 4.0);
        let r = [D1, D1, D1 - 0.05, D1 + 0.01, 3.36, 3.42][next(0.0, 6.0) as usize];
        let wide = |h: f64| r + h * per_mm;
        let neck = next(end, top);
        ears.push(match next(0.0, 4.0) as usize {
            0 => vec![(wide(top - end), top), (r, end)],
            1 => vec![(r, top), (wide(top - end), end)],
            2 => vec![(wide(top - neck), top), (r, neck), (wide(neck - end), end)],
            _ => vec![(r + 0.5, top), (r, top - 0.5), (r, end)],
        });
        if next(0.0, 1.0) < 0.3 {
            deep = -4.0;
        }
        if next(0.0, 1.0) < 0.2 {
            (tip, cot) = (next(end - 2.0, top), POINT);
        }
    }
    Job { ears, thread: [deep, if next(0.0, 1.0) < 0.5 { f64::INFINITY } else { 20.0 }], tip, cot, kind }
}

#[test]
fn random_leaning_walls_get_the_answer_of_a_painted_judge() {
    let (mut free, mut near, mut newly_held, mut newly_wrong) = (0, 0, 0, Vec::new());
    for seed in 1..=1200 {
        let job = random_job(seed);
        let answers = [painted(&job, 0.0), painted(&job, 0.004), painted(&job, -0.004)];
        if answers.iter().any(|a| *a != answers[0]) {
            near += 1;
            continue;
        }
        // Each ear is drawn from its mouth down; they are one body.
        let rows: Vec<(f64, f64)> = job.ears.iter().flat_map(|e| e.iter().copied().chain([GAP])).collect();
        let facets = turned(&rows);
        let thread = ThreadWall { thread: job.thread, ..WALL };
        let drill = DrillCut { r: DRILL, reach: REACH, tip: job.tip, cot: job.cot, tol: TOL };
        let got = unthreaded_wall(&[&facets], [0.0, 0.0], &[thread], drill);
        let what = format!("seed {seed}, {}: {:?}, the thread {:?}, the tip {} with {}", job.kind, job.ears, job.thread, job.tip, job.cot);
        if answers[0] {
            assert!(got, "{what}: a real cut goes free");
            newly_held += usize::from(!steep_only(&facets, &[thread], drill));
        } else if got && !steep_only(&facets, &[thread], drill) {
            newly_wrong.push(what);
        } else {
            free += usize::from(!got);
        }
    }
    assert!(newly_wrong.is_empty(), "{} right jobs are newly held: {newly_wrong:#?}", newly_wrong.len());
    assert!(newly_held > 100 && free > 300 && near < 250, "{newly_held} newly held, {free} free, {near} too near to judge");
}

/// The answer of `main` before: the steep walls only.
fn steep_only(facets: &[Triangle], threads: &[ThreadWall], drill: DrillCut) -> bool {
    steep_cut(&outline(facets, 0, [0.0, 0.0], WALL.major, drill.reach), threads, drill, WALL.fit)
}
