//! The laser cut's stream PARAMs (#4081): the operation's beam power
//! (percent of the source's maximum) and its pierce time (seconds), said
//! before the section opens so the laser post can write its S word and
//! its pierce dwell. A laser post refuses by name a section that states
//! no `LaserPower`, so a milling, plasma or waterjet path never posts as
//! a laser cut. Every other op's stream is unchanged.
//!
//! The beam on / off state has no record: every cutting move of a Laser
//! Profile path is a lit move and every rapid is beam-off travel (the
//! sheet generator's cover law holds it, `motion::sheet::laws`), which is
//! how a laser-mode control reads the motion words too.
//!
//! Provenance: our own stream vocabulary (docs/CNC-INTERMEDIATE.md). The
//! power as a fraction of the maximum is how the public Grbl wiki
//! ("Grbl v1.1 Laser Mode") describes the S word against `$30`. No
//! vendor material.

use crate::operation::OpParams;
use crate::post::cnc::Record;
use serde_json::json;

/// Insert `PARAM LaserPower` and `PARAM LaserPierce` ahead of the
/// stream's first TOOL / SECTION record, for a Laser Profile. A number
/// that is not finite is not said - the post refuses the section by name
/// for want of it.
pub(super) fn insert(params: &OpParams, records: &mut Vec<Record>) {
    let OpParams::LaserProfile(p) = params else {
        return;
    };
    let mut add = Vec::new();
    if p.power.is_finite() {
        add.push(Record::Param { name: "LaserPower".into(), value: json!(p.power) });
        if p.pierce_time.is_finite() {
            add.push(Record::Param { name: "LaserPierce".into(), value: json!(p.pierce_time) });
        }
    }
    let at = records
        .iter()
        .position(|r| matches!(r, Record::Tool { .. } | Record::Section { .. }))
        .unwrap_or(records.len());
    records.splice(at..at, add);
}
