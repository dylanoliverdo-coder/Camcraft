//! The settings of the page for the V2 Circular (#4888): each one that is not
//! planned is refused by name, and one that does nothing is named on the path.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`.

use super::path::Start;
use super::{angle, refuse};
use crate::entry::Entry3D;
use crate::links::Link;
use crate::machining2d::face::GenError;
use crate::machining2d::v2_links::supported_approach;
use crate::machining2d::{CircularParams, PassStart};

/// Each setting of `p` that V2 does not plan, refused by name, and the start that it asks for. Each field is named, so a
/// new field does not compile until its author decides.
pub(super) fn supported(p: &CircularParams) -> Result<Start, GenError> {
    let CircularParams {
        center: _,
        radius: _,
        bottom_z: _,
        top_z: _,
        tool_diameter: _,
        stock_to_leave: _,
        stepover: _,
        stepdown: _,
        clearance_z: _,
        // No hop at the retract plane exists: it is only checked, as by the old planner (`idle` says so on the path).
        retract_z: _,
        feed: _,
        plunge_feed: _,
        climb: _,
        vault,
        pass_start,
        entry,
        helix_radius,
        links,
    } = p;
    if *vault {
        return Err(refuse("does not plan a Vault floor yet"));
    }
    if *pass_start == PassStart::Outside {
        return Err(refuse("cuts from the inside out: it does not plan Outside as the pass start (use Auto or Inside)"));
    }
    let mut shown = angle::shown(links, *entry);
    if *entry == Entry3D::Helix {
        angle::supported(&shown)?;
    }
    shown.approach.helix_angle = 0.0;
    supported_approach(&shown).map_err(refuse)?;
    let crate::links::Links { transition, ramp_angle: _, helix_pitch, level, pass: _, max_stay_down: _, approach: _ } = &shown;
    if transition.is_some_and(|t| t != *entry) {
        return Err(refuse("does not plan a level transition that is not the entry yet: each level has the same entry"));
    }
    if *helix_pitch != 0.0 {
        return Err(refuse("does not plan a typed helix pitch yet: the helix angle gives the pitch"));
    }
    if !matches!(level, Link::Clearance | Link::Auto) {
        return Err(refuse("does not plan a retract-plane or keep-down link between levels yet"));
    }
    match entry {
        Entry3D::Plunge => Ok(Start::Plunge),
        Entry3D::Helix => Ok(Start::Helix(*helix_radius)),
        Entry3D::Ramp => Err(refuse("does not plan a Ramp entry yet: use Plunge or Helix")),
        _ => Err(refuse("does not plan an Arc entry yet: use Plunge or Helix")),
    }
}

/// True when V2 refuses no setting of `p` by itself. The tool, the hole and the heights do not count.
#[must_use]
pub fn circular_v2_settings(p: &CircularParams) -> bool {
    supported(p).is_ok()
}

/// The settings of the page that are not at their defaults and do nothing here, for one note on the path.
pub(super) fn idle(p: &CircularParams) -> Vec<&'static str> {
    let d = crate::links::Links::PLANAR;
    [(p.retract_z.is_some(), "Retract Z"), (p.links.pass != d.pass, "the link between passes"), (p.links.max_stay_down != d.max_stay_down, "the longest stay-down link"), (p.links.ramp_angle != d.ramp_angle, "the ramp angle of the level links")]
        .into_iter()
        .filter_map(|(set, name)| set.then_some(name))
        .collect()
}
