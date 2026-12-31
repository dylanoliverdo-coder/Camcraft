//! #4889: the independent measure of a Bore toolpath. It reads the jobs of the
//! holes and the EMITTED MOVES only: it calls no recipe, no planner and no
//! function of the kernel. The moves are split into the holes by their places,
//! each hole is read by the measure of a round pocket (`circular_measure`), and
//! what that one cannot see is read here and in `bore_measure_helix.rs`: the
//! wall at each height, the helix and its turns, the circles at the bottom.
//! Provenance: our own tests; the reach of a disc on a ray and the drop of a
//! helix for each turn are plane geometry.

#![allow(dead_code)] // the helper serves two test roots; each reads a part of it

use super::circular_measure::{Job, Piece, Report, measure_under, pieces};
use camcraft_cl::cl::{Move, MoveKind};

#[path = "bore_measure_helix.rs"]
mod helix;
pub use helix::Turns;

/// What a Bore must do in one hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// Levels, each cleared from the centre to the wall.
    Rings,
    /// The same, each level entered by a helix of at most this angle (degrees) at the cut feed.
    RingsByHelix { deg: f64 },
    /// One helix on the wall of this drop for each turn, then this many circles at the bottom.
    Helix { pitch: f64, circles: usize },
}

/// One hole as the measure knows it. `job.floor` is the lowest place of the tip, `job.bottom` the bottom of the stock,
/// `job.top` the top of the stock over the hole.
#[derive(Clone, Debug)]
pub struct Hole {
    pub job: Job,
    pub rule: Rule,
}

impl Hole {
    /// The job of a round pocket that reads this hole: a helix on the wall is the cut, so it runs at the cut feed, its
    /// angle is that of the pitch, nothing may go straight down, and the whole wall is its stock.
    fn as_circular(&self) -> Job {
        let j = self.job.clone();
        match self.rule {
            Rule::Rings => j,
            Rule::RingsByHelix { deg } => Job { helix_deg: deg, plunge_r: 0.0, ..j },
            Rule::Helix { pitch, .. } => Job {
                helix_deg: pitch.atan2(std::f64::consts::TAU * j.rc()).to_degrees(),
                // The replay reads a bite of up to one step of its own too much; `Turns::bite` reads it on rays.
                stepdown: pitch + 0.3,
                plunge_feed: j.feed,
                plunge_r: 0.0,
                slot_mm: f64::INFINITY,
                contact: 360.0,
                wall_stock: f64::INFINITY,
                ..j
            },
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BoreReport {
    /// The hole of each group of moves, in the order cut.
    pub order: Vec<usize>,
    /// Each hole in the order of the job.
    pub holes: Vec<(Report, Turns)>,
    pub time_s: f64,
    pub rapid_mm: f64,
    /// Rapids across under the clearance plane, anywhere on the path.
    pub low_across: usize,
}

/// The moves of each hole in the order cut: a new group starts with a rapid across to another hole.
fn split(moves: &[Move], holes: &[Hole]) -> Vec<(usize, Vec<Move>)> {
    let across = |m: &Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9;
    let nearest = |m: &Move| {
        let far = |h: &Hole| (m.to.x - h.job.c[0]).hypot(m.to.y - h.job.c[1]) - h.job.bore;
        (0..holes.len()).min_by(|a, b| far(&holes[*a]).total_cmp(&far(&holes[*b]))).unwrap_or(0)
    };
    let mut out: Vec<(usize, Vec<Move>)> = Vec::new();
    for m in moves {
        let at = nearest(m);
        match out.last_mut() {
            Some((k, group)) if *k == at || !across(m) => group.push(*m),
            _ => out.push((at, vec![*m])),
        }
    }
    out
}

/// The readings of the whole path.
pub fn measure_bore(moves: &[Move], holes: &[Hole]) -> BoreReport {
    let mut r = BoreReport::default();
    let groups = split(moves, holes);
    r.order = groups.iter().map(|(k, _)| *k).collect();
    for (k, h) in holes.iter().enumerate() {
        let mine: Vec<Move> = groups.iter().filter(|(i, _)| *i == k).flat_map(|(_, g)| g.clone()).collect();
        let job = h.as_circular();
        let one = measure_under(&mine, &job, if matches!(h.rule, Rule::Helix { .. }) { helix::over_hole(&job) } else { f64::INFINITY });
        r.time_s += one.time_s;
        r.rapid_mm += one.rapid_mm;
        r.low_across += one.low_across;
        let all: Vec<Piece> = pieces(&mine, job.c);
        r.holes.push((one, helix::turns(&all, &job)));
    }
    r
}

impl BoreReport {
    /// The name of each reading that is not as it must be, with the hole: none for a good path.
    pub fn problems(&self, holes: &[Hole]) -> Vec<String> {
        let mut out = Vec::new();
        if self.order != (0..holes.len()).collect::<Vec<_>>() {
            out.push(format!("order of the holes {:?}", self.order));
        }
        for (k, (h, (one, turns))) in holes.iter().zip(&self.holes).enumerate() {
            let job = h.as_circular();
            // The tip may go below the stock, to the floor of the job and no further; there the circle of a helix cuts air.
            let out_of_stock = |n: &&str| match h.rule {
                Rule::Rings => *n == "below floor",
                // `Turns` reads the two feeds of its way down.
                Rule::RingsByHelix { .. } => ["below floor", "feeds"].contains(n),
                Rule::Helix { .. } => ["below floor", "air level"].contains(n),
            };
            let base = one.problems(&job).into_iter().filter(|n| !out_of_stock(n)).chain((one.min_tip < job.floor - 1e-6).then_some("below floor"));
            out.extend(base.chain(turns.problems(&job, h.rule)).map(|n| format!("hole {k}: {n}")));
        }
        out
    }
    /// True when a problem of this name was read in some hole.
    pub fn has(&self, holes: &[Hole], name: &str) -> bool {
        self.problems(holes).iter().any(|p| p.ends_with(&format!(": {name}")) || p.starts_with(name))
    }
    pub fn line(&self) -> String {
        let one = |(r, t): &(Report, Turns)| format!("{} || {}", r.line(), t.line());
        format!("order {:?} {:.1} s, rapid {:.0} mm | {}", self.order, self.time_s, self.rapid_mm, self.holes.iter().map(one).collect::<Vec<_>>().join(" ## "))
    }
}
