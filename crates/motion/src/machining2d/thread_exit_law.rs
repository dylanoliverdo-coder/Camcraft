//! How far a milled thread runs past the exit of a through hole (#9142): far enough that the helix starts at the exit or under it, for each start count, and a note where a stated break-through is shorter than that.
//!
//! Provenance: lead = number of starts x pitch (Machinery's Handbook,
//! "Screw thread systems") and the climb of the lead-in arc
//! ([`super::thread_depth_law`]); our own derivation.

use crate::units::{self, Unit};

use super::thread_depth_law::{hole_climb, AT_TIP};
use super::thread_mill::ThreadParams;

/// A missing length that rounds to nothing in a posted millimetre
/// coordinate is not said.
const LEAST_SAID: f64 = 0.0005;

/// The run past a through hole's exit where the operation states none, mm:
/// one pitch, or the climb of the lead-in arc where that is more (from 5
/// starts on), so that the helix never starts above the exit.
#[must_use]
pub fn thread_exit_run(pitch: f64, starts: u8) -> f64 {
    pitch.max(hole_climb(f64::from(starts.max(1)) * pitch))
}

impl ThreadParams {
    /// How far past a through hole's floor the tip runs, mm: the stated
    /// break-through, else [`thread_exit_run`].
    #[must_use]
    pub fn run_past(&self) -> f64 {
        self.through_run.unwrap_or_else(|| thread_exit_run(self.pitch, self.passes.starts))
    }
}

/// The note of a thread whose helix starts above the exit of its through
/// holes: how much of each hole has no thread, and the break-through that
/// cuts it. `None` where the thread reaches the exit, and where nothing
/// runs through.
#[must_use]
pub fn thread_exit_note(p: &ThreadParams, unit: Unit) -> Option<String> {
    if p.external || !p.holes.iter().any(|x| x.through) {
        return None;
    }
    let climb = hole_climb(p.lead());
    let bare = climb - p.run_past();
    if bare <= LEAST_SAID + 1e-9 {
        return None;
    }
    let len = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
    Some(format!(
        "the last {} of each through hole has no thread: the lead-in arc of a {} lead climbs {} before the thread starts, and the \
         Break-through is {}. Set the Break-through to at least {} to thread the holes to their exit ({AT_TIP})",
        len(bare),
        len(p.lead()),
        len(climb),
        len(p.run_past()),
        len(climb),
    ))
}

/// The note of a thread with a stated Bottom whose helix starts above the
/// exit of a through hole (#9206): how much of the hole has no thread, and
/// the Bottom height that threads it to the exit. `None` for a boss, for
/// blind holes (empty `exits`), or when `bottom` is low enough to reach
/// every through exit.
#[must_use]
pub fn thread_bottom_exit_note(
    p: &ThreadParams,
    exits: impl IntoIterator<Item = f64>,
    bottom: f64,
    unit: Unit,
) -> Option<String> {
    if p.external || !bottom.is_finite() {
        return None;
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for z in exits.into_iter().filter(|z| z.is_finite()) {
        lo = lo.min(z);
        hi = hi.max(z);
    }
    if !lo.is_finite() {
        return None;
    }
    let climb = hole_climb(p.lead());
    let bare = (bottom + climb) - lo;
    if bare <= LEAST_SAID + 1e-9 {
        return None;
    }
    let needed = lo - climb;
    let len = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
    let scope = if hi - lo > 1e-9 {
        format!("up to the last {} of a through hole", len(bare))
    } else {
        format!("the last {} of each through hole", len(bare))
    };
    let clear = if p.run_past() < climb - LEAST_SAID - 1e-9 {
        format!("clear Bottom and set Break-through to at least {}", len(climb))
    } else {
        "clear Bottom".to_owned()
    };
    Some(format!(
        "{scope} has no thread: the lead-in arc of a {} lead climbs {} before the thread starts, and the stated Bottom stops at \
         Z{}. Lower the Bottom to Z{} or below (at least {} past the exit) or {clear} to thread the holes to their exit ({AT_TIP})",
        len(p.lead()),
        len(climb),
        units::len(bottom, unit, 3),
        units::len(needed, unit, 3),
        len(climb),
    ))
}
