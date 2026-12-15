//! The multi-axis Deburr's pass round a closed loop against the stock
//! verdict (#5636 inward corners, #5943 convex and mixed loops): what the
//! cone removes at the corners is the break that the operation declares,
//! corner included. A declared break that ended square at each vertex
//! would leave the cut of the mitred corner convicted as a gouge.
//!
//! Provenance: our own fixtures (window block, rounded convex plate, mixed
//! L-plate, drafted frustum) and the column stock verdict of
//! `camcraft_sim::stock_sim`.
//! Gate map: covers camcraft_motion::multiaxis (deburr_axis,
//! deburr_ride, deburr_station, deburr_clear, deburr_region), camcraft_motion::cl.
//! Lane shape: five column simulations on a 0.05 mm lattice; seconds in debug.

use camcraft_motion::finishing3d::{DeburrBreak, DeburrEdges, DeburrParams, UnreachableEdges};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{multiaxis_deburr, AxisDeburrParams, DeburrAxisMode};
use camcraft_sim::stock_sim::{credit_breaks, Dexel, SimOp, Stock};

const TOP: f64 = 20.0;

/// The mouth loop of the window, 30 x 20 about the origin,
/// counter-clockwise seen from +Z: `arc` facets on each R4 corner, or
/// four sharp corners for `arc` 0.
fn mouth(arc: usize) -> Vec<(f64, f64)> {
    let (hx, hy, r) = (15.0, 10.0, 4.0);
    if arc == 0 {
        return vec![(hx, hy), (-hx, hy), (-hx, -hy), (hx, -hy)];
    }
    let mut out = Vec::new();
    for (k, (cx, cy)) in [(hx - r, hy - r), (r - hx, hy - r), (r - hx, r - hy), (hx - r, r - hy)].into_iter().enumerate() {
        for i in 0..=arc {
            let th = (k as f64 + i as f64 / arc as f64) * std::f64::consts::FRAC_PI_2;
            out.push((cx + r * th.cos(), cy + r * th.sin()));
        }
    }
    out
}

/// A closed block, 20 mm tall, with the window right through it; its
/// outline is the mouth scaled by 2.5.
fn window_block(arc: usize) -> Vec<Triangle> {
    let inner = mouth(arc);
    let n = inner.len();
    let at = |(x, y): (f64, f64), k: f64, z: f64| Point3::new(x * k, y * k, z);
    let mut f = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let (it0, it1, ot0, ot1) = (at(inner[i], 1.0, TOP), at(inner[j], 1.0, TOP), at(inner[i], 2.5, TOP), at(inner[j], 2.5, TOP));
        let (ib0, ib1, ob0, ob1) = (at(inner[i], 1.0, 0.0), at(inner[j], 1.0, 0.0), at(inner[i], 2.5, 0.0), at(inner[j], 2.5, 0.0));
        for (a, b, c) in
            [(it0, ot0, ot1), (it0, ot1, it1), (ib0, ob1, ob0), (ib0, ib1, ob1), (ob0, ob1, ot1), (ob0, ot1, ot0), (ib0, it1, ib1), (ib0, it0, it1)]
        {
            f.push(Triangle::new(a, b, c));
        }
    }
    f
}

fn params() -> AxisDeburrParams {
    AxisDeburrParams {
        base: DeburrParams {
            width: std::f64::consts::SQRT_2,
            tip_angle_deg: 90.0,
            clearance_z: 60.0,
            top_z: TOP,
            bottom_z: 10.0,
            feed: 400.0,
            plunge_feed: 100.0,
            min_edge_angle_deg: 30.0,
            exclude_holes: false,
            hole_min_diameter: 0.0,
            hole_max_diameter: 0.0,
            unreachable: UnreachableEdges::SkipWithNote,
            sizing: DeburrBreak::default(),
        },
        mode: DeburrAxisMode::Axis5,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 30.0,
        tool_diameter: 6.0,
        shank: None,
        bands: None,
        rotary: Point3::new(1.0, 0.0, 0.0),
    }
}

/// Cut the mouth on a stock block about it and judge the result
/// against the model: the gouge cells before and after the credit of
/// the declared breaks.
fn verdict(arc: usize) -> (usize, usize, f64) {
    let facets = window_block(arc);
    let path = multiaxis_deburr(&facets, &params(), &DeburrEdges::default()).expect("the mouth breaks");
    let mut stock = Stock::Column(Dexel::block(-18.0, -13.0, 18.0, 13.0, TOP, 0.05).expect("stock about the mouth"));
    // The column engine cuts an upright tool only, and it reads an
    // axis that is off +Z by roundoff as posed. The mouth is cut with
    // +Z within 1e-12, so its moves are stated without a pose. The
    // tilted pieces are the vertical corner edges of the outline; they
    // are outside this stock block and are left out.
    let upright = |a: [f64; 3]| a[0].abs() < 1e-12 && a[1].abs() < 1e-12 && a[2] > 0.0;
    let moves: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.axis.is_none_or(upright))
        .cloned()
        .map(|mut m| {
            m.axis = None;
            m
        })
        .collect();
    let in_block = |p: &Point3| p.x.abs() < 18.0 && p.y.abs() < 13.0;
    assert!(path.moves.iter().all(|m| m.axis.is_none_or(upright) || !in_block(&m.to)), "a tilted move stands over the stock block");
    stock.simulate(&[SimOp { moves: &moves, radius: 3.0, ball: false, cone: Some(camcraft_sim::stock_sim::Cone::sharp(1.0)), corner: None }]).expect("the upright cone sweep");
    let mut deviation = stock.deviate(&facets, 0.01).expect("model deviation");
    let before = deviation.gouge_cells;
    credit_breaks(&mut deviation, stock.column().expect("column stock"), &facets, &path.breaks);
    (before, deviation.gouge_cells, deviation.max_gouge)
}

#[test]
fn the_cut_of_a_rounded_window_mouth_is_the_declared_break_corners_included() {
    let (before, after, worst) = verdict(6);
    assert!(before > 1000, "the break is cut: {before} cells stand below the sharp model");
    assert_eq!(after, 0, "each cut column is inside the declared break; the worst is {worst} mm deep");
}

#[test]
fn the_cut_of_a_sharp_window_corner_is_the_declared_break_corner_included() {
    let (before, after, worst) = verdict(0);
    assert!(before > 1000, "the break is cut: {before} cells stand below the sharp model");
    assert_eq!(after, 0, "each cut column is inside the declared break; the worst is {worst} mm deep");
}

fn extrude_ccw(top_pts: &[(f64, f64)], bot_pts: &[(f64, f64)], tris: &[[usize; 3]]) -> Vec<Triangle> {
    let n = top_pts.len();
    let t = |i: usize| Point3::new(top_pts[i].0, top_pts[i].1, TOP);
    let b = |i: usize| Point3::new(bot_pts[i].0, bot_pts[i].1, 0.0);
    let mut f = Vec::new();
    for &[i, j, k] in tris {
        f.push(Triangle::new(t(i), t(j), t(k)));
        f.push(Triangle::new(b(i), b(k), b(j)));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        f.push(Triangle::new(b(i), b(j), t(j)));
        f.push(Triangle::new(b(i), t(j), t(i)));
    }
    f
}

fn upright_verdict(
    facets: &[Triangle],
    top_loop: &[(f64, f64)],
    p: &AxisDeburrParams,
    bounds: (f64, f64, f64, f64),
) -> (usize, usize, f64) {
    let mut chain: Vec<Point3> = top_loop.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let edges = DeburrEdges { include: &[chain], exclude: &[] };
    let path = multiaxis_deburr(facets, p, &edges).expect("convex/mixed loop breaks");
    assert_eq!(path.breaks.len(), 1, "one closed piece; notes: {:?}", path.notes);
    let upright = |a: [f64; 3]| a[0].abs() < 1e-12 && a[1].abs() < 1e-12 && a[2] > 0.0;
    assert!(path.moves.iter().all(|m| m.axis.is_none_or(upright)), "all moves stand upright");
    let moves: Vec<_> = path
        .moves
        .iter()
        .cloned()
        .map(|mut m| {
            m.axis = None;
            m
        })
        .collect();
    let half = 0.5 * p.base.tip_angle_deg.to_radians();
    let cot = 1.0 / half.tan();
    let mut stock = Stock::Column(Dexel::block(bounds.0, bounds.1, bounds.2, bounds.3, TOP, 0.05).expect("stock"));
    stock.simulate(&[SimOp { moves: &moves, radius: 0.5 * p.tool_diameter, ball: false, cone: Some(camcraft_sim::stock_sim::Cone::sharp(cot)), corner: None }]).expect("cone sweep");
    let mut deviation = stock.deviate(facets, 0.01).expect("model deviation");
    let before = deviation.gouge_cells;
    credit_breaks(&mut deviation, stock.column().expect("column stock"), facets, &path.breaks);
    (before, deviation.gouge_cells, deviation.max_gouge)
}

#[test]
fn the_cut_of_a_rounded_convex_outline_is_the_declared_break_corners_included() {
    // 24 x 18 closed rounded convex plate (R4 corners, 6 facets per quadrant).
    let pts: Vec<(f64, f64)> = mouth(6).into_iter().map(|(x, y)| (x * 0.8, y * 0.9)).collect();
    let n = pts.len();
    let mut top = Vec::new();
    for i in 1..n - 1 {
        top.push([0, i, i + 1]);
    }
    let facets = extrude_ccw(&pts, &pts, &top);
    let (before, after, worst) = upright_verdict(&facets, &pts, &params(), (-14.0, -11.0, 14.0, 11.0));
    assert!(before > 1000, "the break is cut: {before} cells stand below the sharp model");
    assert_eq!(after, 0, "rounded convex outline cut is inside the declared break; worst {worst} mm");
}

#[test]
fn the_cut_of_a_mixed_l_plate_is_the_declared_break_corners_included() {
    // 24 x 24 L-plate: 5 sharp 90-deg convex corners and 1 sharp 90-deg concave corner.
    let pts = vec![(0.0, 0.0), (24.0, 0.0), (24.0, 12.0), (12.0, 12.0), (12.0, 24.0), (0.0, 24.0)];
    let tris = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    let facets = extrude_ccw(&pts, &pts, &tris);
    let (before, after, worst) = upright_verdict(&facets, &pts, &params(), (-2.0, -2.0, 26.0, 26.0));
    assert!(before > 1000, "the break is cut: {before} cells stand below the sharp model");
    assert_eq!(after, 0, "mixed L-plate cut is inside the declared break; worst {worst} mm");
}

#[test]
fn the_cut_of_a_drafted_convex_plate_is_the_declared_break_corners_included() {
    // 20 x 16 frustum with 10-deg outward wall draft (100-deg wedge) and a
    // matching 100-deg cone: the flared corner ridge sits past both end planes.
    let flare = TOP * 10f64.to_radians().tan();
    let top_pts = vec![(-10.0, -8.0), (10.0, -8.0), (10.0, 8.0), (-10.0, 8.0)];
    let bot_pts = vec![
        (-10.0 - flare, -8.0 - flare),
        (10.0 + flare, -8.0 - flare),
        (10.0 + flare, 8.0 + flare),
        (-10.0 - flare, 8.0 + flare),
    ];
    let facets = extrude_ccw(&top_pts, &bot_pts, &[[0, 1, 2], [0, 2, 3]]);
    let mut p = params();
    p.base.tip_angle_deg = 100.0;
    let (before, after, worst) = upright_verdict(&facets, &top_pts, &p, (-15.0, -13.0, 15.0, 13.0));
    assert!(before > 1000, "the break is cut: {before} cells stand below the sharp model");
    assert_eq!(after, 0, "drafted convex plate cut is inside the declared break; worst {worst} mm");
}
