//! Pins of #10215: thin metal between two walls that are not parallel is held at each
//! angle, and a cut that leaves none gives no line of metal.
//! Provenance: our own synthetic fixtures; the widths are plane geometry.

use super::*;

const HALF: f64 = 20.0;

/// A place `u` along a side of the blank and `v` out from its middle, for each of the four.
fn at_side(side: usize, u: f64, v: f64) -> (f64, f64) {
    [(v, u), (-v, u), (u, v), (u, -v)][side]
}

/// All of the top of the blank is cut away down to Z10, up to a wall that is `skin` inside
/// the side at its middle and turned by `slant` degrees. The passes are `long` to each end.
fn slanted(side: usize, skin: f64, slant: f64, long: f64) -> CarriedStock {
    let (mut stock, (s, c)) = (block(HALF), slant.to_radians().sin_cos());
    let pass = |k: u32| {
        let v = HALF - skin - 5.0 / c - 4.0 * f64::from(k);
        let end = |u: f64| {
            let (x, y) = at_side(side, u, v + u * s / c);
            [x, y, 10.0]
        };
        feed(end(-long), end(long))
    };
    let moves: Vec<Move> = (0..12).map(pass).collect();
    cut(&mut stock, &moves, 5.0, FLAT);
    stock
}

/// The places in the middle of that skin where it is thinner than a cell and thicker than
/// the rounding of two walls, 0.1 mm apart, and those of them that read lower than the blank.
fn skin_places(side: usize, skin: f64, slant: f64, long: f64, deg: f64) -> (usize, usize) {
    let by = turn(2, deg);
    let seen = body(slanted(side, skin, slant, long).carry_read(&by, TiltRead::Covering).expect("carry"));
    let end = long.min(HALF) - 0.05;
    let steps = (20.0 * end) as i32;
    let places = (0..=steps).map(|i| -end + 0.1 * f64::from(i)).filter_map(|u| {
        let wide = skin - u * slant.to_radians().tan();
        (wide > 0.0021 && wide < CELL).then(|| at_side(side, u, HALF - 0.5 * wide))
    });
    let tops: Vec<f64> = places.map(|(x, y)| top_over(&seen, &by, x, y)).collect();
    (tops.len(), tops.iter().filter(|z| **z < TOP - 1e-6).count())
}

/// Before the repair, only a skin that was parallel to 0.00006 degrees was held.
#[test]
fn a_slanted_skin_at_a_side_of_the_blank_is_metal_at_each_place() {
    let mut open = Vec::new();
    for side in 0..4 {
        for slant in [0.0, 0.0001, 0.001, 0.01, 0.1, 1.0, 5.0, 20.0] {
            for (slant, deg) in [(slant, 0.02), (-slant, 5.0)] {
                for skin in [0.003, 0.04, 0.2, 0.37] {
                    let (all, air) = skin_places(side, skin, slant, 30.0, deg);
                    assert!(all >= 5, "side {side}, {slant} degrees, {skin} mm: {all} places");
                    if air > 0 {
                        open.push((side, slant, skin, air, all));
                    }
                }
            }
        }
    }
    assert!(open.is_empty(), "{} skins read as air (side, degrees, mm, open places, places): {open:?}", open.len());
}

/// A skin that ends at thicker metal: the passes stop 8 mm to each side of its middle.
#[test]
fn a_short_slanted_skin_is_metal_at_each_place() {
    for side in 0..4 {
        for (slant, deg) in [(0.02, 0.3), (-0.3, 30.0)] {
            let (all, air) = skin_places(side, 0.05, slant, 8.0, deg);
            assert!(all > 100 && air == 0, "side {side}, {slant} degrees: {air} of {all} places read as air");
        }
    }
}

/// The control: a wall outside the blank leaves nothing, at each angle.
#[test]
fn a_slanted_cut_through_the_side_gives_no_thin_metal() {
    for side in 0..4 {
        for slant in [0.0_f64, 0.0001, 0.01, 0.1, 1.0] {
            for slant in [slant, -slant] {
                let past = 30.0 * slant.abs().to_radians().tan();
                let made = body(slanted(side, -past, slant, 30.0));
                let lines = made.dex.history.expect("record").thin(CELL).len();
                assert_eq!(lines, 0, "side {side}, {slant} degrees");
            }
        }
    }
}

/// Up to 60 degrees, a wedge between a wall and the side of the blank gets lines where it
/// gets wider, and not only at its tip.
#[test]
fn a_wedge_at_a_large_angle_gets_lines_past_its_tip() {
    for side in 0..4 {
        for slant in [30.0, 45.0, 58.0, -30.0, -45.0, -58.0] {
            let made = body(slanted(side, 0.0, slant, 30.0));
            let (x, y) = at_side(side, 0.0, HALF);
            let lines = made.dex.history.expect("record").thin(CELL);
            // The places of the crossing are at most 0.02 mm from the tip.
            let past = lines.iter().filter(|f| (0.03..1.0).contains(&(f.x - x).hypot(f.y - y))).count();
            assert!(past > 0, "side {side}, {slant} degrees: no line past the tip");
        }
    }
}

/// Under 0.002 mm a skin is the rounding of two walls, at each angle.
#[test]
fn a_skin_that_is_only_rounding_gives_no_thin_metal() {
    for slant in [0.0, 0.0001, -0.0001] {
        let made = body(slanted(0, 0.0015, slant, 30.0));
        let lines = made.dex.history.expect("record").thin(CELL).len();
        assert_eq!(lines, 0, "{slant} degrees");
    }
}

/// Two slots leave a rib that is 0.05 mm wide at one end and 0.55 mm at the other. No line
/// of it stands outside the metal, and none where the rib is as wide as a cell.
#[test]
fn a_rib_between_two_slots_that_are_not_parallel_is_metal_at_each_place() {
    let mut stock = block(HALF);
    // The left wall is at X0. The right one goes from X0.05 to X0.55 over the 40 mm.
    let (s, c) = (0.5_f64 / 40.0).atan().sin_cos();
    let right = |y: f64| [0.3 + 5.0 / c + y * s / c, y, 10.0];
    cut(&mut stock, &[feed([-5.0, -25.0, 10.0], [-5.0, 25.0, 10.0]), feed(right(-25.0), right(25.0))], 5.0, FLAT);
    let wide = |y: f64| 0.3 + y * s / c;
    let z5 = turn(2, 5.0);
    let made = body(stock);
    let lines = made.dex.history.as_ref().expect("record").thin(CELL);
    let rib: Vec<(f64, f64)> = lines.iter().map(|f| (f.x, f.y)).filter(|p| p.0.abs() < 2.0 && p.1.abs() < 19.9).collect();
    assert!(rib.len() > 130, "{} lines", rib.len());
    let air = rib.iter().find(|(x, y)| !(*x > 0.0 && *x < wide(*y)));
    let most = rib.iter().map(|p| wide(p.1)).fold(0.0, f64::max);
    assert!(most < CELL + 0.001, "a line where the rib is {most} mm wide");
    assert!(air.is_none(), "a line of metal in the air at {air:?}");
    let seen = body(CarriedStock::Column(made).carry_read(&z5, TiltRead::Covering).expect("carry"));
    let ys = (0..780).map(|j| -19.5 + 0.05 * f64::from(j));
    let air = ys.filter(|&y| top_over(&seen, &z5, 0.5 * wide(y), y) < TOP - 1e-6).count();
    assert_eq!(air, 0, "of 780 places of the rib");
}

/// A quarter turn too: two narrow slots leave a rib that is up to 0.05 mm wide and less
/// than 1 mm long, 1.1 degrees from parallel. It stands to the top of the blank, and no
/// other metal stands over Z17.72. Before the repair, the side ended there, 2.28 mm short.
#[test]
fn the_side_reaches_a_short_rib_between_slanted_slots() {
    let mut stock = block(8.0);
    for (r, a, b) in [
        (1.72387, [0.13136, 2.67531, 16.45554], [9.97754, -7.33130, 16.45554]),
        (1.72387, [5.95053, 1.86427, 15.24048], [6.58973, 1.18944, 15.24048]),
        (3.88409, [-12.30465, 2.29964, 6.11003], [16.15029, -8.45815, 6.11003]),
        (3.88409, [-5.37699, 7.73353, 16.38892], [14.19577, 1.10752, 16.38892]),
        (1.02580, [7.75103, -0.39940, 15.41422], [4.10500, 2.16007, 15.41422]),
        (1.02580, [5.44967, -1.29342, 12.65990], [-4.07236, 4.59918, 12.65990]),
        (4.0, [-12.0, -6.85275, 17.71418], [12.0, -6.85275, 17.71418]),
        (4.0, [-12.0, 6.85275, 17.71418], [12.0, 6.85275, 17.71418]),
    ] {
        cut(&mut stock, &[feed(a, b)], r, FLAT);
    }
    let turned = body(stock.carry_through(&turn(0, 90.0)).expect("carry"));
    let side = turned.side_reach().expect("a side").0.y;
    assert!((side + TOP).abs() < 0.005, "the side is at {side}");
}
