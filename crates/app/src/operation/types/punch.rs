//! The Center Punch operation's stored parameters (#4587): the band of
//! circle diameters that take a mark, how long a mark lasts, and which
//! head makes it - resolved into the motion crate's
//! `sheet::punch::PunchParams` at generation.
//!
//! Provenance: our own parameter set over public sheet-cutting practice
//! (the SheetCam TNG manual, behaviour only: a plasma drilling
//! operation over the circles between a minimum and a maximum diameter,
//! and a plate marker at an offset from the torch).

use super::height::Height;

/// Which head makes the marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkHead {
    /// The torch itself: a short timed fire.
    #[default]
    Torch,
    /// The machine file's marking head (`tooling.marking_head`), at its
    /// XY offset from the torch.
    Marker,
}

/// The Center Punch's parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct CenterPunchOp {
    /// The travel plane between the marks.
    pub clearance_z: Height,
    /// The plate's top: the plane a mark stands at.
    pub top_z: Height,
    /// The band of circle diameters that take a mark, mm, ends included.
    pub min_diameter: f64,
    pub max_diameter: f64,
    /// How long each mark lasts, seconds.
    pub dwell: f64,
    pub head: MarkHead,
}

impl CenterPunchOp {
    /// Structural sanity (no world): every number finite and in range.
    /// The motion crate's door repeats the refusals by name at
    /// generation; this is the command door's yes / no.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.refusal().is_none() && self.clearance_z.is_sane() && self.top_z.is_sane()
    }

    /// The by-name refusal of a number the mark cannot mean: the
    /// command door's early word. `None` when the numbers are taken.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        if !(self.min_diameter.is_finite() && self.min_diameter >= 0.0) {
            return Some(format!("Center Punch: the minimum diameter must be zero or more (it is {})", self.min_diameter));
        }
        if !(self.max_diameter.is_finite() && self.max_diameter > 0.0) {
            return Some(format!("Center Punch: the maximum diameter must be above zero (it is {})", self.max_diameter));
        }
        if self.min_diameter > self.max_diameter {
            return Some(format!(
                "Center Punch: the minimum diameter ({:.3}) is above the maximum ({:.3})",
                self.min_diameter, self.max_diameter
            ));
        }
        if !crate::cl::mark_dwell_ok(self.dwell) {
            return Some(format!(
                "Center Punch: the dwell must be from 0.001 s to {:.0} s (it is {}) - a mark is a short fire",
                crate::cl::MAX_MARK_DWELL,
                self.dwell
            ));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::types::OpParams;

    #[test]
    fn center_punch_params_check_stored_height_sanity() {
        let punch = CenterPunchOp {
            clearance_z: Height::fixed(5.0),
            top_z: Height::fixed(0.0),
            min_diameter: 3.0,
            max_diameter: 12.0,
            dwell: 0.25,
            head: MarkHead::Torch,
        };
        assert!(OpParams::CenterPunch(punch.clone()).is_sane());
        let bad = CenterPunchOp { top_z: Height::fixed(f64::NAN), ..punch };
        assert!(bad.refusal().is_none());
        assert!(!OpParams::CenterPunch(bad).is_sane());
    }
}
