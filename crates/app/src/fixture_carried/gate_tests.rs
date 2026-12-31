use super::*;
use crate::geometry::{Triangle, cube};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::stock_sim::{CarriedStock, CarryTurn, SimOp};

#[path = "near_tests.rs"]
mod near;

/// A prism that is not read counts as near (#8503). Budget 0 spends
/// the first visit, so the reading is unread, not clear.
#[test]
fn an_unread_prism_near_open_stock_counts_as_near() {
    let mut dex = crate::stock_sim::Dexel::block(0.0, 0.0, 4.0, 4.0, 10.0, 1.0).expect("block");
    dex.set(0, 9.0);
    let body = crate::stock_sim::Body::on_floor(dex, 0.0);
    assert!(!body.has_continuous_history());
    let plate = cube(Point3::new(0.0, 0.0, 8.0), Point3::new(2.0, 2.0, 12.0));
    let facets: Vec<Triangle> = plate.facets.iter().copied().collect();
    let mesh = FixtureMesh::build(&facets).expect("mesh");
    let b = FixtureBox {
        min: Point3::new(0.0, 0.0, 8.0),
        max: Point3::new(2.0, 2.0, 12.0),
    };
    let mut budget = 0;
    assert!(open_wall(&body, &b, &mesh, &mut budget));
}

/// A 9 x 9 x 9 block, both sides of a rib `width` wide about `mid`
/// cut down to Z 2, then turned `deg` about X: the carry of a tilted setup.
fn tilted_rib(mid: f64, width: f64, deg: f64) -> Body {
    let block = crate::stock_sim::Dexel::block(0.0, 0.0, 9.0, 9.0, 9.0, 0.75).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    for y in [mid - 0.5 * width - 3.0, mid + 0.5 * width + 3.0] {
        let (a, b) = (Point3::new(-4.0, y, 2.0), Point3::new(13.0, y, 2.0));
        let moves = [Move::new(MoveKind::Feed, a, b, Some(300.0))];
        let cut = SimOp { moves: &moves, radius: 3.0, ball: false, cone: None, corner: None };
        stock.simulate(&[cut]).expect("cut");
    }
    let (s, c) = deg.to_radians().sin_cos();
    let turn = [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]];
    let turn = CarryTurn::from_matrix(turn, [0.0; 3]).expect("turn");
    stock.carry_through(&turn).expect("carry").into_body().expect("body")
}

/// The padded columns of a tilted rib reach its true high edge
/// (#8503): one column across has no slope to read, and two columns
/// can stand level with the edge between them.
#[test]
fn the_padded_span_reaches_the_high_edge_of_a_tilted_rib() {
    let mut short = Vec::new();
    let ribs = (0..=12).flat_map(|w| (1..=15).map(move |a| (4.5, 0.9 + 0.1 * f64::from(w), 4.0 * f64::from(a))));
    // One rib over one whole cell of places on the grid.
    let places = (0..75).map(|m| (4.2 + 0.01 * f64::from(m), 1.0, 8.0));
    for (mid, width, deg) in ribs.chain(places) {
        let body = tilted_rib(mid, width, deg);
        assert!(!body.has_continuous_history() && body.lean() > 0.0);
        let d = &body.dex;
        let padded = (0..d.nx * d.ny).filter(|&k| !body.empty_at(k)).map(|k| d.top_at(k) + slope_pads(&body, k).1);
        let reached = padded.fold(f64::NEG_INFINITY, f64::max);
        let (s, c) = deg.to_radians().sin_cos();
        let edge = (mid + 0.5 * width) * s + 9.0 * c;
        if reached < edge - CARRIED_CONTACT_TOL {
            short.push(format!("{width:.1} mm at {deg}, Y {mid:.2}: {reached:.3} of {edge:.3}"));
        }
    }
    assert!(short.is_empty(), "{} short: {short:#?}", short.len());
}
