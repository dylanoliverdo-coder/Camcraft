//! #3819: `simulate` grows the column stock's cut history in place. It
//! copied the whole history on each call before, so a program cut one
//! move for each call was quadratic in its moves.
//! Provenance: our own block-and-pass fixtures.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use std::sync::Arc;

fn pass(y: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(-1.0, y, 0.5), Point3::new(5.0, y, 0.5), Some(500.0))
}

fn op(m: &[Move]) -> [SimOp<'_>; 1] {
    [SimOp { moves: m, radius: 0.5, ball: false, cone: None, corner: None }]
}

fn top(dex: &Dexel) -> f64 {
    dex.col(Point2::new(1.0, 1.0)).map_or(f64::NAN, |k| dex.top_at(k))
}

fn cuts(dex: &Dexel) -> usize {
    dex.history.as_ref().map_or(0, |h| h.cuts.len())
}

#[test]
fn a_call_grows_the_history_in_place() {
    let mut dex = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    let before = dex.history.as_ref().map(Arc::as_ptr).expect("a block keeps a history");
    let n = cuts(&dex);
    simulate(&mut dex, &op(&[pass(1.0)])).expect("first pass");
    simulate(&mut dex, &op(&[pass(2.0)])).expect("second pass");
    let after = dex.history.as_ref().map(Arc::as_ptr).expect("the history stays");
    assert_eq!(before, after, "simulate copied the history instead of growing it in place");
    assert!(cuts(&dex) > n, "the passes were not added to the history");
}

#[test]
fn a_shared_history_is_copied_before_it_grows() {
    let mut cut = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    let kept = cut.clone();
    let n = cuts(&kept);
    simulate(&mut cut, &op(&[pass(1.0)])).expect("pass");
    assert_eq!(cuts(&kept), n, "a cut on one stock changed the history of its clone");
    assert!(cuts(&cut) > n, "the pass was not added to the cut stock's history");
    let (a, b) = (cut.history.as_ref().map(Arc::as_ptr), kept.history.as_ref().map(Arc::as_ptr));
    assert_ne!(a, b, "the two stocks still share one history");
    assert!(top(&kept) > top(&cut), "the pass did not cut, or it cut the clone too");
}

#[test]
fn prior_cache_charge_includes_retained_cut_receipts() {
    use super::super::carry_history::Shape;
    use std::mem::{size_of, size_of_val};

    let mut dex = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).unwrap();
    simulate(&mut dex, &op(&[pass(1.0), pass(2.0)])).unwrap();
    let with_history = dex.prior_cache_bytes();
    let history = dex.history.take().unwrap();
    let without_history = dex.prior_cache_bytes();
    assert_eq!(history.cuts.len(), 2, "each straight pass has one receipt");

    // Measure the allocations removed from this very grid. Every Arc
    // allocation carries a strong and a weak counter in addition to its value.
    let arc_header = size_of::<[usize; 2]>();
    let receipt_buffer = size_of_val(history.cuts.as_slice())
        + (history.cuts.capacity() - history.cuts.len()) * size_of_val(&history.cuts[0]);
    let receipt_allocations: usize = history.cuts.iter().map(|receipt| {
        let Shape::Sweep(sweep) = &receipt.shape else { panic!("expected a flat sweep") };
        size_of_val(sweep.as_ref()) + size_of_val(receipt.profile.as_ref()) + 2 * arc_header
    }).sum();
    let removed = size_of_val(history.as_ref()) + arc_header + receipt_buffer + receipt_allocations;
    assert_eq!(with_history, without_history + removed);
}

// #8212: a same-setup prior keeps no cut records. The tiles carry the
// result of each cut; the receipts have no reader and grow with the move
// count. The refusals of `add_ops` still run on every operation.

#[test]
fn a_record_free_prior_keeps_no_cuts_and_cuts_the_same_tiles() {
    let mut recorded = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    let mut free = recorded.clone();
    free.drop_cut_records();
    let moves = [pass(1.0), pass(2.0)];
    let ops = op(&moves);
    simulate(&mut recorded, &ops).expect("recorded passes");
    simulate(&mut free, &ops).expect("free passes");
    assert_eq!(cuts(&free), 0, "the record-free prior kept cut records");
    assert!(cuts(&recorded) > 0, "the ordinary prior kept no receipts to compare");
    assert_eq!((free.nx, free.ny), (recorded.nx, recorded.ny));
    for (a, b) in [
        (free.x0, recorded.x0),
        (free.y0, recorded.y0),
        (free.stock_z, recorded.stock_z),
        (free.cell, recorded.cell),
    ] {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    for k in 0..free.nx * free.ny {
        assert_eq!(free.top_at(k).to_bits(), recorded.top_at(k).to_bits(), "column {k}");
    }
}

#[test]
fn a_record_free_history_still_refuses_the_same_operations() {
    use super::super::carry_history::History;
    let moves = [pass(1.0)];
    let ok = op(&moves);
    // A zero radius fails the tool kind check before any cut is stored.
    let zero = [SimOp { moves: &moves, radius: 0.0, ball: false, cone: None, corner: None }];
    // An infinite travel fails the per-move finiteness check.
    let far = [Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.5), Point3::new(1.0, f64::INFINITY, 0.5), Some(500.0))];
    let infinite = [SimOp { moves: &far, radius: 0.5, ball: false, cone: None, corner: None }];
    for bad in [zero, infinite] {
        let mut recorded = History::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1);
        let mut free = History::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1);
        free.record = false;
        let e_rec = recorded.add_ops(&bad).err();
        let e_free = free.add_ops(&bad).err();
        assert!(e_rec.is_some(), "the ordinary history accepted a bad operation");
        assert_eq!(e_rec, e_free, "the refusal changed for a record-free history");
        assert!(recorded.cuts.is_empty() && free.cuts.is_empty(), "a refused call stored a cut");
    }
    // The same valid operation records on the ordinary history only.
    let mut recorded = History::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1);
    let mut free = History::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1);
    free.record = false;
    recorded.add_ops(&ok).expect("the ordinary history accepts");
    free.add_ops(&ok).expect("the record-free history accepts the same operation");
    assert!(!recorded.cuts.is_empty(), "the ordinary history stored no cut");
    assert!(free.cuts.is_empty(), "the record-free history stored a cut");
}

#[test]
fn a_record_free_prior_charges_no_receipts() {
    let mut free = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    free.drop_cut_records();
    let moves = [pass(1.0), pass(2.0)];
    let ops = op(&moves);
    simulate(&mut free, &ops).expect("passes");
    let history = free.history.as_ref().expect("the history stays");
    assert_eq!(history.cuts.capacity(), 0, "the record-free prior allocated receipt storage");
    let mut recorded = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    simulate(&mut recorded, &ops).expect("passes");
    assert!(free.prior_cache_bytes() < recorded.prior_cache_bytes(),
        "the receipts still charge the prior cache");
}

#[test]
fn a_record_free_cut_grid_is_never_read_as_uncut() {
    use super::super::carry::Body;
    use crate::geometry::cube;

    let mut uncut = Dexel::block(0.0, 0.0, 4.0, 4.0, 1.0, 0.1).expect("block");
    assert!(uncut.history.as_ref().is_some_and(|h| h.is_uncut()), "a fresh block is uncut");

    let mut cut_free = uncut.clone();
    cut_free.drop_cut_records();
    let moves = [pass(1.0)];
    simulate(&mut cut_free, &op(&moves)).expect("cut record-free block");
    let h = cut_free.history.as_ref().expect("record-free history stays until invalidated");
    assert!(h.cuts.is_empty() && !h.active && h.clips.is_empty());
    assert!(!h.is_uncut(), "a record-free cut grid must never answer is_uncut");

    let mut shifted_origin = cut_free.clone();
    shifted_origin.translate_origin(1.0, 2.0, 3.0);
    assert!(shifted_origin.history.is_none(), "translate_origin drops a record-free history");

    let mut shifted_z = cut_free.clone();
    shifted_z.translate_finite(1.0);
    assert!(shifted_z.history.is_none(), "translate_finite drops a record-free history");

    uncut.translate_origin(1.0, 2.0, 3.0);
    assert!(uncut.history.is_some(), "translate_origin keeps an uncut recorded history");

    // Body::on_mesh intersects with an uncut prior's bounds, never a record-free one.
    let mesh = cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(6.0, 6.0, 2.0));
    let body = Body::on_mesh(cut_free, &mesh.facets);
    let bh = body.dex.history.as_ref().expect("mesh history");
    assert_eq!(bh.lo.x, -2.0, "Body::on_mesh did not intersect with a record-free prior");
    assert_eq!(bh.hi.x, 6.0, "Body::on_mesh did not intersect with a record-free prior");
}

/// #9266: `Body::on_mesh` on an already-cut live history preserves its cuts across
/// non-quarter turns, and on a `!record` or turned history keeps `record = false`.
#[test]
fn on_mesh_preserves_recorded_cuts_and_respects_unrecorded_history() {
    use super::super::carry::{Body, LatticeTurn};
    use super::super::carry_tilt::TiltTurn;

    let mesh = crate::geometry::cube(Point3::new(-2.0, -2.0, 0.0), Point3::new(6.0, 6.0, 1.0));
    let mut body = Body::on_mesh(Dexel::from_facets(&mesh.facets, 0.25).expect("grid"), &mesh.facets);
    let cut_pass = [Move::new(MoveKind::Feed, Point3::new(-2.0, 0.0, 0.5), Point3::new(6.0, 0.0, 0.5), Some(500.0))];
    let cut_op = [SimOp { moves: &cut_pass, radius: 1.0, ball: false, cone: None, corner: None }];
    simulate(&mut body.dex, &cut_op).expect("cut on mesh body");

    let rebuilt = Body::on_mesh(body.dex, &mesh.facets);
    let h = rebuilt.dex.history.as_ref().expect("history");
    assert!(h.record && !h.cuts.is_empty(), "on_mesh dropped recorded cuts");

    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let turn = TiltTurn::from_matrix([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]], [0.0; 3]).expect("30 deg");
    let turned = rebuilt.carry_tilted(&turn).expect("30 deg carry");
    let cut_k = turned.dex.col(Point2::new(0.0, 0.0)).expect("cut col");
    assert!((turned.dex.top_at(cut_k) - 0.5).abs() < 1e-6, "cut top lost at 30 deg: {}", turned.dex.top_at(cut_k));
    let uncut_k = turned.dex.col(Point2::new(-4.0 * s, 4.0 * c)).expect("uncut col");
    assert!((turned.dex.top_at(uncut_k) - 1.0).abs() < 1e-6, "uncut top wrong at 30 deg: {}", turned.dex.top_at(uncut_k));

    let q = LatticeTurn::from_matrix([[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], [0.0; 3]).expect("quarter");
    let quartered = rebuilt.carry(&q).expect("quarter carry");
    let moved_rebuilt = Body::on_mesh(quartered.dex, &mesh.facets);
    assert!(!moved_rebuilt.dex.history.as_ref().expect("history").record, "moved prior must stay record=false");
}
