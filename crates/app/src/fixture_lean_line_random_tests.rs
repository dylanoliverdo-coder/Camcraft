//! Random machines whose A and B lines are off by up to the limit of the solver, against the machine itself
//! (#10211): no steel that the tool strikes passes with no message when a line leans out of level.
//! Provenance: our own kinematics here: the inverse of a chain of two rotaries with the choice of the nearest
//! pose inside the travel, a rotation about each stated line, and the distance from a point to the line of the
//! tool. Of the laws and of the solver it uses no code. J. J. Craig, "Introduction to Robotics", ch. 2-4.

use super::*;

/// How many jobs.
const JOBS: usize = 3_000;
/// The solver takes a line when the square of its main part is 0.998 of the whole: 2.56 deg.
const MOST: f64 = 2.5;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn share(&mut self) -> f64 {
        self.below(1001) as f64 / 1000.0
    }

    /// Steps of 20 degrees, and often zero or half a turn. No pose has a free joint.
    fn pose(&mut self) -> [f64; 2] {
        let a = [0.0, 0.0, self.below(9) as f64 * 20.0 - 80.0][self.below(3)];
        let b = [0.0, 0.0, 180.0, self.below(19) as f64 * 20.0 - 180.0][self.below(4)];
        [a, b]
    }

    /// A line `exact`, turned out of level (`lean`) and inside the level plane (`aside`).
    fn line(&mut self, exact: V, lean: bool, aside: bool) -> V {
        let mut off = || (0.4 + 0.6 * self.share()) * MOST * [1.0, -1.0][self.below(2)];
        let (up, side) = (if lean { off() } else { 0.0 }, if aside { off() } else { 0.0 });
        let k = if lean && aside { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
        let (up, side) = ((k * up).to_radians().tan(), (k * side).to_radians().tan());
        [exact[0] + side * exact[1], exact[1] + side * exact[0], up]
    }
}

/// The machine as it stands.
struct Real {
    lines: [V; 2],
    a_outside: bool,
    /// What each rotary turns: the part, or the head.
    table: [bool; 2],
    travel: [(f64, f64); 2],
}

fn wrap(v: f64) -> f64 {
    let v = (v + 180.0).rem_euclid(360.0) - 180.0;
    if v <= -180.0 { 180.0 } else { v }
}

fn step(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

impl Real {
    /// The angles that a program has for each axis of `path`: the post knows the exact X and Y only. None where
    /// no pose is inside the travel.
    fn posted(&self, axes: &[V]) -> Option<Vec<[f64; 2]>> {
        let fits = |j: &[f64; 2]| (0..2).all(|k| (self.travel[k].0..=self.travel[k].1).contains(&j[k]));
        let mut held: Option<[f64; 2]> = None;
        axes.iter().map(|&[x, y, z]| {
            let letters = [(-y).clamp(-1.0, 1.0).asin(), x.atan2(z)].map(|v| step(v.to_degrees()));
            if letters.iter().all(|v| *v == 0.0) {
                return Some([0.0; 2]); // the upright: it is written as it comes, and the pose before it stays held
            }
            if !self.a_outside {
                return fits(&letters).then_some(letters);
            }
            let first = if letters.contains(&0.0) { letters } else { [(-y).atan2(z), x.clamp(-1.0, 1.0).asin()].map(|v| step(v.to_degrees())) };
            let turn = |j: &[f64; 2]| held.map_or(0.0, |h| (j[0] - h[0]).abs() + (j[1] - h[1]).abs());
            let both = [first, [step(wrap(first[0] + 180.0)), step(wrap(180.0 - first[1]))]];
            let best = both.into_iter().filter(fits).reduce(|p, q| if turn(&q) < turn(&p) { q } else { p })?;
            held = Some(best);
            Some(best)
        }).collect()
    }

    /// The tool on the part at the joints, about the stated lines.
    fn on_part(&self, [a, b]: [f64; 2]) -> V {
        let up = [0.0, 0.0, 1.0];
        if self.a_outside { turned(turned(up, self.lines[1], b), self.lines[0], a) } else { turned(turned(up, self.lines[0], a), self.lines[1], b) }
    }

    /// The tip and the tool in the frame of the steel: the part, or the machine, where the table carries the tip
    /// about the origin.
    fn place(&self, tip: V, joints: [f64; 2], stands: bool) -> (V, V) {
        let tool = self.on_part(joints);
        let Some(k) = (0..2).find(|k| stands && self.table[*k]) else { return (tip, tool) };
        [tip, tool].map(|v| turned(v, self.lines[k], -joints[k])).into()
    }
}

#[derive(Debug, Default)]
struct Count {
    found: usize,
    refused: usize,
    clear: usize,
    /// Struck, and the gate says nothing.
    missed: usize,
    /// Refused, and the tool does not touch the steel.
    refused_clear: usize,
    /// No program: a pose is outside the travel.
    no_program: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lines {
    Exact,
    /// Off X or Y in the level plane only.
    Level,
    /// One line or the two out of level, and inside the plane at times.
    Lean,
}

/// The verdict of the gate on `many` random jobs. `each` gets a row for each job.
fn run(lines: Lines, stands: bool, many: usize, mut each: impl FnMut(&str)) -> Count {
    let mut random = Random(0x2_0211_9964);
    let (world, _h, _) = seam_world();
    let mut op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    if stands {
        op.params = tilted_face(); // steel that stands still is read about the line of a rotary kind
    }
    let mut count = Count::default();
    for _ in 0..many {
        // A table under a head, or for the steel on the part two of a kind too.
        let table = if stands || random.below(2) == 0 { [[true, false], [false, true]][random.below(2)] } else { [random.below(2) == 0; 2] };
        let a_outside = if table[0] == table[1] { random.below(2) == 0 } else { table[0] };
        let which = 1 + random.below(3);
        let line = |random: &mut Random, k: usize| {
            let off = which & (1 << k) != 0;
            let aside = off && (lines == Lines::Level || random.below(2) == 0);
            random.line([X, Y][k], off && lines == Lines::Lean, aside && lines != Lines::Exact)
        };
        let lines = [line(&mut random, 0), line(&mut random, 1)];
        // A whole range, or one that leaves only one of the two poses at times.
        let travel = [[(-360.0, 360.0), (-30.0, 180.0), (-180.0, 30.0), (-120.0, 120.0)][random.below(4)], (-360.0, 360.0)];
        let real = Real { lines, a_outside, table, travel };
        let mut m = a_table_b_head(Some(false));
        for r in m.axes.iter_mut().filter(|r| r.rotary) {
            let k = usize::from(r.name == "B");
            (r.axis, r.turns_part, r.travel, r.rollover, r.parent) = (Some(lines[k]), Some(table[k]), Some(travel[k]), Some(false), None);
            if table[0] == table[1] {
                // The outer one of two tables is the carried one, and of two heads the one that carries.
                let carried = usize::from(a_outside != table[0]);
                r.parent = (k == carried).then(|| ["B", "A"][k].to_owned());
            }
        }
        // A held tilt, or poses that follow one another.
        let first = random.pose();
        let poses: Vec<[f64; 2]> = if random.below(4) == 0 { vec![first; 2] } else { vec![first, random.pose(), random.pose()] };
        let path = swing(KINDS[random.below(2)], &poses);
        let axes: Vec<V> = path.moves.iter().map(|mv| mv.axis.expect("stated")).collect();
        let Some(posted) = real.posted(&axes) else {
            count.no_program += 1;
            continue;
        };
        let tip = path.moves[0].to;
        let tip = [tip.x, tip.y, tip.z];
        let between = |w: &[[f64; 2]], s: f64| [0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * s);
        // Beside the tool, near its surface: there a pose that is read some degrees off is seen.
        let at = random.below(posted.len() - 1);
        let (foot, u) = real.place(tip, between(&posted[at..], random.share()), stands);
        let out = turned(if u[0].abs() < 0.9 { [0.0, -u[2], u[1]] } else { [u[2], 0.0, -u[0]] }, u, 360.0 * random.share());
        let n = out.iter().map(|c| c * c).sum::<f64>().sqrt();
        let side = if random.below(2) == 0 { 2.0 + 0.95 * random.share() } else { 3.5 + 8.0 * random.share() };
        let up = 10.0 + 22.0 * random.share();
        let c = [0, 1, 2].map(|k| foot[k] + up * u[k] + side / n * out[k]);
        let strikes = posted.windows(2).any(|w| {
            (0..=720).map(|i| f64::from(i) / 720.0).any(|s| {
                let (foot, u) = real.place(tip, between(w, s), stands);
                let d = [0, 1, 2].map(|k| c[k] - foot[k]);
                let up = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
                (5.0..35.0).contains(&up) && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - up * up).max(0.0).sqrt() < 2.95
            })
        });
        let steel = [FixtureBox { min: Point3::new(c[0] - 0.1, c[1] - 0.1, c[2] - 0.1), max: Point3::new(c[0] + 0.1, c[1] + 0.1, c[2] + 0.1) }];
        machine::set(&world, "m.mch", Some(&m));
        let steel = if stands { (&[][..], &steel[..]) } else { (&steel[..], &[][..]) };
        let said = crate::fixture_struck::op_hits_by(&world, None, &op, &path, steel, &[], true).map(|w| crate::fixture_struck::warned_moves(&w));
        let verdict = match &said {
            Err(_) => "refused",
            Ok(hits) if hits.is_empty() => "clear",
            Ok(_) => "found",
        };
        each(&format!("{verdict} struck={strikes} table={table:?} a_outside={a_outside} lines={lines:?} posted={posted:?} poses={poses:?}"));
        match said {
            Err(_) => {
                count.refused += 1;
                count.refused_clear += usize::from(!strikes);
            }
            Ok(hits) if !hits.is_empty() => count.found += 1,
            Ok(_) if strikes => count.missed += 1,
            Ok(_) => count.clear += 1,
        }
    }
    count
}

#[test]
fn no_steel_beside_a_line_that_leans_passes_with_no_message() {
    for stands in [RIDES, STANDS] {
        let mut first = None;
        let count = run(Lines::Lean, stands, JOBS, |row| {
            if first.is_none() && row.starts_with("clear struck=true") { first = Some(row.to_owned()) }
        });
        println!("stands {stands}: {count:?}");
        assert_eq!(count.missed, 0, "stands {stands}: {count:?}, {first:?}");
        assert!(count.refused > JOBS / 20 && count.found + count.clear > JOBS / 20, "stands {stands}: {count:?}");
    }
}

/// The judge itself: with the exact lines it knows no strike that the gate does not name, and no job is refused.
#[test]
fn the_exact_lines_are_judged_and_not_refused() {
    for stands in [RIDES, STANDS] {
        let count = run(Lines::Exact, stands, JOBS, |_| {});
        println!("stands {stands}: {count:?}");
        assert_eq!((count.missed, count.refused), (0, 0), "stands {stands}: {count:?}");
        assert!(count.found > JOBS / 20 && count.clear > JOBS / 20, "stands {stands}: {count:?}");
    }
}

/// A level line that is a little off X or Y keeps its verdicts (#9934). One rotary alone about such a line is read
/// about the exact one: that limit is in the decision file, and the count here says how much passes by it.
#[test]
fn the_level_lines_keep_the_limit_of_the_decision_file() {
    for (stands, passes) in [(RIDES, 2), (STANDS, 2)] {
        let count = run(Lines::Level, stands, JOBS, |_| {});
        println!("stands {stands}: {count:?}");
        assert!(count.missed <= passes && count.found > JOBS / 20 && count.clear > JOBS / 20, "stands {stands}: {count:?}");
    }
}
