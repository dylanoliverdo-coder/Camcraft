//! The angle of a helix in material for the V2 Circular (#4888) and the V2 Bore
//! (#4889): what the page shows, the rule of the tool, the limit that its maker
//! states, the upper limit of both, and the clearance plane.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; the
//! angle of a helical interpolation as in public machining handbooks.

use camcraft_pathkernel::entry::half_turns;

use super::{CircularParams, HELIX_AIR, Way, refuse};
use crate::approach::Approach;
use crate::entry::Entry3D;
use crate::links::{DEFAULT_RAMP_ANGLE, Links};
use crate::machining2d::MAX_HELIX_ANGLE_DEG;
use crate::machining2d::face::GenError;

/// The angle (degrees) of the entry helix of Bore for a tool that cuts at its centre. The old planner goes down at 17.7
/// degrees. A tool that does not cut at its centre, and the page of Circular, keep [`DEFAULT_RAMP_ANGLE`].
const CENTRE_CUTTING: f64 = 10.0;

/// The links as the page shows them for `entry`: a number that was typed for another entry stays stored when its row is
/// hidden, and it neither drives a path nor refuses one. The row Max ramp angle belongs to a Ramp transition and to the
/// Keep down link: neither is planned here. The Auto link is one of the 2D Contour.
pub(super) fn shown(links: &Links, entry: Entry3D) -> Links {
    let (mut l, d) = (*links, Approach::DEFAULT);
    let a = &mut l.approach;
    if entry != Entry3D::Ramp {
        (a.ramp_angle, a.ramp_max_len, a.ramp_to_depth) = (d.ramp_angle, d.ramp_max_len, d.ramp_to_depth);
    }
    if entry != Entry3D::Helix {
        (a.helix_min_radius, a.helix_pitch, a.helix_angle, a.helix_cw) = (d.helix_min_radius, d.helix_pitch, d.helix_angle, d.helix_cw);
    }
    if entry != Entry3D::Arc {
        (a.arc_radius, a.arc_sweep) = (d.arc_radius, d.arc_sweep);
    }
    if l.transition != Some(Entry3D::Helix) {
        l.helix_pitch = 0.0;
    }
    l.ramp_angle = DEFAULT_RAMP_ANGLE;
    l
}

/// The angle that the user gave for the entry helix: 0 in Helix angle is Auto.
fn typed(links: &Links) -> Option<f64> {
    Some(links.approach.helix_angle).filter(|deg| *deg != 0.0)
}

/// The steepest helix that a tool may take, and true when its maker states it.
pub(super) fn steepest(max_ramp: Option<f64>) -> (f64, bool) {
    match max_ramp {
        Some(m) if !m.is_nan() && m < MAX_HELIX_ANGLE_DEG => (m.max(0.0), true),
        _ => (MAX_HELIX_ANGLE_DEG, false),
    }
}

/// A typed angle over the limit of both strategies, refused by name.
pub(super) fn supported(links: &Links) -> Result<(), GenError> {
    match typed(links) {
        Some(deg) if !(deg > 0.0 && deg <= MAX_HELIX_ANGLE_DEG + 1e-9) => {
            Err(refuse(&format!("cannot enter by a helix of {deg:.1} degrees: set Helix angle over 0 and up to {MAX_HELIX_ANGLE_DEG:.0} degrees")))
        }
        _ => Ok(()),
    }
}

/// The angle of the entry helix and the reason for it. A typed one is taken as it is, or refused; the one of the rule
/// goes down to the limit of the tool.
pub(super) fn entry(p: &CircularParams, way: Way, max_ramp: Option<f64>) -> Result<(f64, &'static str), GenError> {
    let (most, stated) = steepest(max_ramp);
    if most <= 0.0 {
        return Err(refuse("cannot enter by a helix: the maker of this tool allows no ramp. Use Plunge, or another tool"));
    }
    match typed(&shown(&p.links, p.entry)) {
        Some(deg) if deg > most + 1e-9 => Err(refuse(&format!("cannot enter by a helix of {deg:.1} degrees: the maker of this tool allows {most:.1}. Set Helix angle to that or less"))),
        Some(deg) => Ok((deg, "as typed in Helix angle")),
        None => {
            let (rule, why) = match way {
                Way::Helix(_) if p.links.approach.center_cutting => (CENTRE_CUTTING, "the rule for a tool that cuts at its centre"),
                Way::Helix(_) => (DEFAULT_RAMP_ANGLE, "the rule for a tool that does not cut at its centre"),
                _ => (DEFAULT_RAMP_ANGLE, "the default"),
            };
            Ok(if stated && most < rule { (most, "the limit that the maker of the tool states") } else { (rule, why) })
        }
    }
}

/// `deg`, or a little flatter where the helix of a level would start over the clearance plane: whole half turns end on the
/// floor, so it starts up to half a pitch higher than [`HELIX_AIR`] over the material. `levels` holds the floor of each
/// level and the height that it must start over.
pub(super) fn under_clearance(deg: f64, radius: f64, levels: impl Iterator<Item = (f64, f64)> + Clone, clearance: f64) -> f64 {
    let mut deg = deg;
    let round = std::f64::consts::PI * radius;
    for _ in 0..64 {
        let half = round * deg.to_radians().tan();
        let over = levels.clone().find_map(|(z, top)| {
            let least = (top + HELIX_AIR).min(clearance);
            let n = half_turns(least - z, half);
            (z + n * half > clearance + 1e-7).then_some((least - z) / n)
        });
        // A hair steeper than the exact height, so that the count of the half turns stays: far under the tolerance of the plane at each depth.
        let Some(exact) = over else { return deg };
        deg = (exact * (1.0 + 1e-12) / round).atan().to_degrees();
    }
    deg
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hair over the exact angle stays far under the tolerance of the clearance plane (1e-6), also for a level over 1000 mm.
    #[test]
    fn a_deep_helix_starts_at_the_clearance_plane() {
        for depth in [5.1, 150.0, 1500.0, 9000.0] {
            for deg in [3.0, 10.224_817, 15.0] {
                let got = under_clearance(deg, 3.0, std::iter::once((0.0, depth)), depth);
                let half = std::f64::consts::PI * 3.0 * got.to_radians().tan();
                let start = half_turns(depth, half) * half;
                assert!(got <= deg && start >= depth - 1e-9 && start <= depth + 1.5e-7, "{depth} mm at {deg}: {got}, {:e} over the plane", start - depth);
            }
        }
    }
}
