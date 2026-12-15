//! #5608: a 2D Pocket on nested DXF picks whose outer loop lies 8 mm
//! outside the stock, round a part outline (the island). Through the
//! stock, a ring order that cuts the rings next to the island first and
//! the outer rings last frees the skin between them and the block edge.
//! With `pass_start` Auto, the rings of the last level start at the outer
//! loop and close in on the island, as Outside does.
//! Provenance: our own made-up part (the steps of the report); DXF
//! geometry uses public Autodesk ASCII DXF group codes.

use super::{HeightReference, PassStart};
use crate::area_support::*;
use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::sketch;

const EM10: &str = "EM-1000-4FL";
/// The block and its box stock (mm).
const DX: f64 = 100.0;
const DY: f64 = 60.0;
const DZ: f64 = 30.0;
/// The outer loop's margin past the stock, and the island's half sizes.
const AIR: f64 = 8.0;
const IX: f64 = 30.0;
const IY: f64 = 15.0;

fn rect(layer: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> String {
    format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n10\n{x0}\n20\n{y0}\n10\n{x1}\n20\n{y0}\n10\n{x1}\n20\n{y1}\n10\n{x0}\n20\n{y1}\n")
}

/// The block's stock, the D10 and the drawing (OUTER, INNER, PART), with the
/// stock's XY box.
fn air_world() -> (World, History, (f64, f64, f64, f64)) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: DX, dy: DY, dz: DZ }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == EM10).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, EM10, tool).expect("tool"));
    let (lo, hi) = stock_box(&world);
    // The drawing's origin lands on the middle of the stock's top face.
    let (cx, cy) = ((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let dxf = format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}{}0\nENDSEC\n0\nEOF\n",
        rect("OUTER", cx - DX / 2.0 - AIR, cy - DY / 2.0 - AIR, cx + DX / 2.0 + AIR, cy + DY / 2.0 + AIR),
        rect("INNER", cx - DX / 2.0 + 2.0, cy - DY / 2.0 + 2.0, cx + DX / 2.0 - 2.0, cy + DY / 2.0 - 2.0),
        rect("PART", cx - IX, cy - IY, cx + IX, cy + IY),
    );
    h.execute(&world, ImportDxf::from_bytes(&world, None, "air.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("import dxf"));
    (world, h, (lo.x, lo.y, hi.x, hi.y))
}

fn layer_pick(world: &World, layer: &str) -> GeoSel {
    let (_, sk) = sketch::find(world, "air").expect("air sketch");
    let chains = sk.data.chains().by_layer(layer);
    assert_eq!(chains.len(), 1, "layer {layer} holds one chain");
    GeoSel { entity: "air".into(), feature: FeatureSel::SketchChain(chains[0].id()) }
}

fn air_pocket(world: &World, start: PassStart) -> Toolpath {
    ring_pocket(world, "OUTER", start)
}

fn ring_pocket(world: &World, outer: &str, start: PassStart) -> Toolpath {
    let mut p = pocket(0.0, 0.0);
    if let OpParams::Pocket { pass_start, strategy, stepover, stepdown, top_z, bottom_z, clearance_z, .. } = &mut p {
        *pass_start = start;
        *strategy = PocketStrategy::OffsetRings;
        *stepover = 4.0;
        *stepdown = 4.0;
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -(DZ + 1.0));
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
    }
    let src = SrcRef::Selection(vec![layer_pick(world, outer), layer_pick(world, "PART")]);
    let o = Operation { tool: EM10.into(), src, params: p, stamp: None, setup: None, area: AreaControls::default(), coolant: Default::default(), after: Default::default(), spindle_rpm: None, suppressed: false };
    operation::generate(world, &o, "").map(|(t, _)| t).unwrap_or_else(|e| panic!("{start:?}: {e}"))
}

/// The feed points of the lowest level, in cut order.
fn last_level(t: &Toolpath) -> Vec<Point3> {
    let z = t.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - z).abs() < EPS && (m.to.z - z).abs() < EPS)
        .flat_map(|m| [m.from, m.to])
        .collect()
}

/// The distance in XY from `p` to the island (the part outline), centred
/// on `c`.
fn to_island(p: Point3, c: (f64, f64)) -> f64 {
    ((p.x - c.0).abs() - IX).max(0.0).hypot(((p.y - c.1).abs() - IY).max(0.0))
}

/// The first cut point of the last level, and the farthest one, as
/// distances to the island; with the cut's middle and box.
fn reading(t: &Toolpath) -> (f64, f64, (f64, f64, f64, f64)) {
    let pts = last_level(t);
    assert!(!pts.is_empty(), "the last level cuts");
    let bx = pts.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| {
        (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y))
    });
    let c = ((bx.0 + bx.2) / 2.0, (bx.1 + bx.3) / 2.0);
    let first = to_island(pts[0], c);
    let far = pts.iter().map(|p| to_island(*p, c)).fold(0.0, f64::max);
    (first, far, bx)
}

#[test]
fn auto_rings_start_at_an_outer_loop_that_lies_outside_the_stock() {
    let (world, _h, stock) = air_world();
    let outside = air_pocket(&world, PassStart::Outside);
    let (o_first, o_far, o_box) = reading(&outside);
    // The setup holds: the outer ring (the loop less the radius) runs
    // past the stock on each side, in the air.
    assert!(
        o_box.0 < stock.0 - 1.0 && o_box.1 < stock.1 - 1.0 && o_box.2 > stock.2 + 1.0 && o_box.3 > stock.3 + 1.0,
        "the outer ring lies outside the stock: cut {o_box:?}, stock {stock:?}"
    );
    assert!(o_first > o_far - 1.0, "Outside starts at the outer loop: first {o_first:.3}, farthest {o_far:.3}");
    let auto = air_pocket(&world, PassStart::Auto);
    let (a_first, a_far, _) = reading(&auto);
    assert!(
        a_first > a_far - 1.0,
        "Auto with the outer loop in the air starts at the outer loop: first ring {a_first:.3} mm from the island, \
         the outer ring {a_far:.3} mm (Outside starts at {o_first:.3})"
    );
    assert!(!auto.notes.iter().any(|n| n.contains("is a wall in the stock")), "the open edge is no wall: {:?}", auto.notes);
}

/// The other side of the #5608 law: an outer loop 2 mm inside the stock
/// edge stands on stock, so Auto keeps the core-first order (the first
/// ring of the last level is not the outer ring).
#[test]
fn auto_keeps_the_core_first_order_when_the_outer_loop_stands_on_stock() {
    let (world, _h, _) = air_world();
    let (first, far, _) = reading(&ring_pocket(&world, "INNER", PassStart::Auto));
    assert!(first < far - 1.0, "Auto stays core-first: first ring {first:.3} mm from the island, the outer ring {far:.3} mm");
}
