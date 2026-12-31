//! The least depth of a milled thread (#9122): the ride's lead-in arc climbs before the helix starts, so a thread not deeper than that climb has its whole helix above the top of its hole or boss, and cuts no turn. A thread that keeps less than one whole turn below its top is cut, and a note says how much.
//!
//! Provenance: plane geometry of the arcs [`super::thread_ride`] posts, at
//! the helix's own axial rate per unit of path (public handbook thread
//! milling, as [`super::thread_mill`] cites it); our own derivation.

use crate::geometry::Point3;

use super::face::GenError;
use super::thread_mill::{ThreadHole, ThreadParams};

/// How far below the feature's top the helix must start, mm: the last
/// digit of a posted millimetre coordinate. An inch program rounds more
/// coarsely, so there such a helix can post on the top; the note of
/// [`short_note`] names that thread on each control.
const LEAST_START: f64 = 0.001;

/// The axial travel of the lead arc in a hole: the semicircle from the
/// axis, a quarter of the `lead`.
pub(super) fn hole_climb(lead: f64) -> f64 {
    lead * 0.25
}

/// What the stated depths are measured to. The ride is planned at the tip,
/// and no tool record states how far over it the lowest tooth stands, so
/// the thread on the wall is shorter by that height.
pub(super) const AT_TIP: &str = "read at the tool tip; the lowest tooth stands higher, so add its height over the tip";

/// The axial travel of the lead arc of a pass on the centre circle `rho`:
/// [`hole_climb`] in a hole; beside a boss a quarter arc of the tool's own
/// radius, at the helix's rate per unit of path.
pub(super) fn lead_z(p: &ThreadParams, rho: f64) -> f64 {
    if p.external { p.lead() * p.tool_diameter * 0.5 / (4.0 * rho) } else { hole_climb(p.lead()) }
}

/// The lowest height the tool tip reaches in `x`: its floor, or past it by
/// the break-through on a through hole (#9142: `ThreadParams::run_past`).
pub(super) fn tip_floor(p: &ThreadParams, x: &ThreadHole) -> f64 {
    if x.through { x.floor_z - p.run_past() } else { x.floor_z }
}

/// How far above the tip's lowest height the helix of `x` starts: the
/// largest climb of a lead-in arc over the passes.
fn rise(p: &ThreadParams, x: &ThreadHole) -> f64 {
    let r = p.tool_diameter * 0.5;
    p.passes
        .depths(p.depth(), p.infeed)
        .into_iter()
        .map(|d| lead_z(p, if p.external { x.radius + r - d } else { x.radius - r + d }))
        .fold(0.0, f64::max)
}

/// `z` rounded up to the thousandth, so that a stated depth is one that
/// reaches it.
fn up(z: f64) -> f64 {
    (z * 1000.0 - 1e-6).ceil() / 1000.0
}

/// The depth that holds one whole turn, as the tail of a message. Empty on
/// a through hole thinner than the lead: no depth gives it a whole turn.
fn whole_turn(p: &ThreadParams, x: &ThreadHole, rise: f64) -> String {
    if x.through && x.top_z - x.floor_z < p.lead() - 1e-9 {
        return String::new();
    }
    format!("one whole turn needs {:.3} mm", up(rise + p.lead()))
}

/// Refuses, by name, a thread whose helix does not start below the top of
/// its feature. Each pass, start and hand rides between the same heights,
/// and the lowest row of a multi-form mill is at the tip, so this one
/// height decides for the whole feature. Asked by the validation, before a
/// path is made.
pub(super) fn deep_enough(p: &ThreadParams, x: &ThreadHole) -> Result<(), GenError> {
    let rise = rise(p, x);
    let depth = x.top_z - tip_floor(p, x);
    if depth - rise >= LEAST_START - 1e-9 {
        return Ok(());
    }
    let least = up(rise + LEAST_START);
    let what = if p.external { "boss" } else { "hole" };
    let with_run = if x.through { " with its break-through" } else { "" };
    let whole = whole_turn(p, x, rise);
    let whole = if whole.is_empty() { whole } else { format!("; {whole}") };
    Err(GenError::invalid_at(
        format!(
            "the thread at ({}, {}) is {depth:.3} mm deep{with_run}, and the lead-in arc of a thread with a {:.3} mm lead climbs {rise:.3} mm - \
             no turn of it would be below the top of the {what}; a part of a turn needs at least {least:.3} mm{whole} ({AT_TIP})",
            x.xy.x,
            x.xy.y,
            p.lead()
        ),
        Point3::new(x.xy.x, x.xy.y, x.top_z),
    ))
}

/// The part of one turn of the helix that `x` holds: from the helix's start
/// (or the exit of a through hole, where that is higher) to the top.
fn turns(p: &ThreadParams, x: &ThreadHole) -> f64 {
    let start = tip_floor(p, x) + rise(p, x);
    (x.top_z - if x.through { start.max(x.floor_z) } else { start }) / p.lead()
}

/// The note on threads that pass [`deep_enough`] with less than one whole
/// turn in their hole or on their boss. It names the shortest one, the part
/// of a turn it has and the depth of a whole one. `None` when each feature
/// has a whole turn.
pub(super) fn short_note(p: &ThreadParams) -> Option<String> {
    let short: Vec<(&ThreadHole, f64)> = p.holes.iter().map(|x| (x, turns(p, x))).filter(|(_, t)| *t < 1.0 - 1e-6).collect();
    let (x, t) = short.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1))?;
    // Rounded down: a part of a turn never reads as a whole one.
    let part = if t < 0.01 { "less than 0.01".to_owned() } else { format!("{:.2}", (t * 100.0).floor() / 100.0) };
    let what = if p.external { "boss" } else { "hole" };
    let whole = whole_turn(p, x, rise(p, x));
    let tail = match (whole.is_empty(), x.through) {
        (true, _) => format!("the hole is thinner than the {:.3} mm lead", p.lead()),
        (false, true) => format!("{whole} of depth with its break-through"),
        (false, false) => format!("{whole} of depth"),
    };
    let others = if short.len() > 1 { format!(" ({} threads here have less than one turn; this one has the least)", short.len()) } else { String::new() };
    Some(format!("the thread at ({}, {}) has {part} of one turn in its {what}: {tail} ({AT_TIP}){others}", x.xy.x, x.xy.y))
}
