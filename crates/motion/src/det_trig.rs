//! Host-independent trigonometry (#4604, #6919): sine, cosine, arc
//! sine and cosine, arc tangent and the two-argument arc tangent from
//! IEEE-754 `+`, `-`, `*`, `/`, `sqrt`, `round` and `%` alone. Each of
//! those is correctly rounded (or exact) on every host, and Rust never
//! fuses a multiply and an add on its own, so each function here gives
//! the same bits on Linux, macOS and Windows. The platform `libm` does
//! not: glibc, Apple's libm and the MSVC runtime may round one
//! result differently in the last place, and a generator that
//! searches (a scan, a secant, a bisection) can turn that one bit
//! into a different program (#6919: one `sin` result moved the
//! Rotary Guided pass family and 106 lines of the posted program).
//!
//! Accuracy, measured against glibc over 2M random points each: `sin`
//! and `cos` within 1.04 units in the last place on `|x| <= 1e3`;
//! `atan`, `atan2` and `acos` within about 5 (`acos` 5.6 next to 1).
//! That holds for arguments of moderate size, as toolpath lengths and
//! angles are: `sin_cos` stays accurate for `|x| < 2^20 pi/2` and
//! loses it beyond; near a zero of `sin` or `cos` the error is absolute
//! (about 1e-26), not relative; `atan2` squares its arguments, so it is
//! only right for `|x|, |y|` between about 1e-154 and 1e154 and gives
//! NaN for infinite ones. Never the platform's own bits.
//!
//! Provenance: argument halving and doubling, Cody-Waite reduction by
//! a split pi/2 and short Taylor series - textbook numerics. Our own
//! composition. No vendor material consulted.

use std::f64::consts::{FRAC_2_PI, FRAC_PI_2, PI};

/// The high part of pi/2: pi/2 cut to its leading 33 bits (the last
/// two of them zero, so 31 significant), so `k * PIO2_HI` is exact for
/// every whole `|k| < 2^20`.
const PIO2_HI: f64 = 1.570_796_326_734_125_6;
/// pi/2 minus [`PIO2_HI`].
const PIO2_LO: f64 = 6.077_100_506_506_192e-11;

/// `asin(x)` on `|x| <= 1` (clamped), from four argument halvings of
/// `atan` and a series (#4604).
pub(crate) fn det_asin(x: f64) -> f64 {
    let x = x.clamp(-1.0, 1.0);
    let c = (1.0 - x * x).max(0.0).sqrt();
    let mut u = x / (1.0 + c);
    for _ in 0..4 {
        u /= 1.0 + (1.0 + u * u).sqrt();
    }
    let u2 = u * u;
    let at = u
        * (1.0
            - u2 * (1.0 / 3.0
                - u2 * (1.0 / 5.0 - u2 * (1.0 / 7.0 - u2 * (1.0 / 9.0 - u2 / 11.0)))));
    32.0 * at
}

/// `(sin(theta), cos(theta))` on `|theta| <= pi/2`: the series at
/// `theta / 16`, then four angle doublings (#4604).
pub(crate) fn det_sin_cos(theta: f64) -> (f64, f64) {
    let y = theta / 16.0;
    let y2 = y * y;
    let mut s = y
        * (1.0
            - y2 * (1.0 / 6.0
                - y2 * (1.0 / 120.0
                    - y2 * (1.0 / 5040.0 - y2 * (1.0 / 362880.0 - y2 / 39916800.0)))));
    let mut c = 1.0
        - y2 * (0.5
            - y2 * (1.0 / 24.0 - y2 * (1.0 / 720.0 - y2 * (1.0 / 40320.0 - y2 / 3628800.0))));
    for _ in 0..4 {
        (s, c) = (2.0 * s * c, c * c - s * s);
    }
    (s, c)
}

/// `(sin(r), cos(r))` on `|r| <= pi/4` (a little past it is fine): the
/// Taylor series to the 17th and 18th powers in Horner's form, each
/// factor `1 - r^2 / (n (n + 1))`. The first terms dropped stand
/// below 1e-19 there.
fn sin_cos_quarter(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let (mut s, mut c) = (1.0, 1.0);
    for d in [272.0, 210.0, 156.0, 110.0, 72.0, 42.0, 20.0, 6.0] {
        s = 1.0 - r2 / d * s;
    }
    for d in [306.0, 240.0, 182.0, 132.0, 90.0, 56.0, 30.0, 12.0, 2.0] {
        c = 1.0 - r2 / d * c;
    }
    (r * s, c)
}

/// `(sin(x), cos(x))`, accurate for `|x| < 2^20 pi/2` (the module
/// header gives the bound): `x` less the nearest whole quarter turn
/// `k pi/2` (a split constant keeps that difference exact to about
/// 1e-26 per quarter turn there), the series on the rest, and the
/// quarter's swap of the two. Past that range the reduction loses
/// accuracy. `±0` gives `(±0, 1)` exactly. Not finite gives NaN.
pub(crate) fn sin_cos(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return (x, 1.0); // the signed zero, as libm keeps it
    }
    let k = (x * FRAC_2_PI).round();
    let r = (x - k * PIO2_HI) - k * PIO2_LO;
    let (s, c) = sin_cos_quarter(r);
    // `k` is whole; past 2^63 the cast saturates (no read there is
    // meaningful in any case).
    match (k as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// `atan(u)` on `|u| <= 1`: five argument halvings put the angle
/// within pi/128, where the series' first dropped term stands below
/// 1e-20 of it.
fn atan_unit(u: f64) -> f64 {
    let mut u = u;
    for _ in 0..5 {
        u /= 1.0 + (1.0 + u * u).sqrt();
    }
    let u2 = u * u;
    let at = u
        * (1.0
            - u2 * (1.0 / 3.0
                - u2 * (1.0 / 5.0 - u2 * (1.0 / 7.0 - u2 * (1.0 / 9.0 - u2 / 11.0)))));
    32.0 * at
}

/// `atan(x)`: [`atan_unit`] within the unit, `±pi/2 - atan(1 / x)`
/// beyond it. NaN stays NaN.
pub(crate) fn atan(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x.abs() <= 1.0 {
        atan_unit(x)
    } else {
        FRAC_PI_2.copysign(x) - atan_unit(1.0 / x)
    }
}

/// `atan2(y, x)` in `[-pi, pi]`, by the half-angle law
/// `tan(t / 2) = y / (r + x) = (r - x) / y` (`r` the radius), each
/// read on the side where it does not cancel. The signed zeros and
/// the axes read as `libm` reads them: `atan2(±0, +x) = ±0`,
/// `atan2(±0, -x) = ±pi`, `atan2(y, ±0) = ±pi/2` by the sign of `y`.
/// NaN in gives NaN.
pub(crate) fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if y == 0.0 {
        return if x.is_sign_negative() { PI.copysign(y) } else { y };
    }
    if x == 0.0 {
        return FRAC_PI_2.copysign(y);
    }
    let r = (x * x + y * y).sqrt();
    if x > 0.0 {
        2.0 * atan(y / (r + x))
    } else {
        2.0 * atan((r - x) / y)
    }
}

/// `acos(x)` on `|x| <= 1` (clamped), as the angle of the point
/// `(x, sqrt(1 - x^2))`: `acos(1) = 0` exactly. NaN stays NaN.
pub(crate) fn acos(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let x = x.clamp(-1.0, 1.0);
    atan2(((1.0 - x) * (1.0 + x)).sqrt(), x)
}

#[cfg(test)]
#[path = "det_trig_tests.rs"]
mod det_trig_tests;
