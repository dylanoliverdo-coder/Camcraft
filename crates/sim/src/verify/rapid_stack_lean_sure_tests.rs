//! The reviews of PR #9812 (#9769): what a leaning cut leaves between two lines of the
//! lattice stays named. Our own synthetic slots; no vendor material consulted.

use super::*;

/// A cutter of radius 5 with a shank and a holder of radius `r`.
fn straight(flute_len: f64, r: f64, shank_len: f64, holder_len: f64) -> ToolGeom {
    ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len, shank_radius: r, shank_len, holder_radius: r, holder_len }
}

/// At how many of 40 places in Y, 0.0317 mm apart, the last move of `path` is named.
fn named(t: &ToolGeom, cell: f64, path: impl Fn(f64) -> Vec<Move>) -> usize {
    let hit = |k: i32| {
        let moves = path(f64::from(k) * 0.0317);
        let last = moves.len() - 1;
        verify_ahead(moves, t, false, Some(cell)).iter().any(|w| matches!(w, Warning::ShankHit { at, .. } if *at == last))
    };
    (0..40).filter(|&k| hit(k)).count()
}

/// Two slots along the lean with a wall of `wall` mm between them, then a rapid whose axis
/// is `off` mm beside the middle of the wall.
fn beside_a_wall(wall: f64, off: f64) -> impl Fn(f64) -> Vec<Move> {
    move |y0: f64| {
        let slot = |y: f64| go(MoveKind::Feed, (-45.0, y, 4.0), (-20.0, y, 4.0), lean_x(45.0));
        let y = y0 + off;
        let far = go(MoveKind::Rapid, (-64.3, y, 500.0), (-64.3, y, 500.0), lean_x(45.0));
        let rapid = go(MoveKind::Rapid, (-64.3, y, -27.8), (-61.3, y, -27.8), lean_x(45.0));
        vec![slot(y0 - 5.0 - 0.5 * wall), slot(y0 + 5.0 + 0.5 * wall), far, rapid]
    }
}

/// Review 6549416472: a wall that no cut took stands between two slots along the lean.
/// The shank and the holder are as wide as the cutter, and the wall goes through them 2 mm
/// from their middle. Each cut covers the lines on its own side of the wall.
#[test]
fn a_thin_wall_between_two_leaning_slots_is_named() {
    let t = straight(60.0, 5.0, 4.0, 12.0);
    for (wall, cell) in [(0.05, 0.625), (0.1, 0.625), (0.2, 0.625), (0.3, 0.625), (0.2, 1.0), (0.4, 1.0)] {
        assert_eq!(named(&t, cell, beside_a_wall(wall, 2.0)), 40, "a wall of {wall} mm, cells of {cell} mm");
    }
}

/// One slot along the lean, then a rapid 3 mm back and 16 mm down it.
fn down_the_slot(y: f64) -> Vec<Move> {
    let down = 16.0 * std::f64::consts::FRAC_1_SQRT_2;
    let cut = go(MoveKind::Feed, (-50.0, y, 20.0), (-20.0, y, 20.0), lean_x(45.0));
    let back = go(MoveKind::Rapid, (-20.0, y, 20.0), (-23.0, y, 20.0), lean_x(45.0));
    vec![cut, back, go(MoveKind::Rapid, (-23.0, y, 20.0), (-23.0 - down, y, 20.0 - down), lean_x(45.0))]
}

/// Review 6548385892: a shank 0.15 mm wider than the cutter rubs on the two side walls of the
/// slot, between the lines. One that is narrower by more than a cell is sure to be clear.
#[test]
fn a_shank_a_little_wider_than_its_slot_is_named_and_a_thin_one_is_clear() {
    assert_eq!(named(&straight(26.0, 5.15, 15.0, 10.0), 0.625, down_the_slot), 40, "wider");
    assert_eq!(named(&straight(26.0, 4.3, 15.0, 10.0), 0.625, down_the_slot), 0, "narrower");
}

/// A shank and a holder 0.9 mm wide on cells of 2 mm, whose lines are 1 mm apart across the
/// slot. At some of the places no line is in the band, so only a line beside it stands for the
/// wall that the band goes through.
#[test]
fn metal_nearest_to_a_line_beside_the_band_is_named() {
    assert_eq!(named(&straight(60.0, 0.45, 4.0, 12.0), 2.0, beside_a_wall(0.05, 0.3)), 40);
}

/// Along the tool: the holder goes 0.2 mm past the ends of the flutes, into the metal over
/// them. A guard: the lines alone show it too, because each of them meets the end face.
#[test]
fn metal_past_the_end_of_the_flutes_is_named() {
    let t = straight(20.0, 3.0, 2.0, 6.0);
    // The slot is 20 mm up the axis. The far end of the holder is 28 mm up.
    let path = |past: f64| {
        move |y: f64| {
            let off = (8.0 - past) * std::f64::consts::FRAC_1_SQRT_2;
            let cut = go(MoveKind::Feed, (0.0, y - 12.0, 8.0), (0.0, y + 12.0, 8.0), lean_x(45.0));
            vec![cut, go(MoveKind::Rapid, (-off, y - 1.0, 8.0 - off), (-off, y + 1.0, 8.0 - off), lean_x(45.0))]
        }
    };
    assert_eq!(named(&t, 0.625, path(0.2)), 40, "0.2 mm past the end");
    assert_eq!(named(&t, 0.625, path(-1.0)), 0, "1 mm short of it");
}
