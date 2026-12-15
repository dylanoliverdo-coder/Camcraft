//! #4967: the rest leg of a 3D Pocket simulates the tool by the tip that the level fit reads. A ball
//! or a bull nose leaves cusps and a round floor corner; a flat end swept over the same moves takes
//! them, and the rest read counts material as cut that the tool did not remove.
//! Gate map (#4967): covers camcraft_motion::machining3d (entry, feed) and
//! camcraft_sim::stock_sim (`Stock::subtract_tip`).
//! Provenance: a made-up round pocket over a flat floor plate; the witness is the stock
//! simulation's own `SimOp` sweep (the path the verify view cuts with), not the rest leg's.

use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::load::{DEFAULT_OPTIMAL_LOAD, load_step};
use camcraft_motion::machining2d::PocketStrategy;
use camcraft_motion::machining3d::{Entry3D, Pocket3DParams, pocket3d_with_rest};
use camcraft_motion::stock_sim::{Backend, SimOp, Stock, StockReport, simulate};

const R: f64 = 4.0;
const FLOOR: f64 = -10.0;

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
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
    }
}

/// The rest leg's report, and the reports of the same moves swept by the stock simulation with the
/// real tip and with a flat end, on the rest leg's own lattice.
fn read(corner: f64) -> (StockReport, StockReport, StockReport) {
    let (facets, region) = (floor(), footprint());
    let (path, rep) = pocket3d_with_rest(&facets, &region, &params(corner)).expect("the pocket cuts");
    let (lo, hi) = region.bounds().expect("bounds");
    let sweep = |ball: bool, bull: Option<f64>| {
        // The rest leg's own lattice: offset rings step by load.
        let cell = R.min(load_step(2.0 * R, DEFAULT_OPTIMAL_LOAD) * 0.5);
        let mut stock = Stock::block(Backend::Column, lo.x, lo.y, hi.x, hi.y, 0.0, cell).expect("stock");
        let Stock::Column(d) = &mut stock else { panic!("a column stock") };
        simulate(d, &[SimOp { moves: &path.moves, radius: R, ball, cone: None, corner: bull }]).expect("sweep");
        stock.measure(&facets, &region, 1e-6)
    };
    let ball = corner >= R;
    let bull = (!ball && corner > 0.0).then_some(corner);
    (rep, sweep(ball, bull), sweep(false, None))
}

#[test]
fn a_ball_rest_pocket_does_not_count_the_cusps_as_cut() {
    let (rep, real, flat) = read(R);
    assert!(real.rest_volume > flat.rest_volume + 50.0, "the fixture must tell the tips apart: {real:?} {flat:?}");
    assert!((rep.rest_volume - real.rest_volume).abs() < 1.0, "rest read {rep:?}, the ball leaves {real:?}");
}

#[test]
fn a_bull_nose_rest_pocket_reads_its_corner() {
    let (rep, real, flat) = read(2.0);
    assert!(real.rest_volume > flat.rest_volume + 10.0, "the fixture must tell the tips apart: {real:?} {flat:?}");
    assert!((rep.rest_volume - real.rest_volume).abs() < 1.0, "rest read {rep:?}, the bull leaves {real:?}");
}

#[test]
fn a_flat_end_rest_pocket_reads_as_before() {
    let (rep, real, _) = read(0.0);
    assert!((rep.rest_volume - real.rest_volume).abs() < 1.0, "rest read {rep:?}, the flat end leaves {real:?}");
}
