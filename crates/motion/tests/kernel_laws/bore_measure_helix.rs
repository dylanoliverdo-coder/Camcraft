//! #4889: the readings of the wall at each height and of a helix on it, parts
//! of the independent measure of a Bore path (`bore_measure.rs`).
//! Provenance: our own tests; a disc whose centre is on a circle about the axis
//! reaches farthest along the ray through its centre (plane geometry).

use super::super::circular_measure::{Job, Piece};
use super::Rule;
use std::f64::consts::{PI, TAU};

const RAYS: usize = 3600;
/// The heights between the bottom and the top where the wall is read.
const HEIGHTS: usize = 24;

#[derive(Clone, Debug, Default)]
pub struct Turns {
    /// Over and short of the wall at the worst height (mm).
    pub over: f64,
    pub short: f64,
    /// The unbroken runs of helix arcs, and the moves that stand between the first one and the last circle.
    pub helices: usize,
    pub between: usize,
    /// The largest drop for one turn of an arc, and the most depth that one ray takes from one turn to the next.
    pub pitch: f64,
    pub bite: f64,
    /// The turns at the depth of the floor on the wall.
    pub circles: f64,
    /// The height where the helix starts, and the lowest feed before it.
    pub start: Option<f64>,
    pub before: f64,
    /// Breaks of the direction of more than 0.5 deg with the cutter at the wall, under the top of the stock.
    pub marks: usize,
    /// Straight feeds down that end under the top.
    pub vertical: usize,
    pub wrong_hand: usize,
    /// Feeds that are not the cut feed, or not the plunge feed on a straight way down.
    pub wrong_feed: usize,
}

/// The tip height and the reach along the ray `a` (rad) of each feed that can be the farthest there: its two ends, and
/// the place of an arc in the direction of the ray.
fn passes(all: &[Piece], a: f64, r: f64) -> Vec<(f64, f64)> {
    let u = [a.cos(), a.sin()];
    let mut out = Vec::new();
    for p in all.iter().filter(|p| !p.rapid) {
        let mut one = |t: f64| {
            let q = p.at(t);
            let (along, across) = (q[0] * u[0] + q[1] * u[1], q[0] * u[1] - q[1] * u[0]);
            if across.abs() < r {
                out.push((q[2], along + (r * r - across * across).sqrt()));
            }
        };
        one(0.0);
        one(1.0);
        if let Some((c, _, s)) = p.arc {
            let from = (p.a[1] - c[1]).atan2(p.a[0] - c[0]);
            let t = ((a - from) * s.signum()).rem_euclid(TAU) / s.abs();
            if t < 1.0 {
                one(t);
            }
        }
    }
    out
}

/// The highest stock over the hole itself.
pub fn over_hole(j: &Job) -> f64 {
    let at = |i: usize, k: usize| {
        let (rho, a) = (j.bore * i as f64 / 40.0, k as f64 / 180.0 * TAU);
        j.height(rho * a.cos(), rho * a.sin())
    };
    (0..=40).flat_map(|i| (0..180).filter_map(move |k| at(i, k))).fold(f64::NEG_INFINITY, f64::max)
}

pub fn turns(all: &[Piece], j: &Job) -> Turns {
    let top = over_hole(j);
    let flute = j.bands.first().map_or(f64::INFINITY, |b| b.1);
    let mut r = Turns { over: f64::NEG_INFINITY, short: f64::NEG_INFINITY, before: f64::INFINITY, ..Turns::default() };
    let low = j.floor.max(j.bottom);
    for k in 0..RAYS {
        let a = (k as f64 + 0.37) / RAYS as f64 * TAU;
        let at = passes(all, a, j.r);
        r.over = at.iter().filter(|(z, _)| *z < top - 1e-6).fold(r.over, |o, (_, x)| o.max(x - j.wall()));
        for i in 0..=HEIGHTS {
            let h = low + (top - low) * (i as f64 / HEIGHTS as f64).clamp(1e-4, 1.0 - 1e-4);
            let far = at.iter().filter(|(z, _)| *z <= h + 1e-9 && h <= z + flute + 1e-9).map(|(_, x)| *x).fold(0.0, f64::max);
            r.short = r.short.max(j.wall() - far);
        }
        // The depth from one turn on the wall to the next one, from the top of the stock down.
        let mut on: Vec<f64> = at.iter().filter(|(z, x)| *z < top && (x - j.wall()).abs() < 0.01).map(|(z, _)| *z).collect();
        on.sort_by(|a, b| b.total_cmp(a));
        let mut above = top;
        for z in on {
            r.bite = r.bite.max(above - z);
            above = z;
        }
    }
    let near_wall = |q: [f64; 3]| q[0].hypot(q[1]) >= j.rc() - 0.05f64.min(0.25 * j.rc());
    let down = |p: &Piece| !p.rapid && p.arc.is_some() && p.b[2] < p.a[2] - 1e-9;
    let circle = |p: &Piece| !p.rapid && p.flat() && p.on_wall(j) && (p.a[2] - j.floor).abs() < 1e-6;
    let first = all.iter().position(down);
    let last = all.iter().rposition(circle);
    for (i, p) in all.iter().enumerate() {
        if down(p) {
            r.helices += usize::from(i == 0 || !down(&all[i - 1]));
            r.pitch = r.pitch.max(p.arc.map_or(0.0, |(_, _, s)| (p.a[2] - p.b[2]) / s.abs() * TAU));
            r.wrong_hand += usize::from(p.arc.is_some_and(|(_, _, s)| (s > 0.0) != j.climb));
        } else if circle(p) {
            r.circles += p.arc.map_or(0.0, |(_, _, s)| s.abs() / TAU);
        } else if first.is_some_and(|f| i > f) && last.is_some_and(|l| i < l) {
            r.between += 1;
        }
        if first.is_none_or(|f| i < f) && !p.rapid {
            r.before = r.before.min(p.a[2]).min(p.b[2]);
        }
        let straight = p.xy_len() < 1e-9 && p.b[2] < p.a[2];
        r.wrong_feed += usize::from(!p.rapid && (p.feed - if straight { j.plunge_feed } else { j.feed }).abs() > 1e-6);
        r.vertical += usize::from(!p.rapid && p.xy_len() < 1e-9 && p.b[2] < p.a[2] && p.b[2] < top - 1e-6);
        let Some(n) = all.get(i + 1).filter(|n| !p.rapid && !n.rapid && p.xy_len() > 1e-9 && n.xy_len() > 1e-9) else { continue };
        let turn = (n.heading(0.0) - p.heading(1.0) + PI).rem_euclid(TAU) - PI;
        r.marks += usize::from(near_wall(p.b) && p.b[2] < top - 1e-6 && turn.abs().to_degrees() > 0.5);
    }
    r.start = first.map(|f| all[f].a[2]);
    r
}

impl Turns {
    pub fn problems(&self, j: &Job, rule: Rule) -> Vec<&'static str> {
        let mut bad = vec![("wall at a height", self.over > 0.002 || self.short > 0.002), ("mark on the wall", self.marks > 0)];
        if matches!(rule, Rule::RingsByHelix { .. }) {
            bad.push(("feeds of the entry", self.wrong_feed > 0));
        }
        if let Rule::Helix { pitch, circles } = rule {
            bad.extend([
                ("not one helix", self.helices != 1 || self.between > 0),
                ("pitch", self.pitch > pitch + 1e-6 || self.bite > pitch + 1e-3),
                ("circles", (self.circles - circles as f64).abs() > 1e-6),
                ("helix start", self.start.is_none_or(|z| z < over_hole(j) - 1e-6) || self.before < over_hole(j) - 1e-6),
                ("straight down", self.vertical > 0),
                ("hand", self.wrong_hand > 0),
            ]);
        }
        bad.into_iter().filter(|(_, b)| *b).map(|(n, _)| n).collect()
    }
    pub fn line(&self) -> String {
        format!(
            "wall at each height +{:.4}/-{:.4} | helices {} between {} pitch {:.4} bite {:.4} circles {:.3} start {:?} before {:.3} | marks {} vertical {} hand {}",
            self.over, self.short, self.helices, self.between, self.pitch, self.bite, self.circles, self.start, self.before, self.marks, self.vertical, self.wrong_hand
        )
    }
}
