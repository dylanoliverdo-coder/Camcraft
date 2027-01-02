//! The words for the straight way up of a tilted tool (#9847): what it meets, and
//! the repair that can work there. The words for the spindle nose in the stock (#10179) too.
//!
//! Provenance: our own words over our own warning kind; no HSMWorks material.

use camcraft_app::verify::InTheWay;

use super::CLEARANCE_FIELD;
use super::words::{Said, say};

/// `raise_clears`: a larger clearance height was read and is a way round.
pub(super) fn said(what: InTheWay, tilt_deg: f64, raise_clears: bool) -> Said {
    let (key, meets) = match what {
        InTheWay::Part => ("way up part", "goes through the part"),
        InTheWay::Stock => ("way up stock", "goes through the stock"),
        InTheWay::Fixture => ("way up fixture", "strikes a fixture"),
        InTheWay::NotJudged => {
            let sentence = format!("with the head at {tilt_deg:.0} degrees, the way straight up was not checked");
            return say("way up unjudged", sentence, "check the tool, the part, the stock and the fixtures", None);
        }
        InTheWay::PoseNotRead => {
            let sentence = "the machine does not say what its rotaries turn: the way straight up was not checked";
            return say("way up pose", sentence, "load the machine again, or correct its machine file", None);
        }
        InTheWay::LineNotRead => {
            let sentence = "the line of the table rotary is not read here: the way straight up was not checked";
            return say("way up line", sentence, "give the operation a direction that the head reaches with the table at 0", None);
        }
    };
    let sentence = format!("with the head at {tilt_deg:.0} degrees, the way straight up {meets}");
    if raise_clears {
        say(key, sentence, "raise the clearance height", Some(CLEARANCE_FIELD))
    } else {
        say(key, sentence, "end the operation at a smaller head angle, or turn the part with a table", None)
    }
}

/// The spindle nose in the stock. `longer`: how much longer the tool must be.
pub(super) fn nose(near: bool, longer: String, field: Option<&'static str>) -> Said {
    let met = if near { "is too close to the stock to be judged clear" } else { "goes into the stock that still stands" };
    let remedy = format!("use a tool that is at least {longer} longer, or cut that stock away before");
    say("nose stock", format!("the spindle nose {met}"), remedy, field)
}
