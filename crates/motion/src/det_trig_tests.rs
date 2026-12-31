//! Pins of the host-independent trigonometry (#4604, #6919): the
//! exact reads at zero and on the axes, the accuracy against the
//! platform's own functions (a tolerance, so it holds on every host),
//! and the bits of the turn that moved the guided catalog case.
//!
//! Provenance: our own checks.

use super::{acos, atan, atan2, det_asin, sin_cos};
use std::f64::consts::{FRAC_PI_2, PI};

/// `|got - want|` in units of `want`'s own last place (at least the
/// spacing at 1e-3, so a result near zero is read absolutely).
fn ulps(got: f64, want: f64) -> f64 {
    (got - want).abs() / (f64::EPSILON * want.abs().max(1e-3))
}

#[test]
fn zero_and_the_axes_read_exactly() {
    let b = |(s, c): (f64, f64)| (s.to_bits(), c.to_bits());
    assert_eq!(b(sin_cos(0.0)), b((0.0, 1.0)));
    assert_eq!(b(sin_cos(-0.0)), b((-0.0, 1.0)), "the signed zero stays");
    assert!(sin_cos(f64::NAN).0.is_nan() && sin_cos(f64::INFINITY).1.is_nan());
    for (y, x, want) in [
        (0.0, 1.0, 0.0),
        (-0.0, 1.0, -0.0),
        (0.0, -1.0, PI),
        (-0.0, -1.0, -PI),
        (2.0, 0.0, FRAC_PI_2),
        (-2.0, -0.0, -FRAC_PI_2),
    ] {
        assert_eq!(atan2(y, x).to_bits(), want.to_bits(), "atan2({y}, {x})");
    }
    assert!(atan2(f64::NAN, 1.0).is_nan() && atan(f64::NAN).is_nan() && acos(f64::NAN).is_nan());
    assert_eq!((acos(1.0), acos(-1.0)), (0.0, PI));
}

#[test]
fn every_read_stands_within_a_few_units_in_the_last_place() {
    let mut worst = [0.0f64; 6];
    for i in 0..20_000 {
        let x = -60.0 + 120.0 * i as f64 / 20_000.0 + 1e-7;
        let (s, c) = sin_cos(x);
        worst[0] = worst[0].max(ulps(s, x.sin()));
        worst[1] = worst[1].max(ulps(c, x.cos()));
        let t = (0.37 * x).sinh();
        worst[2] = worst[2].max(ulps(atan(t), t.atan()));
        let (y, z) = (x.sin() * (1.0 + 1e-4 * i as f64), x.cos());
        worst[3] = worst[3].max(ulps(atan2(y, z), y.atan2(z)));
        let u = x / 60.0;
        worst[4] = worst[4].max(ulps(acos(u), u.acos()));
        // #4604's asin reads `1 - u^2`: kept as it was, read where that
        // does not cancel.
        if u.abs() <= 0.9 {
            worst[5] = worst[5].max(ulps(det_asin(u), u.asin()));
        }
    }
    // Measured here: sin and cos 1.04, atan 3.4, atan2 3.8, acos 4.6,
    // asin 4.0. The platform's own reads differ from host to host by a
    // unit at most, so these bounds hold on every host.
    let caps = [("sin", 3.0), ("cos", 3.0), ("atan", 8.0), ("atan2", 8.0), ("acos", 8.0), ("asin", 8.0)];
    for ((name, cap), w) in caps.into_iter().zip(worst) {
        assert!(w <= cap, "{name} stands {w} units off");
    }
}

/// The turn of #6919: through the platform `libm`, the radial at this
/// angle put the guided catalog case on glibc's program, and that one
/// `sin` result one unit in the last place higher put it on the
/// program the macOS and Windows hosts posted, 106 lines apart. The
/// deterministic read is these bits on every host.
#[test]
fn the_turn_of_6919_reads_the_same_bits_on_every_host() {
    let a = f64::from_bits(0xc000_d41c_f646_ece5); // -2.1035708656687455
    let (s, c) = sin_cos(a);
    assert_eq!((s.to_bits(), c.to_bits()), (0xbfeb_9099_19f5_566c, 0xbfe0_40ec_867d_a549), "({s:e}, {c:e})");
    let back = atan2(s, c);
    assert!((back - a).abs() <= 4.0 * f64::EPSILON * a.abs(), "the azimuth reads back: {back:e}");
}
