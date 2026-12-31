//! Random machines with fields taken out of their record, against the machine itself (#10211): no jaw that the
//! tool strikes passes with no message.
//! Provenance: our own forward kinematics here, a rotation about X and one about Y in the order of the real
//! chain, and the distance from a point to the line of the tool. No code of the laws or of the solver.

use super::*;

type V = [f64; 3];
/// How many jobs.
const JOBS: usize = 3_000;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn share(&mut self) -> f64 {
        self.below(1001) as f64 / 1000.0
    }

    /// Steps of 5 degrees, and often zero.
    fn angle(&mut self, most: usize) -> f64 {
        if self.one_in(2) { 0.0 } else { self.below(2 * most / 5 + 1) as f64 * 5.0 - most as f64 }
    }
}

/// The machine as it stands: what each rotary turns, if A is outside, and if its control can wrap a table.
struct Real {
    table: [bool; 2],
    a_outside: bool,
    wraps: bool,
}

/// `v` turned about X, then about Y; or about Y, then about X with `a_outside`.
fn tool(a_outside: bool, [a, b]: [f64; 2]) -> V {
    let ((sa, ca), (sb, cb)) = (a.to_radians().sin_cos(), b.to_radians().sin_cos());
    if a_outside { [sb, -sa * cb, ca * cb] } else { [sb * ca, -sa, cb * ca] }
}

/// The angles A and B that a program has for a tool axis: B outside, at 0.001 deg.
fn letters([x, y, z]: V) -> [f64; 2] {
    let a = (-y).clamp(-1.0, 1.0).asin();
    let b = if x.hypot(z) < 1e-9 { 0.0 } else { x.atan2(z) };
    [a, b].map(|v| (v.to_degrees() * 1000.0).round() / 1000.0)
}

impl Real {
    /// The ways from one posted pose to the next: straight, and round the other side for a table that wraps.
    fn ways(&self, from: [f64; 2], to: [f64; 2]) -> Vec<[f64; 2]> {
        let mut ways = vec![[to[0] - from[0], to[1] - from[1]]];
        for k in [0, 1] {
            let turn = to[k] - from[k];
            if self.wraps && self.table[k] && turn.abs() >= 180.0 {
                let mut other = ways[0];
                other[k] = turn - 360.0 * turn.signum();
                ways.push(other);
            }
        }
        ways
    }

    /// The tool, a cylinder of 6 mm, meets the point `at` on one of the ways of the posted `poses`.
    fn strikes(&self, poses: &[[f64; 2]], tip: V, at: V) -> bool {
        poses.windows(2).any(|w| {
            self.ways(w[0], w[1]).into_iter().any(|way| {
                (0..=720).map(|i| f64::from(i) / 720.0).any(|s| {
                    let u = tool(self.a_outside, [0, 1].map(|k| w[0][k] + way[k] * s));
                    let d = [0, 1, 2].map(|k| at[k] - tip[k]);
                    let up = d[0] * u[0] + d[1] * u[1] + d[2] * u[2];
                    let off = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - up * up).max(0.0).sqrt();
                    (5.0..35.0).contains(&up) && off < 2.9
                })
            })
        })
    }
}

#[derive(Debug, Default)]
struct Count {
    found: usize,
    refused: usize,
    clear: usize,
    /// Struck, and the gate says nothing.
    missed: usize,
    /// Refused, and the tool does not touch the jaw.
    refused_clear: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Jobs {
    /// One `turns_part` or the two are taken out of the record, and an axis or a parent at times.
    Open,
    /// The record keeps each field.
    Full,
    /// The A is the only rotary.
    Lone,
    /// The jaw stands still, on the records of `Open`.
    Standing,
}

/// The verdicts on random jobs, and a digest of their texts, to compare two versions of the laws.
fn run(jobs: Jobs, many: usize) -> (Count, u64) {
    let open = matches!(jobs, Jobs::Open | Jobs::Standing);
    let mut random = Random(0x1_0211_9964);
    let (world, _h, _) = seam_world();
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let (mut count, mut digest) = (Count::default(), 0xcbf2_9ce4_8422_2325_u64);
    for _ in 0..many {
        let table = [random.one_in(2), random.one_in(2)];
        // The table of a mixed pair is outside. Two of a kind have the one or the other outside.
        let a_outside = if table[0] == table[1] { random.one_in(2) } else { table[0] };
        let real = Real { table, a_outside, wraps: random.one_in(2) };
        let mut m = pair(table.map(Some), (!real.wraps).then_some(false));
        if table[0] == table[1] {
            // The outer one of two tables is the carried one, and of two heads the one that carries.
            let (carried, by) = if a_outside == table[0] { ("A", "B") } else { ("B", "A") };
            m.axes.iter_mut().filter(|r| r.name == carried).for_each(|r| r.parent = Some(by.to_owned()));
        }
        if open {
            let gone = 1 + random.below(3); // A, B, or the two
            for r in m.axes.iter_mut().filter(|r| r.rotary) {
                if gone & (1 << usize::from(r.name == "B")) != 0 {
                    r.turns_part = None;
                }
                if random.one_in(3) {
                    r.axis = None;
                }
                if random.one_in(3) {
                    r.parent = None;
                }
            }
        }
        if jobs == Jobs::Lone {
            m.axes.retain(|r| r.name != "B");
        }
        let kind = KINDS[random.below(2)];
        let poses: Vec<[f64; 2]> = (0..2 + random.below(2)).map(|_| [random.angle(90), random.angle(180)]).collect();
        let path = swing(kind, &poses);
        let posted: Vec<[f64; 2]> = path.moves.iter().map(|mv| letters(mv.axis.expect("stated"))).collect();
        let tip = path.moves[0].to;
        // On the tool of the real machine at a random place of a way, or somewhere round the tip.
        let at = random.below(posted.len() - 1);
        let ways = real.ways(posted[at], posted[at + 1]);
        let (way, s) = (ways[random.below(ways.len())], random.share());
        let on = [0, 1].map(|k| posted[at][k] + way[k] * s);
        let u = if random.one_in(4) { tool(a_outside, [random.angle(90), random.angle(180)]) } else { tool(a_outside, on) };
        let up = 10.0 + 20.0 * random.share();
        let c = [tip.x + up * u[0], tip.y + up * u[1], tip.z + up * u[2]];
        let jaw = FixtureBox { min: Point3::new(c[0] - 0.5, c[1] - 0.5, c[2] - 0.5), max: Point3::new(c[0] + 0.5, c[1] + 0.5, c[2] + 0.5) };
        machine::set(&world, "m.mch", Some(&m));
        let jaw = [jaw];
        let steel = if jobs == Jobs::Standing { (&[][..], &jaw[..]) } else { (&jaw[..], &[][..]) };
        let verdict = crate::fixture_struck::op_hits_by(&world, None, &op, &path, steel, &[], true).map(|w| crate::fixture_struck::warned_moves(&w));
        // The post refuses a pose that its solver refuses, and then there is no program.
        let no_program = crate::machine::tilt_chain::path_joints(&m, &path).iter().flatten().any(Result::is_err);
        for byte in format!("{verdict:?}").bytes() {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
        let struck = jobs == Jobs::Open && real.strikes(&posted, [tip.x, tip.y, tip.z], c);
        match verdict {
            Err(_) => {
                count.refused += 1;
                count.refused_clear += usize::from(!struck);
            }
            Ok(hits) if !hits.is_empty() => count.found += 1,
            Ok(_) if struck && !no_program => count.missed += 1,
            Ok(_) => count.clear += 1,
        }
    }
    (count, digest)
}

#[test]
fn no_jaw_passes_an_open_record_with_no_message() {
    let (count, _) = run(Jobs::Open, JOBS);
    println!("open records: {count:?}");
    assert_eq!(count.missed, 0, "{count:?}");
    assert!(count.found > JOBS / 20 && count.clear > JOBS / 20 && count.refused > JOBS / 20, "{count:?}");
}

/// A record that keeps each field, and a machine with one rotary, get no refusal of this rule. A jaw that
/// stands still does not get its text.
#[test]
fn a_full_record_and_a_lone_rotary_are_judged_and_not_refused() {
    for (name, jobs) in [("full", Jobs::Full), ("lone", Jobs::Lone)] {
        let (count, digest) = run(jobs, JOBS);
        println!("{name}: {count:?}, digest {digest:016x}");
        assert_eq!(count.refused, 0, "{name}: {count:?}");
    }
    let (count, digest) = run(Jobs::Standing, JOBS);
    println!("standing: {count:?}, digest {digest:016x}");
}
