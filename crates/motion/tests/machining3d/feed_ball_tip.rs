//! #6182: the feed pass of a 3D Pocket sweeps each move with the tip that the level fit reads. A
//! ball or a bull nose leaves cusps between its rings that a flat end takes, so a flat sweep reads
//! the next ring's engagement low and slows it too little.
//! Gate map (#6182): covers camcraft_motion::machining3d (feed) and camcraft_sim::stock_sim
//! (`Stock::subtract_tip`).
//! Provenance: a made-up round pocket over a flat floor plate; the witness is the stock
//! simulation's own `SimOp` sweep (the path the verify view cuts with), not the feed pass's.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::load::{DEFAULT_OPTIMAL_LOAD, load_step};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, FFO_FLOOR, Pocket3DParams, engagement_on, optimize_feed, pocket3d};
use camcraft_motion::stock_sim::{Backend, SimOp, Stock, simulate};

const R: f64 = 4.0;
const FLOOR: f64 = -10.0;
const FEED: f64 = 500.0;

fn footprint() -> Region {
    let pts = (0..64).map(|k| {
        let a = std::f64::consts::TAU * f64::from(k) / 64.0;
        Point2::new(20.0 * a.cos(), 20.0 * a.sin())
    });
    Region::new(vec![Loop::new(pts.collect()).expect("loop")]).expect("footprint")
}

/// The pocket's floor: one square at [`FLOOR`], facing up.
fn floor() -> Vec<Triangle> {
    let v = |x: f64, y: f64| Point3::new(x, y, FLOOR);
    let (a, b, c, d) = (v(-25.0, -25.0), v(25.0, -25.0), v(25.0, 25.0), v(-25.0, 25.0));
    vec![Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

fn params(corner: f64) -> Pocket3DParams {
    let mut links = Links::ROUGH3D;
    links.approach.tool_corner = corner;
    Pocket3DParams {
        pass_start: Default::default(),
        links,
        tool_diameter: 2.0 * R,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: FLOOR,
        stepdown: 5.0,
        feed: FEED,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
    }
}

fn planar_cut(m: &camcraft_motion::cl::Move) -> bool {
    m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.z - m.from.z).abs() <= 1e-9
}

/// The feed words of the planar cuts as the law of `optimize_feed` sets them, from engagements
/// read on a stock that the simulation sweeps with the tip (`ball`, `corner`), move by move, on
/// the feed pass's own lattice.
fn witness(path: &Toolpath, ball: bool, corner: Option<f64>) -> Vec<f64> {
    let (lo, hi) = footprint().bounds().expect("bounds");
    let cell = R.min(load_step(2.0 * R, DEFAULT_OPTIMAL_LOAD) * 0.5);
    let mut stock = Stock::block(Backend::Column, lo.x, lo.y, hi.x, hi.y, 0.0, cell).expect("stock");
    let mut ae = Vec::new();
    for m in &path.moves {
        if planar_cut(m) {
            let cols = stock.columns().expect("columns");
            ae.push(engagement_on(&cols, Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y), m.to.z, R));
        }
        let Stock::Column(d) = &mut stock else { panic!("a column stock") };
        simulate(d, &[SimOp { moves: std::slice::from_ref(m), radius: R, ball, cone: None, corner }]).expect("sweep");
    }
    let mut loaded: Vec<f64> = ae.iter().copied().filter(|a| *a > 1e-9).collect();
    loaded.sort_by(f64::total_cmp);
    let mid = loaded.len() / 2;
    let median = if loaded.len() % 2 == 1 { loaded[mid] } else { (loaded[mid - 1] + loaded[mid]) * 0.5 };
    ae.iter().map(|&a| if a <= 1e-9 { FEED } else { FEED * (median / a).clamp(FFO_FLOOR, 1.0) }).collect()
}

/// The planar feed words of the optimized path, and the witness feeds of the true tip and of a
/// flat end over the same moves.
fn read(corner: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let (facets, region, p) = (floor(), footprint(), params(corner));
    let path = pocket3d(&facets, &region, &p).expect("the pocket cuts");
    let out = optimize_feed(&path, &facets, &region, &p).expect("the feed pass runs");
    let got = out.moves.iter().filter(|m| planar_cut(m)).map(|m| m.feed.unwrap_or(0.0)).collect();
    let ball = corner >= R;
    let bull = (!ball && corner > 0.0).then_some(corner);
    (got, witness(&path, ball, bull), witness(&path, false, None))
}

/// The largest difference of two feed lists of one path, in mm/min.
fn gap(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len(), "one feed word per planar cut");
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
}

#[test]
fn a_ball_nose_feed_pass_reads_the_cusps_its_tip_leaves() {
    let (got, real, flat) = read(R);
    assert!(gap(&real, &flat) > 50.0, "the fixture must tell the tips apart: {real:?} {flat:?}");
    assert!(gap(&got, &real) < 1e-6, "feeds {got:?}, the ball reads {real:?}");
}

#[test]
fn a_bull_nose_feed_pass_reads_its_corner() {
    let (got, real, flat) = read(2.0);
    assert!(gap(&real, &flat) > 10.0, "the fixture must tell the tips apart: {real:?} {flat:?}");
    assert!(gap(&got, &real) < 1e-6, "feeds {got:?}, the bull reads {real:?}");
}

#[test]
fn a_flat_end_feed_pass_reads_as_before() {
    let (got, real, _) = read(0.0);
    assert!(gap(&got, &real) < 1e-6, "feeds {got:?}, the flat end reads {real:?}");
}
