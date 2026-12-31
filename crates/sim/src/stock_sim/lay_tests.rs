//! Unit tests of the grids laid over each other (#9212): each result is the one of a cell by cell reading.
//! Provenance: our own tests.

use super::super::dexel::Dexel;

fn grid(cuts: &[(usize, usize, usize, usize, f64)]) -> Dexel {
    let mut d = Dexel::block(0.0, 0.0, 150.0, 90.0, 10.0, 1.0).expect("block");
    for &(x0, x1, y0, y1, z) in cuts {
        for iy in y0..y1 {
            for ix in x0..x1 {
                d.set(iy * 150 + ix, z);
            }
        }
    }
    d
}

#[test]
fn each_column_takes_the_higher_or_the_lower_height() {
    let mut flat = grid(&[]);
    flat.fill(4.0);
    let mut void = grid(&[]);
    void.fill(f64::NEG_INFINITY);
    let all = [grid(&[]), flat, void, grid(&[(3, 9, 2, 7, 1.0), (100, 140, 70, 88, 6.0)]), grid(&[(5, 80, 5, 80, 3.0), (6, 7, 6, 7, f64::NAN), (0, 4, 0, 90, f64::NEG_INFINITY)])];
    for a in &all {
        for b in &all {
            let (mut up, mut down) = (a.clone(), a.clone());
            up.raise_to(b).expect("one lattice");
            down.lower_to(b).expect("one lattice");
            for k in 0..a.cells() {
                let (x, y) = (a.top_at(k), b.top_at(k));
                let unknown = x.is_nan() || y.is_nan();
                assert!(if unknown { up.top_at(k).is_nan() && down.top_at(k).is_nan() } else { up.top_at(k) == x.max(y) && down.top_at(k) == x.min(y) }, "{k}: {x} {y}");
            }
        }
    }
    let mut a = grid(&[]);
    assert!(a.raise_to(&Dexel::block(0.0, 0.0, 150.0, 90.0, 10.0, 0.5).expect("block")).is_err());
    assert!(a.lower_to(&Dexel::block(1.0, 0.0, 151.0, 90.0, 10.0, 1.0).expect("block")).is_err());
}

#[test]
fn the_columns_outside_a_box_go() {
    for (lo, hi) in [(0.0, 150.0), (10.0, 20.0), (64.0, 128.0), (-5.0, 63.9), (200.0, 300.0)] {
        let a = grid(&[(3, 9, 2, 7, 1.0)]);
        let mut d = a.clone();
        d.keep_columns(|x| x > lo && x < hi, |y| y < 70.0);
        for k in 0..a.cells() {
            let q = a.center(k % 150, k / 150);
            let want = if q.x > lo && q.x < hi && q.y < 70.0 { a.top_at(k) } else { f64::NEG_INFINITY };
            assert_eq!(d.top_at(k), want, "{q:?} of {lo} to {hi}");
        }
    }
}
