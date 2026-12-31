//! Rotary-axis timing for [`super::tally_with_machine`] (#9099): holds a
//! cutting move that turns a rotary axis to the machine file's stated
//! rotary rate (deg/min), matching the `G93` / `rotary_cap` rule
//! `max(xyz_len / feed, angle_deg / rotary_rate)`.
//!
//! Provenance: our own design; handbook arithmetic `time = angle / rate`,
//! using the same machine-file rate lookup (`feed`, failing that `rapid`)
//! as `camcraft_post::post::rotary_cap::ROTARY_CAP`.

use std::hash::Hasher;

use crate::cl::{Move, MoveKind, axis_to_angles, is_vertical, normalize_axis};
use crate::machine::tilt_chain::JointTrack;
use crate::machine::{AxisLimits, Machine};

/// Rotary zero-motion tolerance (deg), matching `G93Options::ang_eps_deg`.
const ANG_EPS_DEG: f64 = 1e-7;

/// The stated rate of rotary `a` in deg/min: its feed speed, failing
/// that its rapid; `None` when the machine states neither.
fn axis_rate(a: &AxisLimits) -> Option<f64> {
    a.feed
        .filter(|v| v.is_finite() && *v > 0.0)
        .or_else(|| a.rapid.filter(|v| v.is_finite() && *v > 0.0))
}

/// Unit rotation vector for a rotary axis: its stated `axis` vector, or
/// the RS-274 fallback for A/B/C when unstated.
fn rotary_unit_axis(a: &AxisLimits) -> Option<[f64; 3]> {
    if let Some(v) = a.axis {
        return normalize_axis(v);
    }
    if a.name.eq_ignore_ascii_case("A") {
        Some([1.0, 0.0, 0.0])
    } else if a.name.eq_ignore_ascii_case("B") {
        Some([0.0, 1.0, 0.0])
    } else if a.name.eq_ignore_ascii_case("C") {
        Some([0.0, 0.0, 1.0])
    } else {
        None
    }
}

/// Hash an optional bool with a 3-state tag (`None`, `false`, `true`).
fn hash_opt_bool(h: &mut impl Hasher, v: Option<bool>) {
    h.write_u8(match v {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    });
}

/// Hash an optional rotary sign convention.
fn hash_opt_sign(h: &mut impl Hasher, sc: Option<crate::machine::RotarySignConvention>) {
    match sc {
        None => h.write_u8(0),
        Some(c) => {
            h.write_u8(1);
            h.write(c.word().as_bytes());
            h.write_u8(0);
        }
    }
}

/// Digest of the rotary fields of `machine` that [`RotaryTracker`] and
/// [`JointTrack`] read, for keying [`crate::op_time_memo`].
pub(crate) fn machine_rotary_digest(machine: Option<&Machine>) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    let Some(m) = machine else {
        h.write_u8(0);
        return h.finish();
    };
    h.write_u8(1);
    hash_opt_sign(&mut h, m.sign_convention);
    for a in m.axes.iter().filter(|a| a.rotary) {
        for b in a.name.bytes() {
            h.write_u8(b.to_ascii_uppercase());
        }
        h.write_u8(0);
        h.write_u64(axis_rate(a).map_or(0, f64::to_bits));
        match a.axis {
            Some(v) => {
                h.write_u8(1);
                for c in v {
                    h.write_u64(c.to_bits());
                }
            }
            None => h.write_u8(0),
        }
        match a.travel {
            Some((lo, hi)) => {
                h.write_u8(1);
                h.write_u64(lo.to_bits());
                h.write_u64(hi.to_bits());
            }
            None => h.write_u8(0),
        }
        hash_opt_bool(&mut h, a.turns_part);
        match a.parent.as_deref() {
            Some(p) => {
                h.write_u8(1);
                for b in p.bytes() {
                    h.write_u8(b.to_ascii_uppercase());
                }
                h.write_u8(0);
            }
            None => h.write_u8(0),
        }
        hash_opt_bool(&mut h, a.rollover);
        hash_opt_sign(&mut h, a.sign_convention);
        match a.chain_order {
            Some(order) => {
                h.write_u8(1);
                h.write_u32(order);
            }
            None => h.write_u8(0),
        }
    }
    h.finish()
}

/// Tracks held rotary angles across a toolpath's moves and returns the
/// minimum cutting time (seconds) required by the machine's rotary rates.
pub(crate) struct RotaryTracker {
    /// Stated `[A, B, C]` rotary rates in deg/min.
    abc_rates: [Option<f64>; 3],
    /// Stated `[A, B, C]` rotary travel limits in deg, if any.
    abc_travel: [Option<(f64, f64)>; 3],
    /// When the machine has exactly one rotary axis, its unit axis vector
    /// and stated rate (deg/min).
    single_rotary: Option<([f64; 3], Option<f64>)>,
    /// True when the machine has two or more rotary axes.
    multi_rotary: bool,
    /// Two-rotary tilt chain solver, when the machine has an A/B pair.
    joint_track: Option<JointTrack>,
    /// True when the machine has a tilt+C pair (A+C or B+C, without the other tilt).
    has_ac_pair: bool,
    has_bc_pair: bool,
    /// Previous unwrapped C angle (deg) from `Move::rotary`.
    prev_c: Option<f64>,
    /// Previous normalized tool axis from `Move::axis`.
    prev_axis: Option<[f64; 3]>,
    /// Previous `[A, B, C]` joint angles (deg) for multi-rotary machines.
    prev_joints: Option<[f64; 3]>,
    /// Set when any cutting move turns a rotary axis with no stated rate.
    unrated: bool,
}

impl RotaryTracker {
    pub(crate) fn new(machine: Option<&Machine>) -> Self {
        let mut abc_rates = [None; 3];
        let mut abc_travel = [None; 3];
        let mut single_rotary = None;
        let mut multi_rotary = false;
        let mut joint_track = None;
        let mut has_ac_pair = false;
        let mut has_bc_pair = false;

        if let Some(m) = machine {
            let rotaries: Vec<&AxisLimits> = m.axes.iter().filter(|a| a.rotary).collect();
            let mut has_abc = [false; 3];
            for a in &rotaries {
                let rate = axis_rate(a);
                if a.name.eq_ignore_ascii_case("A") {
                    has_abc[0] = true;
                    abc_rates[0] = rate;
                    abc_travel[0] = a.travel;
                } else if a.name.eq_ignore_ascii_case("B") {
                    has_abc[1] = true;
                    abc_rates[1] = rate;
                    abc_travel[1] = a.travel;
                } else if a.name.eq_ignore_ascii_case("C") {
                    has_abc[2] = true;
                    abc_rates[2] = rate;
                    abc_travel[2] = a.travel;
                }
            }
            if rotaries.len() == 1 {
                let ax = rotaries[0];
                if let Some(w) = rotary_unit_axis(ax) {
                    single_rotary = Some((w, axis_rate(ax)));
                }
            } else if rotaries.len() >= 2 {
                multi_rotary = true;
                let track = JointTrack::new(m);
                if track.has_pair() {
                    joint_track = Some(track);
                } else if has_abc[0] && has_abc[2] && !has_abc[1] {
                    has_ac_pair = true;
                } else if has_abc[1] && has_abc[2] && !has_abc[0] {
                    has_bc_pair = true;
                }
            }
        }

        Self {
            abc_rates,
            abc_travel,
            single_rotary,
            multi_rotary,
            joint_track,
            has_ac_pair,
            has_bc_pair,
            prev_c: None,
            prev_axis: None,
            prev_joints: None,
            unrated: false,
        }
    }

    /// True if at least one cutting move turned a rotary axis whose rate
    /// is not stated in the machine file.
    pub(crate) fn rotary_rate_missing(&self) -> bool {
        self.unrated
    }

    /// Advance the held rotary pose through `m` and return the rotary-limited
    /// duration (seconds) for cutting moves (`Feed | Plunge`), or `0.0` for
    /// rapids and non-turning moves.
    pub(crate) fn step(&mut self, m: &Move) -> f64 {
        let is_cut = m.kind != MoveKind::Rapid;

        // 1. Explicit unwrapped C angle (live-tool / stamped C).
        if let Some(c) = m.rotary {
            if !c.is_finite() {
                return 0.0;
            }
            let d = self.prev_c.map_or(0.0, |p| (c - p).abs());
            self.prev_c = Some(c);
            self.prev_axis = None;
            self.prev_joints = None;
            if is_cut && d > ANG_EPS_DEG {
                return match self.abc_rates[2] {
                    Some(rate) => 60.0 * d / rate,
                    None => {
                        self.unrated = true;
                        0.0
                    }
                };
            }
            return 0.0;
        }

        // 2. Tool axis vector.
        let Some(raw_u) = m.axis else {
            // Modal pose: no turn on this move.
            return 0.0;
        };
        let Some(u) = normalize_axis(raw_u) else {
            return 0.0;
        };
        self.prev_c = None;

        if let Some((w, rate)) = self.single_rotary {
            let mut rot_s = 0.0;
            if let Some(u0) = self.prev_axis {
                let d = angle_about_axis(u0, u, w);
                if is_cut && d > ANG_EPS_DEG {
                    match rate {
                        Some(r) => rot_s = 60.0 * d / r,
                        None => self.unrated = true,
                    }
                }
            }
            self.prev_axis = Some(u);
            return rot_s;
        }

        if self.multi_rotary {
            let mut solved_bounded = false;
            let curr = if let Some(track) = self.joint_track.as_mut() {
                match track.step(m) {
                    Some(Ok(step)) => {
                        solved_bounded = true;
                        step.joints
                    }
                    _ if is_vertical(&u) => [0.0, 0.0, 0.0],
                    _ => axis_to_angles(u),
                }
            } else if self.has_ac_pair {
                let prev = self.prev_joints.unwrap_or([0.0; 3]);
                let (a, c) = pick_tilt_c(u, prev[0], prev[2], true, self.abc_travel[0]);
                [a, 0.0, c]
            } else if self.has_bc_pair {
                let prev = self.prev_joints.unwrap_or([0.0; 3]);
                let (b, c) = pick_tilt_c(u, prev[1], prev[2], false, self.abc_travel[1]);
                [0.0, b, c]
            } else {
                axis_to_angles(u)
            };
            let mut rot_s = 0.0_f64;
            if let Some(prev) = self.prev_joints {
                for i in 0..3 {
                    let d = if solved_bounded {
                        (curr[i] - prev[i]).abs()
                    } else {
                        short_delta_deg(curr[i], prev[i])
                    };
                    if is_cut && d > ANG_EPS_DEG {
                        match self.abc_rates[i] {
                            Some(r) => rot_s = rot_s.max(60.0 * d / r),
                            None => self.unrated = true,
                        }
                    }
                }
            }
            self.prev_joints = Some(curr);
            self.prev_axis = Some(u);
            return rot_s;
        }

        // No machine or no rotary axes configured: still flag unrated turns.
        if let Some(u0) = self.prev_axis {
            let d = dot(u0, u).clamp(-1.0, 1.0).acos().to_degrees();
            if is_cut && d > ANG_EPS_DEG {
                self.unrated = true;
            }
        }
        self.prev_axis = Some(u);
        0.0
    }
}

/// Pick the nearer valid `(tilt, c)` branch for an A+C (`is_ac = true`) or
/// B+C (`is_ac = false`) trunnion, respecting `tilt_travel` when stated.
fn pick_tilt_c(
    u: [f64; 3],
    prev_tilt: f64,
    prev_c: f64,
    is_ac: bool,
    tilt_travel: Option<(f64, f64)>,
) -> (f64, f64) {
    let theta = u[2].clamp(-1.0, 1.0).acos().to_degrees();
    if u[0] * u[0] + u[1] * u[1] <= 1e-18 {
        return (theta, prev_c);
    }
    let phi = if is_ac {
        u[0].atan2(-u[1]).to_degrees()
    } else {
        u[1].atan2(u[0]).to_degrees()
    };
    let alt_phi = (phi + 180.0 + 180.0).rem_euclid(360.0) - 180.0;
    let in_travel = |t: f64| tilt_travel.is_none_or(|(lo, hi)| t >= lo - 1e-6 && t <= hi + 1e-6);
    let pos_ok = in_travel(theta);
    let neg_ok = in_travel(-theta);
    let cost = |t: f64, c: f64| (t - prev_tilt).abs() + short_delta_deg(c, prev_c);
    if neg_ok && (!pos_ok || cost(-theta, alt_phi) < cost(theta, phi)) {
        (-theta, alt_phi)
    } else {
        (theta, phi)
    }
}

/// Shortest angular turn (degrees, in `0..=180`) between two angles.
fn short_delta_deg(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// Unsigned turn angle (degrees, in `0..=180`) from `u0` to `u1` about unit axis `w`.
fn angle_about_axis(u0: [f64; 3], u1: [f64; 3], w: [f64; 3]) -> f64 {
    let p0 = sub(u0, scale(w, dot(u0, w)));
    let p1 = sub(u1, scale(w, dot(u1, w)));
    let l0 = dot(p0, p0);
    let l1 = dot(p1, p1);
    if l0 <= 1e-24 || l1 <= 1e-24 {
        return 0.0;
    }
    let sin_t = dot(w, cross(p0, p1));
    let cos_t = dot(p0, p1);
    sin_t.atan2(cos_t).abs().to_degrees()
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
