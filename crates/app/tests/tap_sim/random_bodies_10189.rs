//! #10189 as a class, in more than one body: random stacks of 1 to 3 plates
//! under an M8 x 1.25 tap, with a body that comes, moves or goes after the
//! generation. Two judges: the drawing (which plate has which hole), and a new
//! generation of the same document. The post must agree with the two.
//!
//! `CAMCRAFT_TAP_BODY_JOBS=<n>` sets the count of the jobs (the proof of the
//! PR ran 2,400), and `CAMCRAFT_TAP_BODY_LEDGER=<file>` writes one line each.
//! Provenance: our own shapes; the core of M8 x 1.25 is 6.647 mm (ISO 724).

use super::bodies_10189::{Job, Later, Plate, Verdicts, run};
use super::*;

/// Half the thread's 8.0 mm.
const MAJOR: f64 = 4.0;

struct Rng(u64);

impl Rng {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn within(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }
}

fn draw(seed: u64) -> Job {
    let mut g = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..4 {
        g.unit();
    }
    // The heights of the stack, from the top down, and the hole of each plate.
    let count = 1 + g.pick(3);
    let mut at = vec![TOP];
    if count == 3 {
        at.push(g.within(14.0, 17.0));
    }
    if count > 1 {
        at.push(g.within(6.0, 11.0));
    }
    at.push(BOTTOM);
    let own = g.within(3.41, 3.5);
    let off = if g.pick(5) == 0 { g.within(-0.045, 0.045) } else { 0.0 };
    // Off the axis, the core of the tap meets a small hole, and that is a cut.
    let least = 3.35_f64.max(3.332 + off.abs());
    let plates: Vec<Plate> = at
        .windows(2)
        .map(|z| {
            let r = match g.pick(8) {
                0..=3 => own,
                4 | 5 => g.within(least, own - 0.03),
                6 => g.within(own + 0.03, 3.97),
                _ => g.within(4.1, 6.0),
            };
            // A coarse side of a small hole is in the core of the tap, and a
            // different law holds it: the coarse meshes are for the own hole.
            // 16 or 18 sides beside a finer plate on one circle are not proven, so
            // they stand alone (the limit of the decision file).
            let sides = [24, 32, 48, 96, 16, 18][g.pick(if count == 1 && r >= own && off == 0.0 { 6 } else { 4 })];
            let sides = if off != 0.0 { sides.max(48) } else { sides };
            Plate { hi: z[0], lo: z[1], r, sides, split: 1 + g.pick(4), turn: g.within(0.0, 20.0), off }
        })
        .collect();
    let k = g.pick(count);
    let nominal = g.pick(2) == 0;
    let to = loop {
        let z = g.within(1.0, 17.0);
        if at.iter().all(|a| (a - z).abs() > 0.5) {
            break z;
        }
    };
    let floor_z = if g.pick(2) == 0 { to } else { at[1].min(TOP - 1.0) };
    let radius = if nominal { MAJOR } else { plates[k].r.min(MAJOR) };
    let record = Hole { floor_z, ..hole(radius) };
    let mut job = Job { plates: plates.iter().map(|p| (*p, 0.0)).collect(), source: None, record, to, later: Later::Nothing };
    let j = g.pick(count);
    match g.pick(5) {
        0 if count > 1 => {
            job.plates.remove(j);
            job.later = Later::Add(plates[j]);
        }
        1 if count > 1 => job.later = Later::Remove(j),
        2 if count > 1 => {
            job.plates[j].1 = 60.0;
            job.later = Later::Move(j, 0.0);
        }
        3 if count > 1 => job.later = Later::Move(j, 60.0),
        _ => {}
    }
    // The source is the stock, or a plate that stays where it is.
    let changed = match job.later {
        Later::Move(j, _) | Later::Remove(j) => Some(j),
        _ => None,
    };
    let s = g.pick(job.plates.len());
    job.source = (g.pick(2) == 0 && changed != Some(s)).then_some(s);
    job
}

/// The plates in the stack before and after the change.
fn stacks(job: &Job) -> [Vec<Plate>; 2] {
    let before: Vec<(usize, Plate)> = job.plates.iter().enumerate().filter(|(_, p)| p.1 == 0.0).map(|(k, p)| (k, p.0)).collect();
    let mut after = before.clone();
    match job.later {
        Later::Nothing => {}
        Later::Add(p) => after.push((usize::MAX, p)),
        Later::Move(k, 0.0) => after.push((k, job.plates[k].0)),
        Later::Move(k, _) | Later::Remove(k) => after.retain(|p| p.0 != k),
    }
    [before, after].map(|s| s.into_iter().map(|p| p.1).collect())
}

/// The judge: it reads the drawing only. The hole that is meant is the one
/// with the radius of the record; else the widest one that the thread can
/// meet, down to the floor of the record. Wrong is a tap that goes into a
/// hole more than 0.01 mm smaller than that.
fn is_wrong(job: &Job, stack: &[Plate]) -> bool {
    let end = job.record.floor_z.max(job.to);
    let holes = || stack.iter().filter(|p| p.hi > end).map(|p| p.r);
    let named = holes().find(|r| (r - job.record.radius).abs() < 1e-9);
    let meant = named.or_else(|| holes().filter(|r| *r <= MAJOR).reduce(f64::max));
    let meant = meant.unwrap_or(job.record.radius);
    stack.iter().any(|p| p.hi > job.to && p.r < meant - 0.01)
}

/// The plates that the tap goes into.
fn cut<'a>(job: &'a Job, stack: &'a [Plate]) -> impl Iterator<Item = &'a Plate> + Clone {
    stack.iter().filter(|p| p.hi > job.to)
}

/// The record has the diameter of the narrowest hole that the tap goes into, and
/// a floor over that hole. The refusal asks for that diameter, so such a job can
/// post; with a coarse mesh the metal is narrower, and it can be refused.
fn names_the_narrowest(job: &Job, stack: &[Plate]) -> bool {
    let least = cut(job, stack).map(|p| p.r).fold(f64::INFINITY, f64::min);
    (least - job.record.radius).abs() <= 0.01
}

/// The limit of the decision file: two holes of nearly one size, so that a side
/// of the wider one stands in the circle of the other one.
fn nearly_one_size(job: &Job, stack: &[Plate]) -> bool {
    let sag = |p: &Plate| p.r * (1.0 - (std::f64::consts::PI / p.sides as f64).cos());
    let mut pairs = cut(job, stack).flat_map(|a| cut(job, stack).map(move |b| (a, b)));
    pairs.any(|(a, b)| a.r - b.r > 1e-9 && a.r - b.r <= 0.01 + sag(a).max(sag(b)))
}

fn judged(job: &Job, v: &Verdicts) -> Vec<String> {
    let [before, after] = stacks(job).map(|s| (is_wrong(job, &s), names_the_narrowest(job, &s), nearly_one_size(job, &s)));
    let mut bad = Vec::new();
    if v.first.is_none() && v.post.is_some() != v.fresh.is_some() {
        bad.push("the post and a new generation do not agree".to_owned());
    }
    let mut check = |when: &str, (wrong, named, near): (bool, bool, bool), held: Option<&String>| {
        let allowed = if wrong { named && held.is_none() } else { near && held.is_some() };
        if wrong != held.is_some() && !allowed {
            bad.push(format!("{when}: {}", held.map_or("a wrong tap posts", |w| w.as_str())));
        }
    };
    check("generated", before, v.first.as_ref());
    check("generated again", after, v.fresh.as_ref());
    // A tap that was refused stays refused until it is generated again.
    if v.first.is_none() {
        check("at the post after the change", after, v.post.as_ref());
    } else if v.post.is_none() {
        bad.push("a refused tap posts after a change, with no new generation".to_owned());
    }
    bad
}

#[test]
fn the_post_and_a_new_generation_agree_on_random_stacks() {
    let jobs: u64 = std::env::var("CAMCRAFT_TAP_BODY_JOBS").ok().and_then(|v| v.parse().ok()).unwrap_or(48);
    let lanes = 4;
    let rows: Vec<(u64, Job, Verdicts)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..lanes)
            .map(|lane| {
                s.spawn(move || {
                    let mine = (1..=jobs).filter(|n| n % lanes == lane).map(|n| (n, draw(n)));
                    mine.map(|(n, job)| (n, job.clone(), run(&job))).collect::<Vec<_>>()
                })
            })
            .collect();
        work.into_iter().flat_map(|l| l.join().expect("a lane")).collect()
    });
    if let Ok(file) = std::env::var("CAMCRAFT_TAP_BODY_LEDGER") {
        let word = |w: &Option<String>| if w.is_some() { "held" } else { "posts" };
        let line = |(n, job, v): &(u64, Job, Verdicts)| {
            let [before, after] = stacks(job).map(|s| if is_wrong(job, &s) { "wrong" } else { "right" });
            let how = format!("{:?}", job.later);
            let how = how.split('(').next().unwrap_or("").to_owned();
            let source = if job.source.is_some() { "plate" } else { "stock" };
            format!("{n}\t{}\t{how}\t{source}\t{before}\t{}\t{after}\t{}\t{}\t{:?}\t{}\t{}", job.plates.len(), word(&v.first), word(&v.post), word(&v.fresh), judged(job, v), names_the_narrowest(job, &stacks(job)[1]), nearly_one_size(job, &stacks(job)[1]))
        };
        std::fs::write(file, rows.iter().map(line).collect::<Vec<_>>().join("\n")).expect("the ledger");
    }
    let wrong = rows.iter().filter(|(_, job, _)| is_wrong(job, &stacks(job)[1])).count();
    assert!(wrong * 10 > rows.len() && wrong * 10 < rows.len() * 9, "the two sides are drawn: {wrong} of {}", rows.len());
    let bad: Vec<String> = rows.iter().flat_map(|(n, job, v)| judged(job, v).into_iter().map(move |b| format!("job {n}: {b}\n  {job:?}"))).collect();
    assert!(bad.is_empty(), "{} of {} jobs:\n{}", bad.len(), rows.len(), bad.join("\n"));
}
