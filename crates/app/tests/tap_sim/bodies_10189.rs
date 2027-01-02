//! #10189 with the hole in more than one body: a stack of round plates, one
//! hole through all of them. The post judges the tap again on the bodies as
//! they stand, and its verdict must be the one of a new generation: for a
//! body that comes, moves or goes after the generation, and for none.

use super::*;
use camcraft_app::commands::{DeleteEntity, MarkOperationReviewed, MoveModel};
use camcraft_app::posting;

/// One plate of the stack: its hole and the mesh of its hole.
#[derive(Clone, Copy, Debug)]
pub(super) struct Plate {
    pub hi: f64,
    pub lo: f64,
    /// Radius of the hole.
    pub r: f64,
    /// The sides of the hole, and in how many each side is split.
    pub sides: usize,
    pub split: usize,
    /// The first corner's angle, degrees.
    pub turn: f64,
    /// How far the plate stands off the record's axis along X.
    pub off: f64,
}

pub(super) fn plate(hi: f64, lo: f64, diameter: f64) -> Plate {
    Plate { hi, lo, r: diameter / 2.0, sides: 96, split: 1, turn: 0.0, off: 0.0 }
}

/// A ring (r 18 outside) with the hole of `p`, closed.
pub(super) fn ring(p: &Plate) -> Mesh {
    let mut rim = Vec::new();
    for k in 0..p.sides {
        let at = |k: usize| {
            let a = p.turn.to_radians() + k as f64 * std::f64::consts::TAU / p.sides as f64;
            [p.r * a.cos(), p.r * a.sin()]
        };
        let (a, b) = (at(k), at(k + 1));
        for s in 0..p.split {
            let t = s as f64 / p.split as f64;
            rim.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    let point = |q: [f64; 2], out: bool, z: f64| {
        let f = if out { 18.0 / q[0].hypot(q[1]) } else { 1.0 };
        Point3::new(q[0] * f + p.off, q[1] * f, z)
    };
    let mut f = Vec::new();
    for (k, &a) in rim.iter().enumerate() {
        let b = rim[(k + 1) % rim.len()];
        let mut quad = |p: Point3, q: Point3, r: Point3, s: Point3| f.extend([Triangle::new(p, q, r), Triangle::new(p, r, s)]);
        quad(point(a, true, p.lo), point(b, true, p.lo), point(b, true, p.hi), point(a, true, p.hi));
        quad(point(b, false, p.lo), point(a, false, p.lo), point(a, false, p.hi), point(b, false, p.hi));
        quad(point(a, false, p.hi), point(a, true, p.hi), point(b, true, p.hi), point(b, false, p.hi));
        quad(point(b, false, p.lo), point(b, true, p.lo), point(a, true, p.lo), point(a, false, p.lo));
    }
    Mesh::from_facets(f)
}

/// The change of the document after the tap was generated.
#[derive(Clone, Copy, Debug)]
pub(super) enum Later {
    Nothing,
    Add(Plate),
    /// The body goes to this place along X: 0 is in the stack, 60 mm is beside it.
    Move(usize, f64),
    Remove(usize),
}

/// The M8 tap of a stack.
#[derive(Clone, Debug)]
pub(super) struct Job {
    /// Each body and where it stands along X at the generation.
    pub plates: Vec<(Plate, f64)>,
    /// The body that is the source, or the stock.
    pub source: Option<usize>,
    pub record: Hole,
    pub to: f64,
    pub later: Later,
}

/// What a tap of a stack does, before and after the change. `None` is a
/// program that posts, and `Some` has the reason that holds it.
pub(super) struct Verdicts {
    /// At the generation, before the change.
    pub first: Option<String>,
    /// At the post after the change, with no new generation.
    pub post: Option<String>,
    /// After the change and a new generation.
    pub fresh: Option<String>,
}

fn name(k: usize) -> String {
    format!("plate{k}")
}

pub(super) fn run(job: &Job) -> Verdicts {
    let world = new_world();
    let mut h = History::default();
    let tool = |name: &str| catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, "TAP-M8", tool("TAP-M8")).expect("tap"));
    let bit = Tool { diameter: 6.65, shank_d: 6.65, flute_len: 40.0, ..tool("DR-0680") };
    h.execute(&world, AddTool::new(&world, "DRILL", bit).expect("drill"));
    for (k, (p, x)) in job.plates.iter().enumerate() {
        h.execute(&world, ImportModel::from_mesh(&name(k), ring(p)));
        if *x != 0.0 {
            h.execute(&world, MoveModel::new(&world, &name(k), Location { pos: Point3::new(*x, 0.0, 0.0), ..Location::default() }).expect("place"));
        }
    }
    let at = Location { pos: Point3::new(0.0, 0.0, BOTTOM), ..Location::default() };
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: TOP - BOTTOM }, at);
    h.execute(&world, stock.expect("stock"));
    let ops = [("Drill1", "DRILL", CycleChoice::Drill, Hole { radius: 3.325, floor_z: -4.0, ..job.record }, -4.0), ("Op1", "TAP-M8", CycleChoice::Tap, job.record, job.to)];
    for (op, tool, how, hole, bottom) in ops {
        let mut params = tap_params(hole.radius, Some(bottom));
        if let OpParams::Drill { cycle, holes, .. } = &mut params {
            *cycle = how;
            *holes = vec![hole];
        }
        // The drill ahead opens the stock only: the tap is what is judged.
        let src = job.source.filter(|_| op == "Op1").map_or(SrcRef::Stock, |k| SrcRef::Entity(name(k)));
        h.execute(&world, CreateOperation::new(&world, op, tool, src, params).unwrap_or_else(|e| panic!("create {op}: {e}")));
    }
    let generate = |h: &mut History| {
        for op in ["Drill1", "Op1"] {
            h.execute(&world, GenerateOperation::new(&world, op).unwrap_or_else(|e| panic!("generate {op}: {e}: {job:?}")));
        }
    };
    let post = || posting::post_setup_unwritten(&world).err();
    generate(&mut h);
    let first = post();
    match job.later {
        Later::Nothing => {}
        Later::Add(p) => {
            h.execute(&world, ImportModel::from_mesh("added", ring(&p)));
        }
        Later::Move(k, x) => {
            h.execute(&world, MoveModel::new(&world, &name(k), Location { pos: Point3::new(x, 0.0, 0.0), ..Location::default() }).expect("move"));
        }
        Later::Remove(k) => {
            h.execute(&world, DeleteEntity::new(&world, &name(k)).expect("delete"));
        }
    }
    // A moved part asks for a look at each operation. The user gives it, so
    // the check of the bodies is what stands between the tap and the program.
    for op in ["Drill1", "Op1"] {
        if let Ok(c) = MarkOperationReviewed::new(&world, op) {
            h.execute(&world, c);
        }
    }
    let after = post();
    generate(&mut h);
    Verdicts { first, post: after, fresh: post() }
}

fn record(radius: f64, floor_z: f64) -> Hole {
    Hole { floor_z, ..hole(radius) }
}

fn held(what: &str, why: Option<&String>) {
    let why = why.unwrap_or_else(|| panic!("{what}: the program posts"));
    assert!(why.contains("Op1") && why.contains("cuts past the finish surface"), "{what}: {why}");
    assert!(why.contains("stop it above a smaller hole"), "{what}: the ways round: {why}");
}

#[test]
fn a_plate_with_a_smaller_hole_added_after_the_tap_is_refused_at_the_post() {
    for (up, low, radius, floor) in [(6.8, 6.7, 3.4, 4.0), (6.8, 6.7, 4.0, 4.0), (8.0, 7.0, 4.0, 4.0)] {
        for source in [None, Some(0)] {
            let what = format!("{up} over {low}, record {radius}, source {source:?}");
            let plates = vec![(plate(TOP, 12.0, up), 0.0)];
            let v = run(&Job { plates, source, record: record(radius, floor), to: 4.0, later: Later::Add(plate(12.0, BOTTOM, low)) });
            assert_eq!(v.first, None, "{what}: one plate posts");
            held(&format!("{what}, at the post"), v.post.as_ref());
            held(&format!("{what}, generated again"), v.fresh.as_ref());
        }
    }
}

#[test]
fn a_tap_through_two_plates_with_one_hole_posts() {
    for (radius, floor) in [(3.4, 4.0), (4.0, 12.0), (4.0, 4.0)] {
        for source in [None, Some(0), Some(1)] {
            let plates = vec![(plate(TOP, 12.0, 6.8), 0.0), (plate(12.0, BOTTOM, 6.8), 0.0)];
            let v = run(&Job { plates, source, record: record(radius, floor), to: 4.0, later: Later::Nothing });
            assert_eq!((v.first, v.fresh), (None, None), "record {radius} to {floor}, source {source:?}");
        }
    }
}

#[test]
fn a_plate_that_makes_the_source_the_smaller_hole_is_refused_at_the_post() {
    // The lower plate is the source and its 6.7 mm hole is the own wall. The
    // plate that comes over it has the wider hole, so the source is now the
    // metal that is cut, and no kept part is.
    let job = |later| Job { plates: vec![(plate(12.0, BOTTOM, 6.7), 0.0), (plate(TOP, 12.0, 6.8), 60.0)], source: Some(0), record: record(4.0, 4.0), to: 4.0, later };
    let v = run(&job(Later::Nothing));
    assert_eq!((v.first, v.fresh), (None, None), "the plate beside the stack is not in it");
    let v = run(&job(Later::Move(1, 0.0)));
    assert_eq!(v.first, None);
    held("moved into the stack", v.post.as_ref());
    held("generated again", v.fresh.as_ref());
}

#[test]
fn a_plate_that_goes_away_leaves_a_tap_that_posts() {
    let plates = vec![(plate(TOP, 12.0, 6.8), 0.0), (plate(12.0, BOTTOM, 6.8), 0.0)];
    let v = run(&Job { plates, source: None, record: record(4.0, 4.0), to: 4.0, later: Later::Remove(1) });
    assert_eq!((v.first, v.post, v.fresh), (None, None, None));
}
