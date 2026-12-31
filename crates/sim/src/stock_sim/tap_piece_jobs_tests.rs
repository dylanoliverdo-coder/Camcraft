//! #10070: random M8 jobs of one to three ears in one or two models. A judge
//! that reads the drawn holes in thin columns, and has no code of the check,
//! says for each job if the drill cuts metal that no thread answers for.

use super::*;

/// A drawn hole: rows of (r, z) from the mouth down, a wall for each pair.
type Rows = Vec<[(f64, f64); 2]>;

struct Job {
    bodies: Vec<Rows>,
    thread: [f64; 2],
    tip: f64,
    cot: f64,
}

/// The limits that the judge reads with.
#[derive(Clone, Copy)]
struct Limits {
    tol: f64,
    fit: f64,
    pitch: f64,
    /// How much lower the thread and the drill end.
    down: f64,
}

const COLUMN: f64 = 0.004;

/// The drawn radius of `rows` at `z`, and whether that wall is steep.
fn drawn(rows: &Rows, z: f64) -> Option<(f64, bool)> {
    rows.iter().find(|[top, foot]| z < top.1 && z >= foot.1).map(|[top, foot]| {
        let slope = (top.0 - foot.0) / (top.1 - foot.1);
        (foot.0 + slope * (z - foot.1), slope.abs() < 0.2)
    })
}

/// Whether the drill cuts metal that is not the thread's own, by columns.
fn wrong(job: &Job, lim: Limits) -> bool {
    let ([low, high], tip) = ([job.thread[0] - lim.down, job.thread[1]], job.tip - lim.down);
    let height = |k: usize| 20.0 - (k as f64 + 0.5) * COLUMN;
    let count = (22.0 / COLUMN) as usize;
    job.bodies.iter().any(|body| {
        let mut k = 0;
        while k < count {
            // One run of steep wall inside the drill, with no gap and no step.
            let mut run: Vec<(f64, f64)> = Vec::new();
            while let Some((r, true)) = drawn(body, height(k)).filter(|(r, _)| *r < DRILL - lim.tol && run.last().is_none_or(|l| (l.1 - r).abs() < 0.02)) {
                run.push((height(k), r));
                k += 1;
            }
            let Some(&(top, _)) = run.first() else {
                k += 1;
                continue;
            };
            let at_tip = |z: f64| if job.cot > 0.0 { ((z - tip) / job.cot).min(DRILL) } else if z > tip { DRILL } else { 0.0 };
            let cut: Vec<(f64, f64)> = run.iter().copied().filter(|(z, r)| *r < at_tip(*z) - lim.tol).collect();
            if cut.len() < 2 {
                continue;
            }
            let threaded = |z: f64| z > low && z < high;
            let size = run.iter().any(|c| c.1 < D1 + lim.fit) && run.iter().any(|c| c.1 > D1 - lim.fit);
            let narrow = cut.iter().any(|c| c.1 < D1 - lim.fit && !threaded(c.0));
            let turns = cut.iter().filter(|c| threaded(c.0)).count() as f64 * COLUMN;
            let full = turns >= lim.pitch.min(cut.len() as f64 * COLUMN) - 0.5 * COLUMN;
            // Up from the run: the funnel of the same hole, then each metal.
            let (mut funnel, mut last, mut met) = (true, run[0].1, false);
            let mut z = top + COLUMN;
            // The corner to a chamfer can lie between two columns.
            last -= 0.2 * COLUMN;
            while z < 20.0 {
                let here = drawn(body, z).map(|(r, _)| r);
                funnel = funnel && here.is_some_and(|r| r >= last - 1e-9 && r - last < 0.02);
                last = here.unwrap_or(last);
                let others = job.bodies.iter().filter(|b| !std::ptr::eq(*b, body)).filter_map(|b| drawn(b, z)).any(|(r, _)| r < WALL.major - lim.fit);
                met |= z < high && (others || (!funnel && here.is_some_and(|r| r < WALL.major - lim.fit)));
                z += COLUMN;
            }
            if !size || narrow || !(full || (turns > 0.0 && !met)) {
                return true;
            }
        }
        false
    })
}

/// The next number from 0 to 1 (a xorshift of our own; the same each run).
fn roll(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

fn random_job(seed: u64) -> Job {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for _ in 0..8 {
        roll(&mut state);
    }
    let mut next = |lo: f64, hi: f64| lo + (hi - lo) * roll(&mut state);
    let mut bodies = vec![Rows::new(), Rows::new()];
    let (mut z, mut ends) = (20.0, vec![20.0]);
    for _ in 0..next(1.0, 4.0) as usize {
        let foot = z - if next(0.0, 1.0) < 0.5 { next(0.3, 1.5) } else { next(1.5, 8.0) };
        let second = next(0.0, 1.0) < 0.3;
        let r = [D1, D1, D1, D1 + 0.03, 3.45, 3.402, 5.0][next(0.0, 7.0) as usize];
        // A draft that is no straight wall and leans less than 0.1.
        let draft = [0.0, 0.0, -0.06, 0.04, 0.08][next(0.0, 5.0) as usize] * (z - foot).min(1.0);
        let mut mouth = z;
        let rows = &mut bodies[usize::from(second)];
        let funnel = next(0.0, 1.0);
        if funnel < 0.2 {
            // A chamfer of 45 degrees, or a counterbore.
            mouth -= 0.25 * (z - foot);
            rows.push([(r + z - mouth, z), (r, mouth)]);
        } else if funnel < 0.3 {
            mouth -= 0.25 * (z - foot);
            rows.push([(5.5, z), (5.5, mouth)]);
        }
        rows.push([(r, mouth), (r + draft, foot)]);
        ends.extend([mouth, foot]);
        z = foot - next(0.05, 1.0);
    }
    let end = ends[next(0.0, ends.len() as f64) as usize];
    let low = (end + [0.0, -0.15, -0.6, -1.4, 0.5][next(0.0, 5.0) as usize]).min(19.7);
    let tip = if next(0.0, 1.0) < 0.6 { -4.0 } else { next(0.0, 19.0) };
    bodies.retain(|b| !b.is_empty());
    Job { bodies, thread: [low, if next(0.0, 1.0) < 0.5 { f64::INFINITY } else { 20.0 }], tip, cot: if next(0.0, 1.0) < 0.5 { 0.0 } else { POINT } }
}

#[test]
fn random_jobs_get_the_answer_of_a_judge_in_columns() {
    let (mut held, mut free, mut near) = (0, 0, 0);
    for seed in 1..=1500 {
        let job = random_job(seed);
        // Where some hundredths decide, the judge has no answer.
        let wide = [0.0085, 0.0115].into_iter().flat_map(|tol| [0.017, 0.023].map(|fit| (tol, fit)));
        let answers: Vec<bool> = wide
            .flat_map(|(tol, fit)| [(1.22, 0.02), (1.28, -0.02), (1.28, 0.02), (1.22, -0.02)].map(|(pitch, down)| Limits { tol, fit, pitch, down }))
            .map(|lim| wrong(&job, lim))
            .collect();
        if answers.iter().any(|a| *a != answers[0]) {
            near += 1;
            continue;
        }
        let bodies: Vec<Vec<Triangle>> = job.bodies.iter().map(|b| b.iter().flat_map(|w| turned(w)).collect()).collect();
        let bodies: Vec<&[Triangle]> = bodies.iter().map(Vec::as_slice).collect();
        let thread = ThreadWall { thread: job.thread, ..WALL };
        let got = unthreaded_wall(&bodies, [0.0, 0.0], &[thread], DrillCut { r: DRILL, reach: REACH, tip: job.tip, cot: job.cot, tol: TOL });
        assert_eq!(got, answers[0], "seed {seed}: {:?}, the thread {:?}, the tip {} with {}", job.bodies, job.thread, job.tip, job.cot);
        if got { held += 1 } else { free += 1 }
    }
    assert!(held > 300 && free > 300 && near < 400, "{held} held, {free} free, {near} too near to judge");
}

#[test]
fn the_seeds_of_the_second_review_get_their_answer() {
    // (seed, the bodies, the thread, the tip, the point, held)
    type Seed = (u32, &'static [&'static [(f64, f64)]], [f64; 2], f64, f64, bool);
    const UP: f64 = f64::INFINITY;
    let seeds: [Seed; 13] = [
        (16884, &[&[(3.45, 20.0), (3.45, 19.28), GAP, (D1, 19.23), (D1, 0.89)]], [18.98, UP], 13.77, 0.0, true),
        (27608, &[&[(D1, 20.0), (D1, 19.45)], &[(D1, 19.45), (D1, 1.31)]], [19.15, 20.0], -3.0, 0.0, true),
        (30076, &[&[(D1, 20.0), (3.2935, 19.41), GAP, (D1, 19.36), (D1, 1.34)]], [19.06, 20.0], 12.68, 0.0, true),
        (6300, &[&[(D1, 20.0), (3.4035, 19.03), GAP, (D1, 18.93), (D1, 0.15)]], [18.5, 20.0], -3.0, 0.0, true),
        (39888, &[&[(D1, 20.0), (3.9895, 18.89)], &[(D1, 18.84), (D1, 1.97)]], [18.54, UP], -3.0, 0.0, true),
        (6813, &[&[(D1, 20.0), (D1, 19.3), GAP, (3.3535, 19.25), (D1, 2.55)]], [19.2, UP], -3.0, POINT, true),
        (5227, &[&[(D1, 20.0), (D1, 19.49), GAP, (D1, 19.29), (3.2735, 0.36)]], [19.19, UP], -3.0, POINT, true),
        (11941, &[&[(D1, 20.0), (D1, 19.13)], &[(D1, 18.93), (D1, 1.82)]], [18.83, UP], -3.0, 0.0, true),
        (360, &[&[(D1, 20.0), (3.2735, 1.01)]], [8.55, UP], -3.0, POINT, true),
        (879, &[&[(D1, 20.0), (D1, 11.11), GAP, (4.621, 10.11), (D1, 1.46)]], [9.81, 20.0], 4.39, POINT, false),
        (10408, &[&[(D1, 20.0), (D1, 19.16)], &[(5.929, 19.11), (D1, 1.74)]], [19.7, 20.0], 9.83, POINT, false),
        (902, &[&[(5.0, 20.0), (5.0, 14.92), (D1, 14.92), (D1, 1.3)]], [14.82, UP], -3.0, 0.0, false),
        (3155, &[&[(5.5675, 20.0), (D1, 18.68), (D1, 0.8)]], [18.58, UP], 13.97, 0.0, false),
    ];
    for (seed, bodies, thread, tip, cot, expected) in seeds {
        let bodies: Vec<Vec<Triangle>> = bodies.iter().map(|b| turned(b)).collect();
        let bodies: Vec<&[Triangle]> = bodies.iter().map(Vec::as_slice).collect();
        let thread = ThreadWall { thread, ..WALL };
        let got = unthreaded_wall(&bodies, [0.0, 0.0], &[thread], DrillCut { r: DRILL, reach: REACH, tip, cot, tol: TOL });
        assert_eq!(got, expected, "seed {seed}");
    }
}
