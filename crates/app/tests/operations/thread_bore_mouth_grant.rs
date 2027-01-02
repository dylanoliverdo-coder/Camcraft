//! #10167: the grant of a threaded bore is never wider than what was proved for it.
//! A face of the mouth gets one only when all its corners pass, and only to the
//! height where that mouth ends; a facet of an insert bore is read on one circle.
//! Whole jobs: drill, thread, post gate. Each held job here has a real cut.
//!
//! Gate map (M4.4): covers sim::verify (thread_bore, thread_wall), app::operation (thread_rims), app::posting.
//! Lane shape (M4.4): runs in seconds.
//! Provenance: clean-room test fixture constructed with `solid_part` primitives.

use super::thread_bore_upper_feature::run_drilled;
use crate::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::ThreadInsert;
use camcraft_app::thread_mill::thread_mill;

const C: (f64, f64) = (20.0, 20.0);
type Profile = Vec<(f64, f64)>;

/// One closed square body with a hole down `p`: (radius, z), from the top to the bottom.
/// With a `grid` each corner is rounded to it, as in a file with few decimals.
fn body(p: &[(f64, f64)], half: f64, n: usize, grid: f64, f: &mut Vec<Triangle>) {
    let round = |v: f64| if grid > 0.0 { (v / grid).round() * grid } else { v };
    let circle = |c, r, n| circle(c, r, n).into_iter().map(|q| (round(q.0), round(q.1))).collect::<Profile>();
    let p: Profile = p.iter().map(|q| (q.0, round(q.1))).collect();
    let sides = rect(C.0 - half, C.1 - half, C.0 + half, C.1 + half);
    let ((r0, z0), (r1, z1)) = (p[0], p[p.len() - 1]);
    walls(&sides, z1, z0, true, f);
    cap(&sides, Some(&circle(C, r0, n)[..]), z0, true, f);
    cap(&sides, Some(&circle(C, r1, n)[..]), z1, false, f);
    for w in p.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        let (a, b) = (circle(C, ra, n), circle(C, rb, n));
        if za == zb {
            let (wide, slim) = if ra > rb { (&a, &b) } else { (&b, &a) };
            cap(wide, Some(&slim[..]), za, ra > rb, f);
            continue;
        }
        let q = |p: (f64, f64), z: f64| Point3::new(p.0, p.1, z);
        for i in 0..n {
            let j = (i + 1) % n;
            f.push(Triangle::new(q(a[i], za), q(a[j], za), q(b[j], zb)));
            f.push(Triangle::new(q(a[i], za), q(b[j], zb), q(b[i], zb)));
        }
    }
}

struct Job {
    bodies: Vec<(Profile, f64)>,
    corners: usize,
    grid: f64,
    /// Radius of the drill.
    drill: f64,
    /// Record: radius, entry, floor, through.
    hole: (f64, f64, f64, bool),
    /// Mill diameter and shank.
    mill: (f64, f64),
    pitch: f64,
    insert: Option<f64>,
}

impl Job {
    fn m3(p: Profile) -> Self {
        Job { bodies: vec![(p, 20.0)], corners: 96, grid: 0.0, drill: 1.25, hole: (1.25, 20.0, 12.0, true), mill: (1.8, 1.0), pitch: 0.5, insert: None }
    }
    fn m3_sti(bodies: Vec<(Profile, f64)>) -> Self {
        Job { bodies, corners: 96, grid: 0.0, drill: 1.5, hole: (1.5648, 20.0, 12.0, true), mill: (1.8, 1.0), pitch: 0.5, insert: Some(3.0) }
    }
    fn m8_sti(bodies: Vec<(Profile, f64)>) -> Self {
        Job { bodies, corners: 96, grid: 0.0, drill: 4.0, hole: (4.135, 20.0, 12.0, true), mill: (6.0, 4.0), pitch: 1.25, insert: Some(8.0) }
    }
    fn blind(mut self) -> Self {
        self.hole.3 = false;
        self
    }
    /// What holds the post, with a cutting edge of `flute` mm.
    fn gate(&self, flute: f64) -> Vec<String> {
        let mut f = Vec::new();
        for (p, half) in &self.bodies {
            body(p, *half, self.corners, self.grid, &mut f);
        }
        let hi = self.bodies.iter().map(|b| b.0[0].1).fold(f64::NEG_INFINITY, f64::max);
        let lo = self.bodies.iter().map(|b| b.0[b.0.len() - 1].1).fold(f64::INFINITY, f64::min);
        let mut tm = thread_mill(self.mill.0, self.pitch * 1.5, self.pitch * 0.8, flute);
        tm.shank_d = self.mill.1;
        tm.shank_len = 35.0;
        let (radius, entry_z, floor_z, through) = self.hole;
        let hole = Hole { xy: Point2::new(C.0, C.1), radius, entry_z, floor_z, through, stepped: false };
        let insert = self.insert.map(|nominal_diameter| ThreadInsert { nominal_diameter, pitch: self.pitch });
        run_drilled(Mesh::from_facets(f), hi, (self.drill, hi, lo), vec![hole], (tm, self.pitch), None, insert)
    }
}

/// Collects each row that is not as it must be, so that one run shows them all.
#[derive(Default)]
struct Rows(Vec<String>);

impl Rows {
    fn see(&mut self, name: &str, job: &Job, flute: f64, posts: bool) {
        let gate = job.gate(flute);
        if gate.is_empty() != posts {
            self.0.push(format!("{name}, edge {flute}: must post {posts}, held by {:?}", gate.first()));
        }
    }
    fn done(self) {
        assert!(self.0.is_empty(), "{} wrong:\n{}", self.0.len(), self.0.join("\n"));
    }
}

/// A round of 0.72 mm on the entry edge, drawn up to 28 degrees.
fn round() -> Profile {
    [28.0f64, 27.0, 10.0, 0.0]
        .map(|a| (1.25 + 0.72 * (1.0 - a.to_radians().cos()), 20.0 + 0.72 * a.to_radians().sin()))
        .into_iter()
        .chain([(1.25, 12.0)])
        .collect()
}

fn with(mut p: Profile, more: &[(f64, f64)]) -> Profile {
    p.extend_from_slice(more);
    p
}

/// The round ends 0.3 mm over the entry; the drafted wall over it is the part, up to 21 mm.
#[test]
fn a_drafted_wall_over_an_entry_round_is_refused() {
    let drafted = with(vec![(2.0, 32.0), (2.0, 20.988), (1.349, 20.988)], &round());
    let mut rows = Rows::default();
    for flute in [0.5, 15.0] {
        rows.see("drafted wall over a round", &Job::m3(drafted.clone()), flute, false);
        rows.see("the round alone", &Job::m3(round()), flute, true);
    }
    rows.see("drafted wall over a round, blind record", &Job::m3(drafted).blind(), 15.0, false);
    rows.done();
}

/// A drafted wall between the nominal and the major circle of an insert is a wall
/// on both readings: in one body and in two, over a chamfer and over a flat step.
#[test]
fn a_drafted_wall_over_an_insert_bore_is_refused() {
    let m3 = |r: f64, z: f64| vec![(2.0, 32.0), (2.0, z), (r, z), (1.54, 20.04), (1.50, 20.0)];
    let chamfer = || vec![(5.5, 32.0), (5.5, 25.7), (4.23, 25.7), (4.05, 20.04), (4.0, 20.0)];
    let step = || vec![(5.5, 32.0), (5.5, 20.65), (4.14, 20.65), (4.08, 20.0), (4.0, 20.0)];
    let one = |p: Profile, r: f64| vec![(with(p, &[(r, 12.0)]), 20.0)];
    let two = |p: Profile, r: f64| vec![(p, 20.0), (vec![(r, 20.0), (r, 12.0)], 6.0 + r)];
    let mut rows = Rows::default();
    for flute in [0.5, 15.0] {
        rows.see("M3, wall to 22.8", &Job::m3_sti(one(m3(1.62, 22.8), 1.5)), flute, false);
        rows.see("M3, wall to 24.5", &Job::m3_sti(one(m3(1.66, 24.5), 1.5)), flute, false);
        rows.see("M3, two bodies", &Job::m3_sti(two(m3(1.62, 22.8), 1.5)), flute, false);
        rows.see("M8, chamfer", &Job::m8_sti(one(chamfer(), 4.0)), flute, false);
        rows.see("M8, chamfer, two bodies", &Job::m8_sti(two(chamfer(), 4.0)), flute, false);
        rows.see("M8, flat step", &Job::m8_sti(one(step(), 4.0)), flute, false);
        rows.see("M3 straight", &Job::m3_sti(vec![(vec![(1.5, 20.0), (1.5, 12.0)], 20.0)]), flute, true);
        rows.see("M8 straight", &Job::m8_sti(vec![(vec![(4.0, 20.0), (4.0, 12.0)], 20.0)]), flute, true);
    }
    rows.see("M3, wall to 22.8, blind record", &Job::m3_sti(one(m3(1.62, 22.8), 1.5)).blind(), 15.0, false);
    rows.done();
}

/// The bore of an insert with a draft, from the minor circle down to the nominal one. Its
/// wall is proved on the minor circle only, and the cap is read there, as for each other wall.
#[test]
fn a_drafted_insert_bore_is_capped_on_the_circle_that_proved_it() {
    let mut rows = Rows::default();
    for blind in [false, true] {
        let mut see = |name: &str, mut job: Job, drill: f64, posts: bool| {
            (job.drill, job.hole.3) = (drill, !blind);
            rows.see(&format!("{name}, blind {blind}"), &job, 15.0, posts);
        };
        see("M3, 1.61 to 1.495", Job::m3_sti(vec![(vec![(1.61, 20.0), (1.495, 12.0)], 20.0)]), 1.489, false);
        see("M3, straight 1.495", Job::m3_sti(vec![(vec![(1.495, 20.0), (1.495, 12.0)], 20.0)]), 1.489, true);
        see("M8, 4.135 to 4.05", Job::m8_sti(vec![(vec![(4.135, 20.0), (4.05, 12.0)], 20.0)]), 4.04, false);
        see("M8, straight 4.05", Job::m8_sti(vec![(vec![(4.05, 20.0), (4.05, 12.0)], 20.0)]), 4.04, true);
    }
    rows.done();
}

/// Two cuts over a low entry that the rule before this one posted too: a steep cone in
/// one ring over a small chamfer, and the underside of a second body on the mouth.
#[test]
fn a_steep_cone_and_an_underside_over_a_low_entry_are_refused() {
    let low = |p: Profile| {
        let mut j = Job::m3(p);
        j.hole = (1.25, 18.0, 8.0, true);
        j
    };
    let mut rows = Rows::default();
    let cone = low(vec![(1.974, 26.04), (1.29, 20.04), (1.25, 20.0), (1.25, 0.0)]);
    rows.see("cone of 6.5 degrees over a chamfer of 0.04", &cone, 15.0, false);
    for r in [1.25, 1.30] {
        let mut under = low(vec![(1.25, 20.0), (1.25, 0.0)]);
        under.bodies.insert(0, (vec![(r + 0.75, 20.75), (r, 20.0)], 20.0));
        rows.see(&format!("underside of a second body from radius {r}"), &under, 15.0, false);
    }
    let mut long = low(vec![(1.795, 32.045), (1.261, 20.045), (1.254, 20.022), (1.25, 20.0), (1.25, 0.0)]);
    long.hole.1 = 19.0;
    rows.see("cone of 2.5 degrees over a round of 0.045", &long, 15.0, false);
    let mut short = Job { bodies: vec![(vec![(5.028, 20.65), (5.0, 20.0), (5.0, 5.0)], 20.0)], ..low(Vec::new()) };
    (short.drill, short.hole, short.mill, short.pitch, short.insert) = (5.0, (5.1624, 20.0, 5.0, true), (7.2, 4.0), 1.5, Some(10.0));
    rows.see("M10 insert, drafted wall 0.65 high, 2.5 degrees", &short, 2.5, false);
    rows.see("the hole alone", &low(vec![(1.25, 20.0), (1.25, 0.0)]), 15.0, true);
    rows.done();
}

/// Small rounds of insert bores that end in the top face, or in a wide hole, before they
/// lie flat. In a mesh rounded to its decimals slivers of them stand upright by chance.
#[test]
fn a_small_round_of_an_insert_bore_posts() {
    // Nominal size, pitch, corners, grid, rings, height and width of the round, its angle, entry.
    let cases = [
        (2.5, 0.45, 32, 0.01, 10, 0.183, 28.0, 20.0),
        (2.0, 0.4, 64, 0.001, 9, 0.019, 28.0, 19.95),
        (2.5, 0.45, 48, 0.01, 6, 0.047, 90.0, 19.0),
        (2.0, 0.4, 48, 0.0, 4, 0.297, 28.0, 20.0),
        (3.0, 0.5, 96, 0.01, 2, 0.390, 28.0, 20.0),
    ];
    let mut rows = Rows::default();
    for (d, pitch, corners, grid, rings, high, upto, entry) in cases {
        let (r, rho) = (0.5 * d, high / f64::to_radians(upto).sin());
        let mut p: Profile = (0..=rings).rev().map(|k| f64::from(k) / f64::from(rings) * f64::to_radians(upto))
            .map(|a| (r + rho * (1.0 - a.cos()), 20.0 + rho * a.sin())).collect();
        p.push((r, 16.0));
        let drill = r * (std::f64::consts::PI / corners as f64).cos() - 0.005;
        let job = Job { bodies: vec![(p, 20.0)], corners, grid, drill, hole: (r + 0.108_25 * pitch, entry, 16.0, false), mill: (1.44 * r, 0.8 * r), pitch, insert: Some(d) };
        rows.see(&format!("M{d}, {corners} corners, grid {grid}, {rings} rings, round {high}"), &job, 0.5, true);
    }
    rows.done();
}
