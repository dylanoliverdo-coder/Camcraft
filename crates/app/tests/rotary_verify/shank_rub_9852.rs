//! #9852: a shank that rubs in the standing stock of a rotary job holds the
//! post. The two jobs of the issue, on the built-in Haas VF-2 + HRT210: the
//! flute is a little too short, and the strike hid in the difference between
//! the round bar and its mesh of 32 sides (job 1), or in the part of the ball
//! over the end of the flute (job 2). Each finding says how much flute is
//! missing, and with 0.3 mm more flute than the cut needs each job posts.
//!
//! Provenance: the jobs of the issue, built from our own shapes.

use super::*;

use camcraft_app::commands::{CreateSetup, SelectPost, SetSetupWcsFromPivot};
use camcraft_app::schema::PostRef;

/// A closed bar along +X from `x0` to `x1` over the section `ring` (y, z).
fn prism(ring: &[(f64, f64)], x0: f64, x1: f64) -> Mesh {
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let mut t = Vec::with_capacity(4 * ring.len());
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        t.push(Triangle::new(p(x0, a), p(x0, b), p(x1, b)));
        t.push(Triangle::new(p(x0, a), p(x1, b), p(x1, a)));
        t.push(Triangle::new(p(x0, (0.0, 0.0)), p(x0, b), p(x0, a)));
        t.push(Triangle::new(p(x1, (0.0, 0.0)), p(x1, a), p(x1, b)));
    }
    Mesh::from_facets(t)
}

/// `n` points round the axis, each `r(angle)` from it.
fn section(n: usize, r: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (0..n).map(|k| std::f64::consts::TAU * k as f64 / n as f64).map(|t| (r(t) * t.cos(), r(t) * t.sin())).collect()
}

/// A job of the issue: the part, its round stock, the ball and the cut.
struct Job {
    ring: Vec<(f64, f64)>,
    half_len: f64,
    stock_d: f64,
    /// Ball diameter (the shank has it too), shank length, holder diameter.
    tool: (f64, f64, f64),
    /// The flute that the issue states for the cut, and the height of the deepest
    /// cut in its program. Job 2 leaves 0.1 mm of stock, so its real cut is less
    /// deep than its stated flute.
    needs: f64,
    deepest: f64,
    /// Stepover, tolerance, stock to leave, top.
    cut: (f64, f64, f64, f64),
    /// Clearance and retract.
    over: (f64, f64),
    climb: bool,
}

/// Job 1: a bar of radius 92.145 with one flat 73.3825 from the axis.
fn job_1() -> Job {
    let (r, flat, normal) = (92.145, 73.3825, 140.625f64.to_radians());
    let ring = section(720, |t| {
        let toward = (t - normal).cos();
        if toward * r > flat { flat / toward } else { r }
    });
    Job { ring, half_len: 3.3135, stock_d: 187.289, tool: (10.0, 60.286, 15.753), needs: 20.262, deepest: 73.399, cut: (7.5, 0.05, 0.0, r), over: (99.645, 99.645), climb: true }
}

/// Job 2: a bar with an oval section of 72 points.
fn job_2() -> Job {
    let (a, b, turn) = (10.864, 7.434, 158.85f64.to_radians());
    let ring = section(72, |_| 1.0)
        .into_iter()
        .map(|(c, s)| (a * c * turn.cos() - b * s * turn.sin(), a * c * turn.sin() + b * s * turn.cos()))
        .collect();
    Job { ring, half_len: 3.6596, stock_d: 21.828, tool: (6.0, 60.3, 12.699), needs: 3.48, deepest: 7.578, cut: (5.7, 0.02, 0.1, a), over: (27.064, 24.064), climb: false }
}

/// How the stock is stated: a declared round, or a model of so many sides.
#[derive(Clone, Copy)]
enum Bar {
    Declared,
    Model(usize),
}

/// The job on the built-in Haas, generated, with a flute of `flute` mm.
fn haas(job: &Job, flute: f64, bar: Bar) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Haas VF-2 + HRT210").expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Haas".into())).expect("post"));
    h.execute(&world, ImportModel::from_mesh("part", prism(&job.ring, -job.half_len, job.half_len)));
    h.execute(&world, CreateSetup::new(&world, Some("S"), None).expect("setup"));
    let stock = match bar {
        Bar::Declared => {
            let at = Location { pos: Point3::new(-job.half_len, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
            SetStock::new(&world, StockShape::Cylinder { diameter: job.stock_d, height: 2.0 * job.half_len }, at)
        }
        Bar::Model(sides) => {
            let round = prism(&section(sides, |_| job.stock_d * 0.5), -job.half_len, job.half_len);
            h.execute(&world, ImportModel::from_mesh("bar", round));
            SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, Location::default())
        }
    };
    h.execute(&world, stock.expect("stock"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "S", Some([0.0; 3])).expect("pivot"));
    let mut ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let (d, shank_len, holder_d) = job.tool;
    (ball.diameter, ball.corner_r, ball.shank_d) = (d, d * 0.5, d);
    (ball.flute_len, ball.shank_len, ball.holder_d, ball.holder_len) = (flute, shank_len, holder_d, 30.0);
    // The speed is held to the machine's limit, as the tool library adds a tool.
    let mut add = AddTool::new(&world, "ball", ball).expect("tool");
    add.clamp_to_spindle(&world);
    h.execute(&world, add);
    let mut p = params(Kind::Parallel, job.over.0);
    let OpParams::RotaryParallel { tolerance, stepover, retract_z, top_z, bottom_z, feed, climb, stated_axis, stock_to_leave, .. } = &mut p else {
        panic!("the parallel params")
    };
    (*stepover, *tolerance, *stock_to_leave) = (Some(job.cut.0), job.cut.1, job.cut.2);
    (*retract_z, *top_z, *bottom_z) = (Some(Height::fixed(job.over.1)), Height::fixed(job.cut.3), Height::fixed(1.0));
    (*feed, *climb, *stated_axis) = (250.0, job.climb, Some([1.0, 0.0, 0.0]));
    h.execute(&world, CreateOperation::new(&world, "OP", "ball", SrcRef::Entity("part".into()), p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

/// The post is refused, and each finding is the shank in the uncut stock. The
/// largest number that a finding gives is the flute that is missing.
fn held(job: &Job, flute: f64, bar: Bar) {
    let world = haas(job, flute, bar);
    let why = posting::post_setup_unwritten(&world).map(|p| p.program).expect_err("a shank that rubs never posts");
    assert!(why.contains("shank/holder") && why.contains("uncut stock"), "the refusal names the shank: {why}");
    let c = cache(&world);
    let short = blocking(&c).into_iter().map(|w| match w {
        Warning::ShankHit { part: false, point: Some(_), short_mm, .. } => *short_mm,
        other => panic!("only the shank in the stock: {other:?}"),
    });
    let most = short.fold(0.0, f64::max);
    let missing = job.stock_d * 0.5 - job.deepest - flute;
    assert!((most - missing).abs() < 0.01, "the finding says {most:.3} mm, the flute misses {missing:.3} mm");
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The post writes the program, and its deepest cut is at the height
/// of the line in the issue. The issue does not say where the corners of its bar are,
/// so the height can be a few micrometres off.
fn posts(job: &Job, label: &str, want_digest: u64) {
    let (flute, deepest) = (job.needs + 0.3, job.deepest);
    let world = haas(job, flute, Bar::Declared);
    let c = cache(&world);
    assert!(blocking(&c).is_empty(), "the flute is long enough: {:?}", blocking(&c));
    let posted = posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("posts: {e}"));
    let got = fnv1a(&posted.program);
    assert_eq!(got, want_digest, "{label} program digest changed: got 0x{got:016x}, want 0x{want_digest:016x}");
    let z = |l: &str| l.split_whitespace().find_map(|w| w.strip_prefix('Z')).and_then(|z| z.parse::<f64>().ok());
    let low = posted.program.lines().filter(|l| l.starts_with("G1 ")).filter_map(z).fold(f64::INFINITY, f64::min);
    assert!((low - deepest).abs() < 0.01, "the deepest cut is at Z{low}, not Z{deepest}");
}

#[test]
fn a_shank_in_the_sliver_between_a_round_bar_and_its_mesh_holds_the_post() {
    held(&job_1(), 19.976, Bar::Declared);
}

#[test]
fn a_shank_over_a_flute_shorter_than_the_ball_holds_the_post() {
    held(&job_2(), 3.18, Bar::Declared);
}

#[test]
fn the_same_bar_as_a_model_of_720_sides_holds_the_post() {
    held(&job_1(), 19.976, Bar::Model(720));
    held(&job_2(), 3.18, Bar::Model(720));
}

#[test]
fn a_flute_longer_than_the_cut_needs_posts() {
    posts(&job_1(), "job_1", 0x9be260dec8ce51f5);
    posts(&job_2(), "job_2", 0x50ea33b8326114fe);
}
