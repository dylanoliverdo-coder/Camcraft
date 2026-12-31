//! The spot-to-diameter door at command creation (#897): a spot states
//! its mouth, the mouth is a usable diameter, and the depth is not also
//! stated. Anything else is refused by name when a command is made, not
//! deep in a post. The tool's side (a mouth wider than the tool, a depth
//! past the flutes, a hole too shallow) is the generator's door.
//!
//! Provenance: our own validate-early law (AGENTS.md Prime Directive).

use crate::drilling::CycleChoice;
use crate::operation::types::params::OpParams;

impl OpParams {
    /// The by-name refusal of a spot-to-diameter cycle that is not usable.
    #[must_use]
    pub fn spot_to_refusal(&self) -> Option<String> {
        let OpParams::Drill { cycle, bottom_z, .. } = self else {
            return None;
        };
        let CycleChoice::SpotTo { mouth_um } = *cycle else {
            return None;
        };
        if mouth_um == 0 {
            return Some("spot to a diameter needs a diameter: give the mouth diameter of the spot".into());
        }
        if CycleChoice::spot_to(f64::from(mouth_um) / 1000.0).is_err() {
            return Some(format!("the spot diameter {} mm is not usable", f64::from(mouth_um) / 1000.0));
        }
        bottom_z.is_some().then(|| {
            "spot to a diameter takes its depth from the tool's point - remove the stated Bottom".into()
        })
    }
}
