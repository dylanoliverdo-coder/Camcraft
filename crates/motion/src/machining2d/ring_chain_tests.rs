//! The one chain law on hand-made pieces (#3753). The output of its three
//! callers is pinned to the byte by `tests/machining2d/rest_zigzag_pins.rs`.
//! Provenance: our own fixtures.

use super::*;

fn area() -> Region {
    let pts = [(-5.0, -5.0), (15.0, -5.0), (15.0, 15.0), (-5.0, 15.0)];
    let l = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    Region::new(vec![l]).expect("region")
}

fn open(k: u32, a: (f64, f64), b: (f64, f64)) -> Piece {
    Piece { k, pts: vec![Point2::new(a.0, a.1), Point2::new(b.0, b.1)], closed: false }
}

/// The join leaves an open piece at its last point. From its first point
/// the chord would cross the third piece.
#[test]
fn an_open_piece_is_left_at_its_end() {
    let pieces = [
        open(0, (0.0, 0.0), (10.0, 0.0)),
        open(0, (10.0, 1.0), (0.0, 1.0)),
        open(5, (5.0, 0.3), (5.0, 0.7)),
    ];
    let chains = chain_pieces(&pieces, &area(), &[]);
    assert_eq!(chains, vec![vec![0, 1], vec![2]]);
    let xy: Vec<(f64, f64)> = chain_pass(&pieces, &chains[0]).iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(xy, [(0.0, 0.0), (10.0, 0.0), (10.0, 1.0), (0.0, 1.0)]);
}

/// Two known and different homes are never joined; an unknown home skips
/// nothing.
#[test]
fn only_two_different_known_homes_stop_a_join() {
    let pieces = [open(1, (0.0, 0.0), (10.0, 0.0)), open(0, (10.0, 1.0), (0.0, 1.0))];
    let count = |homes: &[Option<u32>]| chain_pieces(&pieces, &area(), homes).len();
    assert_eq!(count(&[Some(0), Some(1)]), 2);
    assert_eq!(count(&[Some(0), Some(0)]), 1);
    assert_eq!(count(&[Some(0), None]), 1);
    assert_eq!(count(&[]), 1);
}

/// Chords of two chains that cross each other: the later one is cut.
#[test]
fn a_chord_that_crosses_another_chain_is_cut() {
    let pieces = [
        open(0, (-1.0, 0.0), (0.0, 0.0)),
        open(1, (10.0, 10.0), (11.0, 10.0)),
        open(5, (-1.0, 10.0), (0.0, 10.0)),
        open(6, (10.0, 0.0), (11.0, 0.0)),
    ];
    assert_eq!(chain_pieces(&pieces, &area(), &[]), vec![vec![0, 1], vec![2], vec![3]]);
}
