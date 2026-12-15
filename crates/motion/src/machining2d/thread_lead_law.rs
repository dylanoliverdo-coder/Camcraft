//! The flank-clearance law of a thread mill's lead arcs beside a boss (#987): a tooth off its helix by an axial error stays inside the thread form only when it has backed out radially by that error over the tangent of half the form angle, or out past the boss's major circle.
//!
//! Provenance: plane geometry of the V thread form (the 60-degree ISO 68-1
//! and the 55-degree BS 84 flank angles, as [`super::thread_mill`] cites
//! them) and of the quarter lead arc [`super::thread_ride`] posts; our own
//! derivation, no CAM product consulted.
//!
//! Beside a boss the lead arc is a quarter circle of the tool's radius `r`,
//! tangent outside the centre circle of radius `rho`, and it travels
//! axially at the helix's own rate per unit of path. At the arc angle `phi`
//! the tool centre stands at `(rho + r - r cos phi, r sin phi)` from the
//! axis frame of the tangent point: it has backed out radially by
//! `b = |centre| - rho` and lags the helix axially by
//! `e = lead / 2 pi x (r phi / rho - theta)`, `theta` its angle about the
//! axis. The tooth stays inside the groove while `b >= e / tan(half the
//! form angle)`, and touches nothing once `b` reaches the pass depth (its
//! crest then stands at or outside the boss's major circle). A hole's lead
//! leaves the axis on the helix itself (`e = 0`), so the law is a boss's.

use crate::geo2d::Point2;

use super::thread_mill::ThreadForm;

/// Samples of the arc angle on one quarter lead arc.
const SAMPLES: u32 = 400;

/// The worst shortfall, mm, of the radial back-out on a quarter lead arc
/// of radius `r` tangent outside the centre circle `rho`, for a helix of
/// `lead` and a crest `depth` inside the major circle. Not above zero
/// when the tooth keeps the form of `form` along the whole arc.
fn shortfall(form: ThreadForm, lead: f64, r: f64, rho: f64, depth: f64) -> f64 {
    let k = 1.0 / form.half_angle_deg().to_radians().tan();
    let rate = lead / std::f64::consts::TAU;
    (1..=SAMPLES)
        .map(|i| {
            let phi = std::f64::consts::FRAC_PI_2 * f64::from(i) / f64::from(SAMPLES);
            let (x, y) = (rho + r - r * phi.cos(), r * phi.sin());
            let backed = x.hypot(y) - rho;
            let lag = (rate * (r * phi / rho - y.atan2(x))).abs();
            (k * lag).min(depth) - backed
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Why the lead arcs of a boss thread would leave the thread form, by
/// name, or `None` (#987). `depths` are the pass depths of the ride
/// ([`super::ThreadPasses::depths`]); the lead is `starts x pitch`. Asked
/// by the kernel's validation and by the app's create and edit door, so
/// both refuse the same thread with the same words.
#[must_use]
pub fn boss_lead_refusal(
    form: ThreadForm,
    pitch: f64,
    starts: u8,
    tool_diameter: f64,
    at: Point2,
    boss_radius: f64,
    depths: &[f64],
) -> Option<String> {
    let starts = starts.max(1);
    let (lead, r) = (f64::from(starts) * pitch, tool_diameter * 0.5);
    let mut last = f64::NAN;
    let mut worst = f64::NEG_INFINITY;
    for &d in depths {
        if d == last {
            continue; // a finishing or spring pass rides the radius before it
        }
        last = d;
        let rho = boss_radius + r - d;
        if !(rho.is_finite() && rho > 0.0 && d.is_finite()) {
            return Some("thread ride left the finite horizon".into());
        }
        worst = worst.max(shortfall(form, lead, r, rho, d));
    }
    let mm = |v: f64| (v * 1e6).round() / 1e6;
    (worst > 1e-9).then(|| {
        format!(
            "the {} mm lead ({starts} starts x {pitch} mm pitch) swings the {tool_diameter} mm mill's lead arc {} mm into the {} flank of the {} mm boss at ({}, {}) - cut fewer starts",
            mm(lead),
            mm(worst),
            form.name(),
            boss_radius * 2.0,
            at.x,
            at.y
        )
    })
}
