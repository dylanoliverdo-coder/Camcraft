//! #6125, #9909: the band and the drawn walls of a paired thread.

use super::*;

/// A thread from Z 0 to 10.
const Z: [f64; 2] = [0.0, 10.0];

/// A synthetic M3 x 0.5 STI thread: declared minor r 1.5648.
fn sti(insert: Option<f64>) -> Thread {
    Thread { xy: Point2::new(0.0, 0.0), major: 2.0 * (1.5648 + crate::machining2d::THREAD_DEPTH_PER_PITCH * 0.5), pitch: 0.5, insert, from_hole: true, z: Z }
}

/// A thread mill in a hole of diameter `d`.
fn mill(d: f64, pitch: f64) -> Thread {
    Thread { xy: Point2::new(0.0, 0.0), major: d + 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * pitch, pitch, insert: None, from_hole: true, z: Z }
}

fn tap(major: f64, pitch: f64) -> Thread {
    Thread { xy: Point2::new(0.0, 0.0), major, pitch, insert: None, from_hole: false, z: Z }
}

#[test]
fn a_tap_drill_for_an_insert_is_judged_from_the_drawn_wall() {
    // Without the insert: the 6H TD1 (0.14 at 0.5 pitch), so a Ø3.15
    // drill is judged at Ø3.01 - still past a Ø3.0 drawn wall.
    let plain = band(sti(None), 3.15).expect("in the band").expect("granted");
    assert!((plain - 0.14).abs() < 1e-12, "{plain}");
    // With it: judged at Ø3.15 less (D1 + TD1 - 3.0), inside the wall.
    let ins = band(sti(Some(3.0)), 3.15).expect("in the band").expect("granted");
    // D1 is that of the insert's thread, and not the declared hole.
    let d1 = 3.0 + 0.216_506_35 * 0.5;
    let top = d1 + 0.14;
    assert!((ins - (top - 3.0)).abs() < 1e-9 && 3.15 - ins < 3.0, "{ins}");
    // A drill under the drawn wall gets nothing; one past the top none.
    assert_eq!(band(sti(Some(3.0)), 2.9), Ok(None));
    assert!(band(sti(Some(3.0)), top + 0.01).is_err());
    // Between the nominal and D1 is the insert's band, not the plain one's.
    assert_eq!(band(sti(None), 3.05), Ok(None));
    assert!(matches!(band(sti(Some(3.0)), 3.05), Ok(Some(_))));
    // The model may draw the hole at the nominal or at the STI minor.
    let walls: Vec<f64> = sti(Some(3.0)).walls().iter().map(|w| w.r).collect();
    assert!(walls.len() == 2 && (walls[0] - 0.5 * d1).abs() < 1e-8 && walls[1] == 1.5, "{walls:?}");
}

#[test]
fn the_band_is_never_wider_than_the_one_of_the_declared_hole() {
    // Holes from under D1 to the top of the band: M6 x 1, M8 x 1, M8 x 1.25,
    // and the insert of an M3 x 0.5.
    for (lo, pitch, insert) in [(4.90, 1.0, None), (6.90, 1.0, None), (6.63, 1.25, None), (3.0, 0.5, Some(3.0))] {
        for k in 0..=30 {
            let d = lo + 0.01 * f64::from(k);
            let t = Thread { insert, ..mill(d, pitch) };
            let old = d + td1_6h(pitch).expect("TD1");
            assert!(band(t, old + 1e-6).is_err(), "{d} x {pitch}: the band goes over {old}");
        }
    }
    assert!(band(mill(4.91, 1.0), 5.15).is_err() && band(mill(4.917, 1.0), 5.15).is_ok());
}

#[test]
fn a_thread_mills_hole_in_a_table_band_is_drawn_at_that_sizes_d1() {
    let d1 = 8.0 - 1.0825 * 1.25;
    // M8 x 1.25: the hole at D1, at a Ø6.8 pilot and at Ø6.65.
    for d in [6.647, 6.8, 6.65] {
        assert!((mill(d, 1.25).d1() - d1).abs() < 1e-3, "{d}: {}", mill(d, 1.25).d1());
        // The top of the band is that size's too, and not the pilot's + TD1.
        assert!(band(mill(d, 1.25), 6.91).is_ok() && band(mill(d, 1.25), 6.95).is_err(), "{d}");
    }
    // No table size: the hole is its own minor. A tap states its size.
    assert!((mill(7.5, 1.25).d1() - 7.5).abs() < 1e-9);
    assert!((Thread { from_hole: false, ..mill(6.8, 1.25) }.d1() - 6.8).abs() < 1e-9);
}

#[test]
fn a_pilot_hole_is_never_the_wall_at_d1() {
    // Each row of the tables, and the fine sizes that a tap can state.
    let fine = [(1.6, 0.35), (2.0, 0.25), (2.5, 0.35), (3.0, 0.35)].map(|(d, p)| ThreadSpec::custom(d, p, ThreadHand::Right));
    let rows = STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un)).map(|r| ThreadSpec::standard(r, ThreadHand::Right));
    for spec in rows.chain(fine) {
        let (Ok(pilot), [w]) = (tap_drill(&spec), &tap(spec.major_mm, spec.pitch_mm).walls()[..]) else { panic!("{spec:?}: one wall and a pilot") };
        let step = 0.5 * pilot - w.r;
        // A pilot within the 0.01 mm that a drawing rounds to IS the hole at D1.
        assert!(w.fit > 0.0 && w.fit <= WALL_FIT && (step > w.fit || step < 2.0 * LEAST_FIT), "{spec:?}: fit {} step {step}", w.fit);
    }
}
