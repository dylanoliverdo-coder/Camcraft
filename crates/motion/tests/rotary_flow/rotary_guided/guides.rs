//! The guide and twist laws of Rotary Guided (#6461): one guide is
//! copied around the turn; a guide that changes hand carries every
//! pass end to end through the 0-degree station at one cut sense; two
//! guides with a gap blend the twist rate continuously and hold it
//! past their ends.
//!
//! Provenance: our own fixtures (a cylinder and helix and quadratic
//! twist guides); nothing of vendor binaries.

use super::parts::*;

/// The changing-hand guide's twist: left hand below station 20, right
/// hand above, the helix angle passing through 0 at station 20.
fn hand_change(v: f64) -> f64 {
    0.004 * (v - 20.0) * (v - 20.0)
}

#[test]
fn a_constant_lead_guide_is_copied_around_the_turn_over_the_whole_part() {
    let facets = cylinder();
    let tool = ball(4.0);
    // The guide stands off the model (radius 12) and covers only the
    // middle of the part: its azimuth steers, its ends do not bound.
    let guide = helix(12.0, 60.0, 5.0, 35.0);
    let path = plan(&[guide], &facets, &params(&tool, Some(1.5))).expect("one guide plans");
    no_gouge(&path, &facets, 2.0);
    no_swept_gouge(&path, &facets, 2.0);
    let rs = runs(&path, 2.0);
    let n = rs.len();
    assert!(n > 10, "{n} passes");
    assert!(says(&path, "evenly"), "{:?}", path.notes);
    // Every pass is the guide turned by k * TAU / n: its azimuth less
    // the guide's own twist is one constant per pass, k / n of a turn.
    let twist = |v: f64| TAU * (v - 5.0) / 60.0;
    let base = theta_at(&rs[0], 20.0).expect("pass 1 reads station 20") - twist(20.0);
    for (k, run) in rs.iter().enumerate() {
        let (lo, hi) = run.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.z), b.max(q.z)));
        assert!(lo.abs() < 1e-6 && (hi - 40.0).abs() < 1e-6, "pass {} spans {lo}..{hi}", k + 1);
        for v in [0.5, 10.0, 20.0, 30.0, 39.5] {
            let th = theta_at(run, v).expect("the pass reads every station") - twist(v);
            let want = base + TAU * k as f64 / n as f64;
            let off = (th - want + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
            // Within the chord tolerance at the ball-centre radius.
            assert!(off.abs() * 12.0 < 0.02, "pass {} at station {v} is {off} rad off its copy", k + 1);
        }
    }
}

#[test]
fn a_guide_that_changes_hand_runs_every_pass_end_to_end_through_the_reversal() {
    let facets = cylinder();
    let tool = ball(4.0);
    let guide = curve(12.0, hand_change, 0.0, 40.0, 400);
    let step = 1.5;
    let path = plan(&[guide], &facets, &params(&tool, Some(step))).expect("the hand change plans");
    no_swept_gouge(&path, &facets, 2.0);
    let rs = runs(&path, 2.0);
    let n = rs.len();
    // One run per pass: no pass added or dropped through the reversal,
    // each from one end of the part to the other.
    for run in &rs {
        let (lo, hi) = run.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), q| (a.min(q.z), b.max(q.z)));
        assert!(lo.abs() < 1e-6 && (hi - 40.0).abs() < 1e-6, "a pass spans {lo}..{hi}");
    }
    assert!(says(&path, &format!("steer {n} passes")), "{:?}", path.notes);
    assert!(says(&path, "changes hand at axial station 20.0"), "{:?}", path.notes);
    // The spacing holds everywhere. At the 0-degree station the passes
    // run along the axis, so the spacing there is the whole chord of
    // the uniform division at the ball-centre radius 12: 2 R sin(pi /
    // n), the stepover rounded down to a whole count of passes (n - 1
    // passes would stand wider than the stepover). Within the chord
    // tolerance (0.01).
    let widest_all = widest(&rs, 1.5, 38.5);
    assert!(widest_all <= step + 0.01, "the passes stand {widest_all} apart");
    let chord = |k: usize| 2.0 * 12.0 * (std::f64::consts::PI / k as f64).sin();
    assert!(chord(n) <= step && chord(n - 1) > step, "{n} passes is not the least count for {step}");
    let at_zero = widest(&rs, 19.0, 21.0);
    assert!((at_zero - chord(n)).abs() <= 0.01, "{at_zero} at the 0-degree station, not {}", chord(n));
}

#[test]
fn the_cut_sense_holds_on_both_sides_of_the_reversal() {
    let facets = cylinder();
    let tool = ball(4.0);
    let guide = curve(12.0, hand_change, 0.0, 40.0, 400);
    for climb in [true, false] {
        let mut p = params(&tool, Some(2.0));
        p.climb = climb;
        let path = plan(std::slice::from_ref(&guide), &facets, &p).expect("the hand change plans");
        let (mut below, mut above) = (0usize, 0usize);
        for run in runs(&path, 2.0) {
            for w in run.windows(2) {
                // The #6288 reading: a = the tool axis (the radial out),
                // c = the uncut side (+theta, the passes' advance),
                // t = the centre's travel; climb is det[a, c, t] > 0.
                let (th, _) = cyl(w[0]);
                let a = p3(th.cos(), th.sin(), 0.0);
                let c = p3(-th.sin(), th.cos(), 0.0);
                let t = w[1] - w[0];
                let det = a.dot(c.cross(t));
                assert!(det.abs() > 1e-9 && (det > 0.0) == climb, "climb {climb}: det {det} at {:?}", w[0]);
                if w[0].z < 19.0 {
                    below += 1;
                } else if w[0].z > 21.0 {
                    above += 1;
                }
            }
        }
        assert!(below > 0 && above > 0, "cuts on both sides: {below} below, {above} above");
    }
}

#[test]
fn two_guides_with_a_gap_blend_the_rate_and_hold_it_past_their_ends() {
    let facets = body(|_, _| 10.0, 0.0, 60.0, 15, 64);
    let tool = ball(4.0);
    let (ka, kb) = (TAU / 40.0, -TAU / 60.0);
    let a = helix(12.0, 40.0, 10.0, 20.0);
    let b = helix(12.0, -60.0, 36.0, 46.0);
    let path = plan(&[a, b], &facets, &params(&tool, Some(2.0))).expect("two guides plan");
    no_swept_gouge(&path, &facets, 2.0);
    let rs = runs(&path, 2.0);
    let run = &rs[0];
    let rate = |v: f64| {
        let (t0, t1) = (theta_at(run, v - 0.5).expect("in"), theta_at(run, v + 0.5).expect("in"));
        t1 - t0
    };
    // Past the ends: the end rates, unchanged.
    for v in [1.0, 5.0, 9.0] {
        assert!((rate(v) - ka).abs() < 0.02 * ka.abs(), "station {v}: {} vs {ka}", rate(v));
    }
    for v in [47.0, 52.0, 59.0] {
        assert!((rate(v) - kb).abs() < 0.02 * kb.abs(), "station {v}: {} vs {kb}", rate(v));
    }
    // Across the gap the rate blends linearly, with no jump anywhere.
    let mid = rate(28.0);
    assert!((mid - 0.5 * (ka + kb)).abs() < 0.03 * ka.abs(), "mid-gap rate {mid}");
    let jump = (ka - kb).abs() * 0.25 / 16.0;
    let mut v = 1.0;
    while v < 58.5 {
        let d = (rate(v + 0.25) - rate(v)).abs();
        assert!(d <= jump + 0.01 * ka.abs(), "the rate jumps {d} at station {v}");
        v += 0.25;
    }
}
