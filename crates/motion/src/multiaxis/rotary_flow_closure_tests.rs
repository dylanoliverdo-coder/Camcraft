//! Unit tests for `rotary_flow_closure` (moved verbatim with the code
//! from the app's `side_chains_tests.rs`, #6076 round-4 review; the
//! module's `mod tests` lives here, included by `#[path]`, as
//! `rotary_flow_pair_tests.rs` does).

use super::*;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// The app's panel naming for the tests' one side (`side_label(0)`).
fn side(i: usize) -> String {
    format!("Side {}", (b'A' + i as u8) as char)
}

#[test]
fn a_run_inside_the_step_is_left_byte_for_byte() {
    // The identity the shipped programs rest on: a chain whose
    // consecutive points already wind inside the step is untouched.
    let ax = Axis { origin: p(0.0, 0.0, 0.0), dir: p(1.0, 0.0, 0.0) };
    let mut chains = vec![vec![p(-16.0, 6.0, 0.0), p(-15.0, 5.5, 0.5), p(-14.0, 5.0, 0.9)]];
    let before = chains.clone();
    densify_sides(&mut chains, &ax, 3.0);
    assert_eq!(chains, before, "a run inside the step is untouched");
}

#[test]
fn a_run_wider_than_the_step_is_filled_on_its_edge() {
    // The straight wall's two endpoints: one move would swing a
    // whole flank of azimuth, so the run is filled at the step -
    // the inserts ride the mesh edge the pick already runs on.
    let ax = Axis { origin: p(0.0, 0.0, 0.0), dir: p(1.0, 0.0, 0.0) };
    let step = azimuth_step(3.0);
    let mut chains = vec![vec![p(-16.0, 7.5, -6.0), p(-16.0, 7.5, 3.5)]];
    densify_sides(&mut chains, &ax, 3.0);
    let out = &chains[0];
    assert!(out.len() > 2, "the wide run is filled: {out:?}");
    // Every consecutive pair winds at most the step, and each
    // insert stands on the original run (x is the mesh edge's own).
    for w in out.windows(2) {
        let d = w[1] - w[0];
        assert!(d.dot(d) > 0.0, "no zero-length repeats: {out:?}");
    }
    for q in out {
        assert!((q.x - (-16.0)).abs() < 1e-12 && (q.y - 7.5).abs() < 1e-12, "on the run: {q:?}");
    }
    // The ends are the pick's own points, first and last.
    assert_eq!(out.first(), Some(&p(-16.0, 7.5, -6.0)));
    assert_eq!(out.last(), Some(&p(-16.0, 7.5, 3.5)));
    // The fill is the step's own arithmetic: one more point than
    // the span asks for.
    let span = 3.5f64.atan2(7.5) - (-6.0f64).atan2(7.5);
    let want = (span / step).ceil() as usize + 1;
    assert_eq!(out.len(), want, "filled at the step: {out:?} vs step {step}");
}

/// The closure tolerance read RANGE-wide (the review's probe gap:
/// the shipped fixtures' partial arcs wind under half a turn, so
/// `t.round() == 0` refused them whatever the margin was). A side
/// that winds 0.7 or 1.4 turns, and one just inside or just
/// outside the margin of a whole turn, each answer through the
/// margin's own side of the law.
#[test]
fn the_closure_margin_holds_across_its_range() {
    let ax = Axis { origin: p(0.0, 0.0, 0.0), dir: p(1.0, 0.0, 0.0) };
    // A helical run about X: one turn samples 24 azimuth vertices,
    // so side_turns reads the winding exact.
    let winding = |turns: f64| -> Vec<String> {
        let n = ((turns.abs() * 24.0).ceil() as usize).max(8);
        let ch: Vec<Point3> = (0..=n)
            .map(|i| {
                let a = TAU * turns * i as f64 / n as f64;
                p(10.0 * i as f64 / n as f64, 8.0 * a.cos(), 8.0 * a.sin())
            })
            .collect();
        closure_notes(&[ch], &ax, side)
    };
    // Whole turns close, forward, backward and multi-lap.
    for t in [1.0, -1.0, 2.0, -3.0] {
        assert!(winding(t).is_empty(), "{t} turns must close without a note: {:?}", winding(t));
    }
    // Inside the margin (on either side of a whole turn) closes too.
    let inside = 1.0 - 0.6 * CLOSURE_TOL_TURNS;
    assert!(winding(inside).is_empty(), "{inside} is inside the margin");
    assert!(winding(-(1.0 + 0.4 * CLOSURE_TOL_TURNS)).is_empty());
    // Outside it refuses by name - the 0.7 and 1.4 turns the probe
    // left untested, and one hair past the margin.
    for t in [0.7, 1.4, -(1.0 + 1.4 * CLOSURE_TOL_TURNS)] {
        let notes = winding(t);
        assert_eq!(notes.len(), 1, "{t} turns must refuse: {notes:?}");
        let n = &notes[0];
        assert!(n.contains("Side A"), "the side is named: {n}");
        assert!(
            n.contains(&format!("winds {:.2} turns", t.round_to_hundredths())),
            "the stated winding is {t}'s own: {n}"
        );
        assert!(n.contains("falls back to the lap band"), "the fallback is named: {n}");
    }
    // A partial under half a turn is refused whatever a looser
    // margin could round: 0.04 turns is not a closure either.
    let tiny = winding(0.04);
    assert_eq!(tiny.len(), 1, "0.04 turns is not a whole number: {tiny:?}");
    assert!(tiny[0].contains("winds 0.04 turns"), "{:?}", tiny[0]);
}

trait RoundToHundredths {
    fn round_to_hundredths(self) -> f64;
}

impl RoundToHundredths for f64 {
    fn round_to_hundredths(self) -> f64 {
        (self * 100.0).round() / 100.0
    }
}
