//! The start height of an exact helix entry under the clearance plane
//! (#8896). The kernel's helix goes down in whole half turns at the typed
//! angle, so it starts up to one half turn over the height that is asked;
//! under a tight clearance plane that start stood above the plane.
//! Provenance: our own design record `docs/decisions/8896-v2-helix-clearance.md`;
//! the pitch of a helix of radius r at angle a is 2 pi r tan(a) (Machinery's
//! Handbook, helical interpolation).

use camcraft_pathkernel::Refusal;
use camcraft_pathkernel::entry::{EntryChoice, Heights, MaterialChoice, half_turns};
use std::f64::consts::PI;

/// A start this much (mm) over the clearance plane is on the plane.
const ON_PLANE: f64 = 1e-9;
/// How much the fitted half turn is raised (relative), so that the kernel,
/// which rounds the count of the half turns up, finds the same count again.
const FIT: f64 = 1e-12;

/// The angle (degrees) of the helix of radius `r` that keeps the count of
/// half turns of the typed `angle` and starts exactly at `start` over its
/// floor; none where the helix at the typed angle starts at or under
/// `clear` over the floor. The fitted helix goes down less in each half
/// turn, so it is never steeper than the typed angle.
fn fitted(angle: f64, r: f64, start: f64, clear: f64) -> Option<f64> {
    let half = PI * r * angle.to_radians().tan();
    let turns = half_turns(start, half);
    // An input that is not a number gives none here: the kernel refuses it.
    if turns * half > clear + ON_PLANE && turns.is_finite() {
        Some((start / turns * (1.0 + FIT) / (PI * r)).atan().to_degrees())
    } else {
        None
    }
}

/// `choice` for the level of `heights`, with a helix that starts at or under
/// the clearance plane. A helix that starts there already keeps the typed
/// angle, so its path does not change.
pub(in crate::machining2d) fn under_clearance(choice: &EntryChoice, heights: Heights) -> Result<EntryChoice, Refusal> {
    let m = choice.material();
    let angle = m.helix_radius().and_then(|r| fitted(m.angle(), r, heights.start(), heights.retract()));
    Ok(match angle {
        Some(a) => choice.clone().with_material(MaterialChoice::new(a, m.helix_radius())?),
        None => choice.clone(),
    })
}

/// The note of a path of `kind` with a helix that [`under_clearance`] made
/// flatter: the `typed` angle and the `flattest` one of its levels (degrees).
pub(in crate::machining2d) fn lowered(kind: &str, typed: f64, flattest: f64) -> String {
    format!("{kind}: the entry helix goes down at less than the ramp angle of {typed:.2} degrees, down to {flattest:.2} degrees: so it starts at or under the clearance plane")
}

#[cfg(test)]
#[path = "v2_helix_start_tests.rs"]
mod tests;
