//! #4889: the measure of a Bore path goes red on a broken path. One good helix
//! in a hole of 16 mm with a flat mill of 10 mm and one good ladder, and one
//! change at a time: each must be named by the measure, and the good paths are
//! clean. The readings of the old planner are recorded beside them: its faults
//! must be found before the measure may call another path good.
//!
//! Gate map (#4889): covers the test helper `kernel_laws/bore_measure`, and
//! reads camcraft_motion::machining2d::bore (the old planner).
//! Provenance: our own tests.

use super::bore_measure::{BoreReport, Hole, Rule, measure_bore};
use super::circular_measure::{Job, Patch};
use super::circular_measure_tests as ladder;
use camcraft_cl::cl::{ArcMove, ArcPlane, Move, MoveKind};
use camcraft_cl::geo2d::Point2;
use camcraft_cl::geometry::Point3;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{BoreHole, BoreParams, BoreStrategy, bore};

const CLEAR: f64 = 40.0;
const FEED: f64 = 1200.0;
const C: [f64; 2] = [31.0, -4.0];

/// A hole of 16 mm through a block of 20 mm, the tip 1 mm under it, at a pitch of 1 mm.
pub(super) fn hole() -> Hole {
    let job = Job {
        c: C,
        bore: 8.0,
        leave: 0.0,
        r: 5.0,
        stock: [-100.0, -100.0, 100.0, 100.0],
        top: 20.0,
        bottom: 0.0,
        patches: Vec::new(),
        floor: -1.0,
        stepdown: 5.0,
        feed: FEED,
        plunge_feed: 300.0,
        clearance: CLEAR,
        climb: true,
        plunge_r: 5.0,
        helix_deg: 3.0,
        slot_mm: 3.0,
        contact: 180.0,
        wall_stock: 0.2,
        jaws: Vec::new(),
        bands: vec![(0.0, 22.0, 5.0), (22.0, 62.0, 5.0), (62.0, 100.0, 22.0)],
    };
    Hole { job, rule: Rule::Helix { pitch: 1.0, circles: 1 } }
}

/// The numbers of a hand-made helix; each test changes one of them.
#[derive(Clone)]
struct Hand {
    c: [f64; 2],
    /// The radius of the helix and of the circles at the bottom.
    rc: f64,
    rb: f64,
    pitch: f64,
    /// The heights of the start and of the tip, and the drop that the last arc leaves out.
    start: f64,
    tip: f64,
    /// Half circles at the bottom.
    halves: usize,
    feed: f64,
    ccw: bool,
    /// The way off: by an arc, straight to the axis, or none (up from the wall).
    off: Option<bool>,
    /// A lift out of the helix and back after this arc.
    lift: Option<usize>,
}

impl Hand {
    fn good() -> Self {
        Self { c: C, rc: 3.0, rb: 3.0, pitch: 1.0, start: 20.5, tip: -1.0, halves: 2, feed: FEED, ccw: true, off: Some(true), lift: None }
    }
    fn moves(&self) -> Vec<Move> {
        let (mut at, mut out) = ([0.0, 0.0, CLEAR], Vec::new());
        let mut go = |to: [f64; 3], feed: Option<f64>, centre: Option<f64>| {
            let p = |q: [f64; 3]| Point3::new(q[0] + self.c[0], q[1] + self.c[1], q[2]);
            let arc = centre.map(|x| ArcMove { center: Point2::new(x + self.c[0], self.c[1]), ccw: self.ccw, plane: ArcPlane::Xy });
            out.push(Move { arc, ..Move::new(if feed.is_some() { MoveKind::Feed } else { MoveKind::Rapid }, p(at), p(to), feed) });
            at = to;
        };
        let f = Some(self.feed);
        let n = (2.0 * (self.start - self.tip) / self.pitch).round() as usize;
        let side = |k: usize| if (n - k).is_multiple_of(2) { 1.0 } else { -1.0 };
        let s = side(0);
        go([s * 1.5, 0.0, CLEAR], None, None);
        go([s * 1.5, 0.0, self.start], None, None);
        go([s * self.rc, 0.0, self.start], f, Some(s * 0.5 * (self.rc + 1.5)));
        for k in 1..=n {
            let z = self.start - 0.5 * self.pitch * k as f64;
            go([side(k) * self.rc, 0.0, z], f, Some(0.0));
            if self.lift == Some(k) {
                go([side(k) * self.rc, 0.0, CLEAR], None, None);
                go([side(k) * self.rc, 0.0, z], None, None);
            }
        }
        for k in 1..=self.halves {
            go([if k % 2 == 1 { -self.rb } else { self.rb }, 0.0, self.tip], f, Some(0.0));
        }
        let end = if self.halves % 2 == 1 { -1.0 } else { 1.0 };
        match self.off {
            Some(true) => go([end * 1.5, 0.0, self.tip + 0.5], f, Some(end * 0.5 * (self.rb + 1.5))),
            Some(false) => go([0.0, 0.0, self.tip], f, None),
            None => {}
        }
        let x = match self.off {
            Some(true) => end * 1.5,
            Some(false) => 0.0,
            None => end * self.rb,
        };
        go([x, 0.0, CLEAR], None, None);
        out
    }
}

fn read(moves: &[Move], holes: &[Hole]) -> BoreReport {
    let r = measure_bore(moves, holes);
    eprintln!("{:?} {}", r.problems(holes), r.line());
    r
}

fn red(why: &str, moves: &[Move], holes: &[Hole], name: &str) {
    let r = read(moves, holes);
    assert!(r.has(holes, name), "{why}: '{name}' was not named: {:?} {}", r.problems(holes), r.line());
}

fn hand(edit: impl Fn(&mut Hand)) -> Vec<Move> {
    let mut h = Hand::good();
    edit(&mut h);
    h.moves()
}

#[test]
fn the_good_helix_and_the_good_ladder_are_clean() {
    let h = [hole()];
    let r = read(&Hand::good().moves(), &h);
    assert_eq!(r.problems(&h), Vec::<String>::new());
    let t = &r.holes[0].1;
    assert!((t.pitch - 1.0).abs() < 1e-9 && (t.bite - 1.0).abs() < 1e-3 && t.start == Some(20.5), "{}", r.line());
    let spring = [Hole { rule: Rule::Helix { pitch: 1.0, circles: 2 }, ..hole() }];
    assert_eq!(read(&hand(|h| h.halves = 4), &spring).problems(&spring), Vec::<String>::new());
    let other = [Hole { job: Job { climb: false, ..hole().job }, ..hole() }];
    let mirrored: Vec<Move> = hand(|h| h.ccw = false);
    assert_eq!(read(&mirrored, &other).problems(&other), Vec::<String>::new());
    // A ladder with its last level under the stock, and one level more that cuts only air.
    let through = [Hole { job: Job { floor: -1.0, stepdown: 6.0, ..ladder::job() }, rule: Rule::Rings }];
    assert_eq!(read(&ladder::path(&[5.0, -1.0], 1.0, &ladder::stations()), &through).problems(&through), Vec::<String>::new());
    red("a level in the air", &ladder::path(&[5.0, 0.0, -1.0], 1.0, &ladder::stations()), &through, "air level");
    red("a bite over the stepdown", &ladder::path(&[3.0, -1.0], 1.0, &ladder::stations()), &through, "bite");
}

#[test]
fn each_broken_helix_goes_red() {
    let h = [hole()];
    let flute = |hi: f64| [Hole { job: Job { bands: vec![(0.0, hi, 5.0), (hi, 100.0, 4.0)], ..hole().job }, ..hole() }];
    red("a helix 0.01 too large", &hand(|h| h.rc = 3.01), &h, "wall at a height");
    red("a helix 0.01 too small over a short flute", &hand(|h| h.rc = 2.99), &flute(10.0), "wall at a height");
    red("circles 0.01 too small", &hand(|h| h.rb = 2.99), &h, "wall");
    red("twice the pitch", &hand(|h| (h.pitch, h.start) = (2.0, 21.0)), &h, "pitch");
    red("twice the pitch is too steep", &hand(|h| (h.pitch, h.start) = (2.0, 21.0)), &h, "steep");
    red("a turn deeper than the flute", &hand(|_| ()), &flute(0.9), "flute");
    red("no circle at the bottom", &hand(|h| h.halves = 0), &h, "circles");
    red("half a circle", &hand(|h| h.halves = 1), &h, "circles");
    red("a spring pass that the job does not ask for", &hand(|h| h.halves = 4), &h, "circles");
    red("straight from the wall to the axis", &hand(|h| h.off = Some(false)), &h, "mark on the wall");
    red("a lift from the wall", &hand(|h| h.off = None), &h, "wall mark");
    red("a start in the stock", &hand(|h| h.start = 19.5), &h, "helix start");
    red("a rapid into the stock", &hand(|h| h.start = 19.5), &h, "rapid");
    red("the plunge feed", &hand(|h| h.feed = 300.0), &h, "feeds");
    red("a tip that is too deep", &hand(|h| (h.tip, h.start) = (-2.0, 20.5)), &h, "below floor");
    red("a tip that is not deep enough", &hand(|h| (h.tip, h.start) = (0.0, 20.5)), &h, "floor level");
    red("the wrong hand", &hand(|h| h.ccw = false), &h, "hand");
    red("two helices", &hand(|h| h.lift = Some(9)), &h, "not one helix");
    red("the shank", &Hand::good().moves(), &[Hole { job: Job { bands: vec![(0.0, 15.0, 5.0), (15.0, 100.0, 6.0)], ..hole().job }, ..hole() }], "band");
    red("steel under the hole", &Hand::good().moves(), &[Hole { job: Job { jaws: vec![[21.0, -14.0, -9.0, 41.0, 6.0, -0.5]], ..hole().job }, ..hole() }], "jaw");
    red("steel beside the hole", &Hand::good().moves(), &[Hole { job: Job { jaws: vec![[38.9, -14.0, -9.0, 61.0, 6.0, 0.0]], ..hole().job }, ..hole() }], "jaw");
    red("a rib over the hole", &Hand::good().moves(), &[Hole { job: Job { patches: vec![Patch::Box([36.0, -20.0, 60.0, 20.0], 22.0)], ..hole().job }, ..hole() }], "helix start");
    let vertical: Vec<Move> = Hand::good().moves().into_iter().map(|m| if m.kind == MoveKind::Rapid && m.to.z < m.from.z { Move { kind: MoveKind::Feed, feed: Some(FEED), to: Point3::new(m.to.x, m.to.y, 19.0), ..m } } else { m }).collect();
    red("a feed straight down into the stock", &vertical, &h, "straight down");
}

#[test]
fn a_core_and_a_second_hole_are_read() {
    let wide = |r: f64, z: f64| Hole { job: Job { bore: 15.0, patches: vec![Patch::Disc([C[0], C[1], r], z)], ..hole().job }, ..hole() };
    let path = hand(|h| (h.rc, h.rb) = (10.0, 10.0));
    let core = [Hole { job: Job { bore: 15.0, ..hole().job }, ..hole() }];
    red("a core of 5 mm radius", &path, &core, "floor left");
    red("a drill that is too thin", &path, &[wide(4.9, 0.0)], "floor left");
    red("a drill that is too short", &path, &[wide(6.0, 1.0)], "floor left");
    assert!(!read(&path, &[wide(5.1, 0.0)]).has(&[wide(5.1, 0.0)], "floor left"));
    let two = [hole(), Hole { job: Job { c: [71.0, 30.0], ..hole().job }, ..hole() }];
    let join = |a: Vec<Move>, b: Vec<Move>| {
        let mut out = a;
        out.push(Move::new(MoveKind::Rapid, out[out.len() - 1].to, b[0].from, None));
        out.extend(b);
        out
    };
    let at = |c: [f64; 2]| hand(|h| h.c = c);
    assert_eq!(read(&join(at(C), at([71.0, 30.0])), &two).problems(&two), Vec::<String>::new());
    red("the other order", &join(at([71.0, 30.0]), at(C)), &two, "order of the holes");
    red("the second hole at the axis of the first", &join(at(C), at(C)), &two, "no cut");
    red("the second hole 0.01 beside its axis", &join(at(C), at([71.01, 30.0])), &two, "wall");
    let mut low = join(at(C), at([71.0, 30.0]));
    let k = low.iter().skip(2).position(|m| m.kind == MoveKind::Rapid && m.to.x != m.from.x).map(|k| k + 2).expect("the traverse");
    (low[k - 1].to.z, low[k].from.z, low[k].to.z) = (25.0, 25.0, 25.0);
    red("a low traverse", &low, &two, "low rapid");
}

/// One hole of the old planner about the axis, with the numbers of its page.
fn old(d: f64, strategy: BoreStrategy, stepdown: f64, mouth: f64, stock: f64, floor: f64, run: f64) -> (BoreReport, Vec<Hole>) {
    let mut links = Links::PLANAR;
    (links.approach.stock_top, links.approach.center_cutting) = (Some(stock), true);
    let at = BoreHole { xy: Point2::new(0.0, 0.0), radius: 0.5 * d, top_z: mouth, floor_z: floor, through: run > 0.0, stepped: false };
    let p = BoreParams {
        holes: vec![at],
        tool_diameter: 10.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown,
        through_allowance: run,
        clearance_z: CLEAR,
        retract_z: None,
        feed: FEED,
        plunge_feed: 300.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        strategy,
        links,
    };
    let rule = match strategy {
        BoreStrategy::Rings => Rule::Rings,
        BoreStrategy::Helical { spring_pass } => Rule::Helix { pitch: stepdown, circles: 1 + usize::from(spring_pass) },
    };
    let holes = vec![Hole { job: Job { c: [0.0, 0.0], bore: 0.5 * d, top: stock, floor: floor - run, stepdown, contact: 125.0, ..hole().job }, rule }];
    let path = bore(&p).unwrap_or_else(|e| panic!("{e}"));
    let r = measure_bore(&path.moves, &holes);
    eprintln!("old | D{d} {strategy:?} | {:?} {}", r.problems(&holes), r.line());
    (r, holes)
}

/// The faults of the old planner, each found by the measure: the corner and the lift on the wall and the slot on each
/// level, the last level in the air and the corner at the bottom of the helix. A rapid into stock over the mouth is
/// found too.
#[test]
fn the_faults_of_the_old_planner_are_found() {
    let (r, h) = old(20.0, BoreStrategy::Rings, 5.0, 20.0, 20.0, 8.0, 0.0);
    assert!(["wall corner", "wall mark", "slot", "wall stock"].iter().all(|n| r.has(&h, n)), "{:?}", r.problems(&h));
    assert_eq!((r.holes[0].0.wall_breaks, r.holes[0].0.wall_verticals), (3, 3));
    let (r, h) = old(16.0, BoreStrategy::Rings, 5.0, 20.0, 20.0, 0.0, 1.0);
    assert!(r.has(&h, "air level"), "{:?}", r.problems(&h));
    // The plain plan of the kernel, which is not told of stock over the mouth: a path with a rapid into it. The application
    // tells it since #9019.
    let (r, h) = old(20.0, BoreStrategy::Rings, 5.0, 20.0, 25.0, 8.0, 0.0);
    assert!(r.has(&h, "rapid"), "{:?}", r.problems(&h));
    for spring_pass in [false, true] {
        let (r, h) = old(16.0, BoreStrategy::Helical { spring_pass }, 1.0, 20.0, 20.0, 0.0, 1.0);
        assert_eq!(r.problems(&h), ["wall corner", "lines", "mark on the wall"].map(|n| format!("hole 0: {n}")), "the corner is its one fault");
        assert_eq!(r.holes[0].1.marks, 1);
    }
}
