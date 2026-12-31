//! #9418: tests of [`super`], on our own synthetic parts. The chamfered block
//! in a 40 x 40 x 30 box is the part of the issue.

use super::*;
use crate::geometry::cube;
use crate::multiaxis::curve_links::audit_links;

const R: f64 = 3.0;
/// The lean of the ball on the lower edge of the chamfer, about 60 degrees.
const LEAN: [f64; 3] = [-0.8632094877932468, 0.0, 0.504845897461513];
const TIP: Point3 = Point3 { x: -20.0, y: 0.0, z: 20.5 };

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn boxed(lo: Point3, hi: Point3) -> Vec<Triangle> {
    cube(lo, hi).facets.to_vec()
}

/// The raw box, bottom on Z 0. The part stops at Z 25.
fn stock() -> Vec<Triangle> {
    boxed(p(-20.0, -20.0, 0.0), p(20.0, 20.0, 30.0))
}

fn chamfer_block() -> Vec<Triangle> {
    let (e, flat, top) = (20.5, 12.0, 25.0);
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, e), (flat, top), (-flat, top), (-20.0, e)];
    let at = |k: usize, y: f64| p(ring[k % 6].0, y, ring[k % 6].1);
    let mut f = Vec::new();
    for k in 0..6 {
        f.push(Triangle::new(at(k, -20.0), at(k + 1, 20.0), at(k + 1, -20.0)));
        f.push(Triangle::new(at(k, -20.0), at(k, 20.0), at(k + 1, 20.0)));
    }
    for k in 1..5 {
        f.push(Triangle::new(at(0, -20.0), at(k, -20.0), at(k + 1, -20.0)));
        f.push(Triangle::new(at(0, 20.0), at(k + 1, 20.0), at(k, 20.0)));
    }
    f
}

fn params() -> CurveParams {
    CurveParams { tool_diameter: 2.0 * R, clearance_z: 60.0, retract_z: Some(45.0), feed: 500.0, plunge_feed: 120.0, climb: true }
}

fn control() -> AxisControl {
    AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(75.0) }
}

/// The lower edge of the chamfer at X`x`.
fn edge(x: f64) -> Vec<Point3> {
    vec![p(x, -20.0, 20.5), p(x, 20.0, 20.5)]
}

/// The path along `chains`; `open` is the answer for the operations ahead.
fn path(chains: &[Vec<Point3>], facets: &[Triangle], raw: &[Triangle], open: bool) -> Toolpath {
    contour_curve_in(chains, facets, &params(), &control(), None, LeaveStock { raw, open: &mut |_| open })
        .unwrap_or_else(|e| panic!("the edges did not post: {e}"))
}

/// The way out from `tip` under `axis`, with nothing cut ahead.
fn way(tip: Point3, axis: [f64; 3], hop_z: f64, facets: &[Triangle], raw: &[Triangle]) -> Way {
    Leave::new(R, hop_z, 500.0, facets, LeaveStock { raw, open: &mut |_| false }).way_out(tip, axis)
}

fn back(way: Way) -> f64 {
    let Way::Back(l) = way else { panic!("no slide: {way:?}") };
    l
}

/// How far (mm) the ball crosses into the box `lo`..`hi` on `m`, or 0.
fn entry(m: &crate::cl::Move, lo: Point3, hi: Point3) -> f64 {
    let a = m.axis.unwrap_or([0.0, 0.0, 1.0]);
    let (from, to) = (along(m.from, a, R), along(m.to, a, R));
    (0..=400).map(|i| f64::from(i) / 400.0).fold(0.0, |deep: f64, t| {
        let c = p(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t, from.z + (to.z - from.z) * t);
        let off = c - p(c.x.clamp(lo.x, hi.x), c.y.clamp(lo.y, hi.y), c.z.clamp(lo.z, hi.z));
        deep.max(R - off.dot(off).sqrt())
    })
}

/// The moves that go up from Z20.5, each with the one before it.
fn leaves(path: &Toolpath) -> Vec<(usize, &crate::cl::Move)> {
    let off_the_edge = |m: &crate::cl::Move| (m.from.x.abs() - 20.0).abs() < 1e-3 && (m.from.z - 20.5).abs() < 1e-3 && m.to.z > m.from.z + 1e-3;
    path.moves.iter().enumerate().filter(|(_, m)| off_the_edge(m)).collect()
}

#[test]
fn a_leaning_edge_leaves_along_the_tool_axis_before_the_retract() {
    let path = path(&[edge(-20.0), edge(20.0)], &chamfer_block(), &stock(), false);
    for x in [-20.0, 20.0] {
        let cut = |m: &crate::cl::Move| m.kind == MoveKind::Feed && (m.to.x - x).abs() < 1e-3 && (m.to.z - 20.5).abs() < 1e-3;
        assert!(path.moves.iter().any(cut), "the edge at X{x} is cut");
    }
    let across = |m: &crate::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 30.0 && m.from.z == 45.0 && m.to.z == 45.0;
    assert!(path.moves.iter().any(across), "the link between the edges stays at Retract");
    let leaves = leaves(&path);
    assert_eq!(leaves.len(), 2, "one leave off each edge");
    for (i, m) in leaves {
        let a = m.axis.expect("the leave holds the lean of the edge");
        assert!(a[2] > 0.4 && a[2] < 0.6 && a[0].abs() > 0.8, "the edge leans about 60 deg: {a:?}");
        let d = m.to - m.from;
        let l = d.x * a[0] + d.y * a[1] + d.z * a[2];
        let off = m.to - along(m.from, a, l);
        assert!(l > 0.15 && l < 8.0 && off.dot(off).sqrt() < 1e-6, "not along the axis: {m:?}");
        assert!(m.kind == MoveKind::Feed && m.feed == Some(500.0), "the slide in the slot of the cut is a feed: {m:?}");
        let rise = &path.moves[i + 1];
        assert!(rise.kind == MoveKind::Rapid && rise.to.x == rise.from.x && rise.to.y == rise.from.y && rise.to.z == 45.0, "{rise:?}");
        let deep = entry(rise, p(-20.0, -20.0, 0.0), p(20.0, 20.0, 30.0));
        assert!(deep <= 0.01, "the rise takes the ball {deep:.4} mm into the stock: {rise:?}");
    }
    assert!(path.notes.is_empty(), "{:?}", path.notes);
}

/// The review of #9494: under 30 degrees of lean the rise took more than the
/// gouge tolerance of 0.01 mm out of a stock wall, 0.0124 mm at 15 degrees.
#[test]
fn the_rise_beside_a_stock_wall_keeps_the_gouge_tolerance_at_each_lean() {
    let (lo, hi) = (p(-20.0, -20.0, 0.0), p(20.0, 20.0, 40.0));
    let (part, raw) = (boxed(lo, p(20.0, 20.0, 20.5)), boxed(lo, hi));
    for lean in [5.0_f64, 10.0, 15.0, 20.0, 25.0, 30.0, 45.0, 60.0, 75.0] {
        let (s, c) = lean.to_radians().sin_cos();
        let axis = [-s, 0.0, c];
        let mut b = PathBuilder::new(TIP);
        b.set_axis(Some(axis));
        Leave::new(R, 55.0, 500.0, &part, LeaveStock { raw: &raw, open: &mut |_| false }).lift_out(&mut b, Some(axis));
        let rise = b.moves().last().expect("a rise");
        assert!(rise.kind == MoveKind::Rapid && rise.to.z == 55.0, "{lean} deg: {rise:?}");
        let deep = entry(rise, lo, hi);
        assert!(deep <= 0.01, "{lean} deg: the ball goes {deep:.4} mm into the stock");
    }
}

/// A tower beside the cut, and a plate under it, used to pull the slide out
/// past Retract. The rise does not come to them.
#[test]
fn a_far_tower_and_a_low_plate_do_not_pull_the_leave() {
    let near = back(way(TIP, LEAN, 45.0, &chamfer_block(), &stock()));
    let mut facets = chamfer_block();
    facets.extend(boxed(p(-75.0, -10.0, 0.0), p(-65.0, 10.0, 55.0)));
    facets.extend(boxed(p(-150.0, -20.0, 0.0), p(150.0, 20.0, 5.0)));
    let far = back(way(TIP, LEAN, 45.0, &facets, &stock()));
    assert!((near - far).abs() < 1e-6, "far geometry moved the leave: {near} and {far}");
    let path = path(&[edge(-20.0)], &facets, &stock(), false);
    let top = path.moves.iter().fold(0.0f64, |z, m| z.max(m.from.z).max(m.to.z));
    assert!(top < 46.0, "the leave climbed to {top}");
}

/// The hop stays at the end of the slide when that is above Retract: else the
/// next rapid goes back down. The stock is a thin sheet along the slide.
#[test]
fn a_slide_above_the_hop_does_not_descend() {
    let sheet = boxed(p(-55.0, -0.2, 0.0), p(-18.0, 0.2, 90.0));
    let hop = 25.0;
    let mut b = PathBuilder::new(TIP);
    b.set_axis(Some(LEAN));
    let z = Leave::new(R, hop, 500.0, &[], LeaveStock { raw: &sheet, open: &mut |_| false }).lift_out(&mut b, Some(LEAN));
    let slide = b.moves().first().expect("the slide");
    assert!(slide.kind == MoveKind::Feed && slide.to.z > hop + 0.5, "the slide must end above the hop: {slide:?}");
    assert!(z >= slide.to.z, "the rise dropped from {} to {z}", slide.to.z);
    assert!(b.moves().iter().all(|m| m.to.z >= m.from.z), "the leave went down: {:?}", b.moves());
}

/// The review of #9494: no test held the check of the slide against the part.
/// The post stands in the way of the slide only, not of the rise at its end.
#[test]
fn a_post_in_the_way_stops_the_slide() {
    let mut facets = chamfer_block();
    assert!(back(way(TIP, LEAN, 45.0, &facets, &stock())) < 1.0, "without the post the slide is short");
    // More stock at the side makes the slide long enough to come to the post.
    let wide = boxed(p(-32.0, -20.0, 0.0), p(20.0, 20.0, 30.0));
    let free = back(way(TIP, LEAN, 45.0, &facets, &wide));
    facets.extend(boxed(p(-28.0, -10.0, 22.0), p(-26.0, 10.0, 26.0)));
    assert_eq!(way(TIP, LEAN, 45.0, &facets, &wide), Way::Blocked, "the free slide is {free} mm long, through the post");
}

/// Where no slide clears, the tool does not go through the stock at rapid.
#[test]
fn a_leave_with_no_clear_way_rises_at_feed_with_a_note() {
    let mut facets = chamfer_block();
    facets.extend(boxed(p(-28.0, -30.0, 22.0), p(-26.0, 30.0, 26.0)));
    let wide = boxed(p(-32.0, -20.0, 0.0), p(20.0, 20.0, 30.0));
    let held = path(&[edge(-20.0)], &facets, &wide, false);
    let (_, m) = leaves(&held)[0];
    assert!(m.kind == MoveKind::Feed && m.to.x == m.from.x && m.to.z == 45.0, "a rapid through standing stock: {m:?}");
    assert_eq!(held.notes, [BLOCKED]);
}

/// The operations ahead are asked at the ball centre, and only where the raw
/// stock is in the way. Where they took the metal, the rise is a plain rapid.
#[test]
fn a_leave_that_the_operations_ahead_cleared_does_not_slide() {
    let path = path(&[edge(-20.0)], &chamfer_block(), &stock(), true);
    let leaves = leaves(&path);
    let (_, m) = leaves[0];
    assert!(leaves.len() == 1 && m.kind == MoveKind::Rapid && m.to.x == m.from.x && m.to.z == 45.0, "{m:?}");

    let mut asked = Vec::new();
    let mut open = |c: Point3| {
        asked.push(c);
        true
    };
    let (part, raw) = (chamfer_block(), stock());
    assert_eq!(Leave::new(R, 45.0, 500.0, &part, LeaveStock { raw: &raw, open: &mut open }).way_out(TIP, LEAN), Way::Up);
    assert_eq!(Leave::new(R, 45.0, 500.0, &part, LeaveStock { raw: &[], open: &mut open }).way_out(TIP, LEAN), Way::Up);
    assert_eq!(asked, [along(TIP, LEAN, R)]);
}

/// The operations ahead say nothing about the part: a rise into it is no
/// clear rise, whatever they cut.
#[test]
fn an_open_stock_does_not_clear_a_rise_into_the_part() {
    let mut facets = chamfer_block();
    facets.extend(boxed(p(-40.0, -30.0, 35.0), p(20.0, 30.0, 40.0)));
    let (raw, mut open) = (stock(), |_: Point3| true);
    let way = Leave::new(R, 45.0, 500.0, &facets, LeaveStock { raw: &raw, open: &mut open }).way_out(TIP, LEAN);
    assert_ne!(way, Way::Up);
}

/// The link audit sweeps a feed that leaves a cut, and not the cuts.
#[test]
fn the_link_audit_reads_a_leave_at_feed() {
    let block = chamfer_block();
    let boxes = vec![[f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY, f64::INFINITY]; block.len()];
    let moves = [crate::cl::Move::new(MoveKind::Feed, p(-30.0, 0.0, 10.0), p(30.0, 0.0, 10.0), Some(500.0))];
    assert!(audit_links(&moves, &[], &block, &boxes, R, 0.01).is_ok(), "a cut is not a link");
    let refused = audit_links(&moves, &[0], &block, &boxes, R, 0.01).expect_err("a leave through the part");
    assert!(refused.to_string().contains("the leaving link"), "{refused}");
}
