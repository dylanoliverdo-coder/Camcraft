//! The pitch of the helix entry of 2D Adaptive (#5671). The plan reads its
//! entry bore as cut to full depth, but the helix leaves a ramp ring: the
//! lap that follows it removes up to one pitch of depth across the cutter in
//! one flat pass. A pitch that is shallow enough keeps that lap inside the
//! cap that the planner itself allows (`OVERLOAD_CAP` x the optimal load).
//! One law holds for each pitch that the entry or a level transition can
//! use: the law of the entry, a stated pitch and a stated helix angle. A cap
//! pitch that needs more turns than a bore can post is refused by name,
//! never raised above the cap.
//!
//! Provenance: our own reading of the lap's chip section (the radial width
//! of the optimal load times the depth of the level); no vendor material.

use super::adaptive::OVERLOAD_CAP;
use super::equal_steps::cut_levels_for;
use super::gen_error::GenError;
use super::pocket::PocketParams;
use super::pocket_strategy::PocketStrategy;
use crate::entry::Entry3D;
use crate::links::helix_turns;

/// The pocket's params with each helix pitch held under the lap cap, and the
/// note that says so. `None` where the law changes nothing: not an Adaptive
/// helix entry, or each pitch is already inside the cap.
pub(super) type Capped = (PocketParams, String);

/// The cap pitch (mm): the planner's cap for one mm of lap path, divided by
/// the width of the cutter, for the SHALLOWEST bite of the ladder that the
/// pocket cuts (a short last level has the tightest cap, and one pitch is
/// shared by each helix). A ladder that cannot be built has no cap here: the
/// pocket refuses it by its own law.
fn cap_pitch(p: &PocketParams) -> Option<f64> {
    let zs = cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown).ok()?;
    let mut above = p.top_z;
    let mut least = f64::INFINITY;
    for z in zs {
        let bite = above - z;
        if bite > 1e-9 {
            least = least.min(bite);
        }
        above = z;
    }
    let cap = OVERLOAD_CAP * p.optimal_load * least;
    (cap.is_finite() && cap > 0.0).then_some(cap)
}

/// Hold each pitch of an Adaptive helix under the lap cap (see the module).
pub(super) fn capped(p: &PocketParams, strategy: PocketStrategy) -> Result<Option<Capped>, GenError> {
    let uses_helix = p.entry == Entry3D::Helix || p.links.transition == Some(Entry3D::Helix);
    if strategy != PocketStrategy::Adaptive || !uses_helix {
        return Ok(None);
    }
    let Some(cap) = cap_pitch(p) else { return Ok(None) };
    let a = &p.links.approach;
    // The pitch that the entry uses now: a stated angle, else a stated
    // pitch, else the entry's law (one turn for each helix diameter of drop).
    // A narrower helix radius only lowers the pitch of an angle.
    let entry = match a.entry_pitch(p.helix_radius) {
        x if x > 0.0 => x,
        _ => 2.0 * p.helix_radius,
    };
    // A level transition uses its own stated pitch, else the same law.
    let transition = if p.links.helix_pitch > 0.0 { p.links.helix_pitch } else { 2.0 * p.helix_radius };
    if entry <= cap && transition <= cap {
        return Ok(None);
    }
    // The cap pitch must be postable: its turns over the whole descent.
    if helix_turns(p.clearance_z - p.bottom_z, p.helix_radius, cap).is_none() {
        return Err(GenError::Invalid(format!(
            "adaptive: the helix entry needs a pitch of at most {cap:.4} mm to keep the lap that follows it inside the load cap, which asks more turns than a helix can post; use a ramp or plunge entry, or a deeper level"
        )));
    }
    let mut out = *p;
    if entry > cap {
        out.links.approach.helix_pitch = cap;
        out.links.approach.helix_angle = 0.0;
    }
    if transition > cap {
        out.links.helix_pitch = cap;
    }
    let note = match (entry > cap, transition > cap) {
        (true, true) => format!(
            "adaptive: helix pitch held at {cap:.3} mm (it was {entry:.3} mm for the entry, {transition:.3} mm for a level change) so that the lap after the helix stays inside the load cap"
        ),
        (true, false) => format!(
            "adaptive: entry helix pitch held at {cap:.3} mm (it was {entry:.3} mm) so that the lap after the helix stays inside the load cap"
        ),
        (false, true) => format!(
            "adaptive: level-change helix pitch held at {cap:.3} mm (it was {transition:.3} mm) so that the lap after the helix stays inside the load cap"
        ),
        (false, false) => unreachable!("checked above"),
    };
    Ok(Some((out, note)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::Links;

    fn base_params() -> PocketParams {
        PocketParams {
            tool_diameter: 12.0,
            stepover: 3.0,
            stock_to_leave: 0.0,
            clearance_z: 2.0,
            retract_z: Some(1.0),
            top_z: 0.0,
            bottom_z: -4.0,
            stepdown: 2.0,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            strategy: PocketStrategy::Adaptive,
            entry: Entry3D::Helix,
            helix_radius: 2.5,
            optimal_load: 1.0,
            blend_turns: false,
            blend_radius: None,
            links: Links::PLANAR,
        }
    }

    #[test]
    fn typed_pitch_below_cap_stays_while_other_pitch_is_held() {
        // cap = OVERLOAD_CAP (2.0) * optimal_load (1.0) * least_bite (2.0) = 4.0 mm.
        let mut p = base_params();
        p.links.approach.helix_pitch = 1.5;
        p.links.approach.helix_angle = 3.0;
        p.links.helix_pitch = 6.0;
        let (out, note) = capped(&p, PocketStrategy::Adaptive)
            .expect("valid")
            .expect("transition capped");
        assert_eq!(out.links.approach.helix_pitch, 1.5);
        assert_eq!(out.links.approach.helix_angle, 3.0);
        assert_eq!(out.links.helix_pitch, 4.0);
        assert!(note.contains("level-change helix pitch held at 4.000 mm"), "{note}");

        let mut q = base_params();
        q.links.approach.helix_pitch = 6.0;
        q.links.approach.helix_angle = 0.0;
        q.links.helix_pitch = 1.5;
        let (out2, note2) = capped(&q, PocketStrategy::Adaptive)
            .expect("valid")
            .expect("entry capped");
        assert_eq!(out2.links.approach.helix_pitch, 4.0);
        assert_eq!(out2.links.approach.helix_angle, 0.0);
        assert_eq!(out2.links.helix_pitch, 1.5);
        assert!(note2.contains("entry helix pitch held at 4.000 mm"), "{note2}");
    }
}
