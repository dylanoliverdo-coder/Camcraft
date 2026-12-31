//! #5617: stock-aware milling hidden-rest verification
//! (`stock_sim::envelope_scan_with_stock`).
//!
//! Provenance: our own overhang fixtures derived from #5617; no vendor
//! material.
//!
//! Gate map: covers camcraft_sim::stock_sim (scan, scan_hidden,
//! scan_hidden_stock) and camcraft_sim::verify (finish, types).

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::stock_sim::{self, HiddenRest};

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn feed(from: Point3, to: Point3) -> Move {
    Move {
        kind: MoveKind::Feed,
        from,
        to,
        feed: Some(500.0),
        arc: None,
        axis: None,
        rotary: None,
    }
}

fn closed_box(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = Vec::new();
    f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
    f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
    f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
    f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
    f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
    f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
    f
}

fn slab(z0: f64, z1: f64) -> Vec<Triangle> {
    closed_box(p(-6.0, -6.0, z0), p(6.0, 6.0, z1))
}

fn overhang_part() -> Vec<Triangle> {
    let mut f = slab(0.0, 2.0);
    f.extend(slab(9.0, 10.0));
    f
}

fn raster(z: f64) -> Vec<Move> {
    (0..9)
        .map(|k| feed(p(-8.0, -5.3 + 1.4 * k as f64, z), p(8.0, -5.3 + 1.4 * k as f64, z)))
        .collect()
}

#[test]
fn hidden_surface_without_stock_in_recess_reports_no_hidden_rest() {
    let part = overhang_part();
    let mut stock = slab(0.0, 2.0);
    stock.extend(slab(9.0, 10.3));
    let rep = stock_sim::envelope_scan_with_stock(&part, Some(&stock), &raster(10.0), 3.0, 0.1)
        .expect("scan");
    assert_eq!(rep.hidden, HiddenRest::Judged);
    assert!(rep.gouge_mm < 1e-9, "flush ride gouge: {}", rep.gouge_mm);
    assert!(
        rep.rest_mm <= 0.2,
        "no stock stands in the recess (2..9), expected near-zero rest, got {}",
        rep.rest_mm
    );
}

#[test]
fn hidden_surface_with_block_stock_in_recess_reports_recess_rest() {
    let part = overhang_part();
    let block = slab(0.0, 10.3);
    let rep = stock_sim::envelope_scan_with_stock(&part, Some(&block), &raster(10.0), 3.0, 0.1)
        .expect("scan");
    assert_eq!(rep.hidden, HiddenRest::Judged);
    assert!(
        rep.rest_mm > 6.5 && rep.rest_mm <= 7.01,
        "block fills the 7 mm recess (2..9), got {}",
        rep.rest_mm
    );
}

#[test]
fn hidden_surface_with_thin_residual_stock_reports_residual_thickness() {
    let part = overhang_part();
    let mut stock = slab(0.0, 2.6);
    stock.extend(slab(9.0, 10.3));
    let rep = stock_sim::envelope_scan_with_stock(&part, Some(&stock), &raster(10.0), 3.0, 0.1)
        .expect("scan");
    assert_eq!(rep.hidden, HiddenRest::Judged);
    assert!(
        (rep.rest_mm - 0.6).abs() < 0.05,
        "0.6 mm residual stock on hidden floor should read ~0.6 mm, got {}",
        rep.rest_mm
    );
}

#[test]
fn open_shell_stock_never_excuses_hidden_rest() {
    let part = overhang_part();
    let open_sheet = vec![
        Triangle::new(p(-6.0, -6.0, 10.3), p(6.0, -6.0, 10.3), p(6.0, 6.0, 10.3)),
        Triangle::new(p(-6.0, -6.0, 10.3), p(6.0, 6.0, 10.3), p(-6.0, 6.0, 10.3)),
    ];
    let rep =
        stock_sim::envelope_scan_with_stock(&part, Some(&open_sheet), &raster(10.0), 3.0, 0.1)
            .expect("scan");
    assert!(
        rep.rest_mm > 7.0,
        "open-shell stock is unknown and must never excuse hidden rest, got {}",
        rep.rest_mm
    );
}

#[test]
fn none_or_empty_stock_matches_envelope_scan_bit_for_bit() {
    let part = overhang_part();
    let moves = raster(10.0);
    let base = stock_sim::envelope_scan(&part, &moves, 3.0, 0.1).expect("base");
    let none = stock_sim::envelope_scan_with_stock(&part, None, &moves, 3.0, 0.1).expect("none");
    let empty =
        stock_sim::envelope_scan_with_stock(&part, Some(&[]), &moves, 3.0, 0.1).expect("empty");
    assert_eq!(none.rest_mm.to_bits(), base.rest_mm.to_bits());
    assert_eq!(empty.rest_mm.to_bits(), base.rest_mm.to_bits());
}

#[test]
fn non_finite_stock_vertex_is_refused() {
    let part = overhang_part();
    let bad = vec![Triangle::new(p(f64::NAN, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0))];
    assert!(stock_sim::envelope_scan_with_stock(&part, Some(&bad), &raster(10.0), 3.0, 0.1).is_err());
}

fn open_side_walls(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut f = Vec::new();
    f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
    f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
    f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
    f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
    f
}

#[test]
fn narrow_stock_rib_between_sample_centers_is_never_excused() {
    let part = overhang_part();
    let moves = raster(10.0);
    let probe = stock_sim::envelope_scan(&part, &moves, 3.0, 0.1).expect("probe");
    let half_cell = 0.5 * probe.cell;
    for (label, shift) in [("aligned", 0.0), ("half-cell shifted", half_cell)] {
        let mut stock = slab(0.0, 2.0);
        stock.extend(slab(9.0, 10.3));
        // 0.2 mm wide rib standing 2.0 mm above the hidden floor (Z 2..4).
        stock.extend(closed_box(
            p(shift - 0.1, -5.0, 1.9),
            p(shift + 0.1, 5.0, 4.0),
        ));
        let rep = stock_sim::envelope_scan_with_stock(&part, Some(&stock), &moves, 3.0, 0.1)
            .expect("scan");
        assert_eq!(rep.hidden, HiddenRest::Judged);
        assert!(
            rep.rest_mm >= 1.9,
            "0.2 mm rib ({label}, shift={shift:.4}) must report ~2.0 mm rest, got {}",
            rep.rest_mm
        );
    }
}

#[test]
fn open_side_wall_only_stock_never_excuses_hidden_rest() {
    let part = overhang_part();
    let walls = open_side_walls(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.3));
    assert_eq!(walls.len(), 8, "open box with top and bottom caps removed");
    let rep = stock_sim::envelope_scan_with_stock(&part, Some(&walls), &raster(10.0), 3.0, 0.1)
        .expect("scan");
    assert!(
        rep.rest_mm > 7.0,
        "uncapped side-wall stock must fail closed and never clear hidden rest, got {}",
        rep.rest_mm
    );
}

#[test]
fn overlapping_closed_stock_boxes_union_without_canceling_material() {
    let part = overhang_part();
    let moves = raster(10.0);
    let box_a = closed_box(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.3));
    let box_b = closed_box(p(-5.0, -5.0, 0.0), p(5.0, 5.0, 10.3));
    let mut combined = box_a.clone();
    combined.extend(box_b.iter().copied());
    let rep_a = stock_sim::envelope_scan_with_stock(&part, Some(&box_a), &moves, 3.0, 0.1).expect("a");
    let rep_b = stock_sim::envelope_scan_with_stock(&part, Some(&box_b), &moves, 3.0, 0.1).expect("b");
    let rep_ab = stock_sim::envelope_scan_with_stock(&part, Some(&combined), &moves, 3.0, 0.1).expect("ab");
    assert!(rep_a.rest_mm > 6.5 && rep_b.rest_mm > 6.5, "individual boxes block");
    assert!(
        rep_ab.rest_mm > 6.5 && (rep_ab.rest_mm - rep_a.rest_mm).abs() < 0.05,
        "overlapping stock boxes must union, not cancel: a={}, b={}, ab={}",
        rep_a.rest_mm,
        rep_b.rest_mm,
        rep_ab.rest_mm
    );
}

fn leaning_raster(z: f64, axis: [f64; 3]) -> Vec<Move> {
    raster(z)
        .into_iter()
        .map(|mut m| {
            m.axis = Some(axis);
            m
        })
        .collect()
}

#[test]
fn leaning_axis_hidden_rest_respects_stock_and_preserves_gouge() {
    let part = overhang_part();
    let lean = [0.5, 0.0, 0.866_025_403_784_438_6]; // 30 deg lean in XZ
    let mut empty_recess = slab(0.0, 2.0);
    empty_recess.extend(slab(9.0, 10.3));
    let solid_block = slab(0.0, 10.3);

    // Flush leaning pass over the overhang top at Z = 10.0: ball center at Z = 13.0
    // requires tip Z = 10.0 + r * (1 - cos(30 deg)) because `envelope_scan` lifts tip by r * axis.
    let flush_z = 10.0 + 3.0 * (1.0 - lean[2]);
    let flush = leaning_raster(flush_z, lean);
    let none = stock_sim::envelope_scan_with_stock(&part, None, &flush, 3.0, 0.1).expect("none");
    let empty =
        stock_sim::envelope_scan_with_stock(&part, Some(&empty_recess), &flush, 3.0, 0.1).expect("empty");
    let block =
        stock_sim::envelope_scan_with_stock(&part, Some(&solid_block), &flush, 3.0, 0.1).expect("block");

    assert_eq!(none.hidden, HiddenRest::Judged);
    assert_eq!(empty.hidden, HiddenRest::Judged);
    assert_eq!(block.hidden, HiddenRest::Judged);
    assert!(none.rest_mm > 7.5, "unknown stock keeps uncapped hidden rest, got {}", none.rest_mm);
    assert!(empty.rest_mm <= 0.2, "empty recess relaxes hidden rest to ~0, got {}", empty.rest_mm);
    assert!(
        block.rest_mm > 6.5 && block.rest_mm <= 7.01,
        "solid block keeps ~7 mm hidden rest, got {}",
        block.rest_mm
    );
    assert!(none.gouge_mm < 1e-9, "flush leaning pass gouge: {}", none.gouge_mm);
    assert_eq!(empty.gouge_mm.to_bits(), none.gouge_mm.to_bits());
    assert_eq!(block.gouge_mm.to_bits(), none.gouge_mm.to_bits());

    // Gouging leaning pass (tip at Z = 10.0 sinks ball by r*(1 - cos 30 deg) ~ 0.402 mm)
    // must keep the exact same gouge reading regardless of stock.
    let gouge_pass = leaning_raster(10.0, lean);
    let g_none = stock_sim::envelope_scan_with_stock(&part, None, &gouge_pass, 3.0, 0.1).expect("g_none");
    let g_empty = stock_sim::envelope_scan_with_stock(&part, Some(&empty_recess), &gouge_pass, 3.0, 0.1)
        .expect("g_empty");
    let g_block = stock_sim::envelope_scan_with_stock(&part, Some(&solid_block), &gouge_pass, 3.0, 0.1)
        .expect("g_block");
    assert!(g_none.gouge_mm > 0.35, "expected ~0.402 mm gouge, got {}", g_none.gouge_mm);
    assert_eq!(g_empty.gouge_mm.to_bits(), g_none.gouge_mm.to_bits());
    assert_eq!(g_block.gouge_mm.to_bits(), g_none.gouge_mm.to_bits());
}
