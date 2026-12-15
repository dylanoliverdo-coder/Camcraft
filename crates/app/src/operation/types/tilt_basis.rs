//! The tilt basis step (#2599): an edit that gives a tilt new angles
//! takes the current frame basis, so the plane X of a new index is the
//! same in a loaded old project as in a new one.
//!
//! Provenance: our own frame-basis contract (#2133 / PR #2157,
//! `crate::cl::TiltedFrame`); no vendor material.

use super::params::OpParams;

/// The 3+2 index of a planar operation (M5.1 stage B): the tool holds
/// one pose for the whole path - commanded by the RS-274 letters A and
/// B (degrees, [`crate::cl::pose`]'s convention, C left to the machine's
/// table spin), with the cut plane anchored at `origin` in world mm.
/// Stored, stamped and posted, never normalized: the letters ARE the
/// claim, and [`Tilt::frame`] is the one reading of them. `None` in a
/// parameter field is no index - the ordinary prismatic op.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
    /// 0 preserves the pre-#2133 frame; 1 ignores trigonometric dust.
    pub basis_version: u8,
    pub a_deg: f64,
    pub b_deg: f64,
    pub origin: [f64; 3],
}

impl Tilt {
    /// The frame this index commands under its persisted basis version.
    /// Non-finite angles or an unsupported version return None; the
    /// parameter door refuses these before generation.
    #[must_use]
    pub fn frame(&self) -> Option<crate::cl::TiltedFrame> {
        crate::cl::TiltedFrame::from_angles_versioned(
            crate::geometry::Point3::new(self.origin[0], self.origin[1], self.origin[2]),
            self.a_deg,
            self.b_deg,
            self.basis_version,
        )
    }

    /// By-name refusal behind [`Tilt::is_sane`] (#2133): names the out-of-range
    /// field, gives the canonical bounds (A in -90..90, B in -180..180), and
    /// explains that the face opposite the top is A 0 B 180.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        if self.basis_version > 1 {
            return Some("Tilted plane: unsupported frame basis version".into());
        }
        if !self.a_deg.is_finite() || !self.b_deg.is_finite() {
            return Some(
                "Tilted plane (3+2): Tool axis A and Tool axis B must be finite numbers (A -90..90 deg, B -180..180 deg)"
                    .into(),
            );
        }
        if !(-90.0..=90.0).contains(&self.a_deg) {
            return Some(format!(
                "Tilted plane (3+2): Tool axis A ({} deg) must be in -90..90 deg (Tool axis B -180..180 deg) - for the face opposite the top, use Tool axis A 0 and Tool axis B 180",
                self.a_deg
            ));
        }
        if !(-180.0..=180.0).contains(&self.b_deg) {
            return Some(format!(
                "Tilted plane (3+2): Tool axis B ({} deg) must be in -180..180 deg (Tool axis A -90..90 deg) - for the face opposite the top, use Tool axis A 0 and Tool axis B 180",
                self.b_deg
            ));
        }
        if !self.origin.iter().all(|v| v.is_finite() && v.abs() < 1e9) {
            return Some(
                "Tilted plane (3+2): Plane origin X, Y and Z must be finite numbers within 1e9 mm"
                    .into(),
            );
        }
        None
    }

    /// Door sanity (M5.1 stage B): every number finite, the anchor
    /// stably small, and the letters canonical - A in [-90, 90] and B
    /// in [-180, 180] - because [`crate::cl`]’s pose convention maps any OTHER
    /// letter pair is already the axis of one of these, and storing a
    /// non-canonical pose would give the same machine position two
    /// file identities (a stamp that changes for no motion).
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.refusal().is_none()
    }
}

/// The basis version that new tilts use (`crate::cl::TiltedFrame::new`).
pub const CURRENT_TILT_BASIS: u8 = 1;

impl OpParams {
    /// The tilt field of the planar kinds that carry one, as a slot the
    /// caller can write; None for the kinds that carry no 3+2 index
    /// (the same set that [`OpParams::tilt`] answers None for).
    pub fn tilt_slot(&mut self) -> Option<&mut Option<Tilt>> {
        match self {
            OpParams::Face { tilt, .. }
            | OpParams::Contour { tilt, .. }
            | OpParams::Pocket { tilt, .. }
            | OpParams::Adaptive2D { tilt, .. }
            | OpParams::Offset2D { tilt, .. }
            | OpParams::Engrave { tilt, .. }
            | OpParams::Chamfer2D { tilt, .. }
            | OpParams::Circular { tilt, .. }
            | OpParams::Slot { tilt, .. }
            | OpParams::Trace { tilt, .. }
            | OpParams::VCarve { tilt, .. } => Some(tilt),
            _ => None,
        }
    }

    /// The edit door's basis law (#2599). A legacy basis (version 0,
    /// a tilt from a file written before #2133) keeps its saved plane
    /// coordinates only while its angles stay as saved. When an edit
    /// gives the tilt new angles, the user sets a new index, and it
    /// takes [`CURRENT_TILT_BASIS`]: else an A0/B180 index set today on
    /// an old operation turns its plane XY 90 degrees from the same
    /// index on a new operation. An origin-only edit keeps the basis.
    #[must_use]
    pub fn with_stepped_tilt_basis(mut self, prev: &OpParams) -> OpParams {
        let before = prev.tilt();
        if let Some(Some(t)) = self.tilt_slot() {
            let same_angles = before.is_some_and(|b| b.a_deg == t.a_deg && b.b_deg == t.b_deg);
            if t.basis_version < CURRENT_TILT_BASIS && !same_angles {
                t.basis_version = CURRENT_TILT_BASIS;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::operation::{KIND_COUNT, OpType, seed_params};
    use crate::project::{params_from_json, params_to_json};

    use super::*;

    fn legacy(a_deg: f64, b_deg: f64) -> Option<Tilt> {
        Some(Tilt { basis_version: 0, a_deg, b_deg, origin: [0.0; 3] })
    }

    /// The slot set is the set of kinds whose file shape has a tilt:
    /// a kind that gains a tilt field and is missing here fails.
    #[test]
    fn the_tilt_slot_covers_each_kind_whose_file_shape_has_a_tilt() {
        for kind in 0..KIND_COUNT {
            let mut seed = seed_params(kind);
            let mut file = params_to_json(&seed);
            if let Some(fields) = file.as_object_mut().and_then(|m| m.values_mut().next()) {
                fields["tilt"] = serde_json::json!({ "a_deg": 10.0, "b_deg": 0.0, "origin": [0.0, 0.0, 0.0] });
            }
            let carries = params_from_json(&file).is_ok_and(|p| p.tilt().is_some());
            assert_eq!(seed.tilt_slot().is_some(), carries, "{:?}", seed.kind());
        }
    }

    #[test]
    fn new_angles_step_a_legacy_basis_and_kept_angles_do_not() {
        let mut prev = seed_params(OpType::Slot.ordinal());
        assert!(prev.tilt_slot().is_some(), "a slot carries a tilt");
        if let Some(slot) = prev.tilt_slot() {
            *slot = legacy(90.0, 0.0);
        }
        let with = |t: Option<Tilt>| {
            let mut p = prev.clone();
            if let Some(slot) = p.tilt_slot() {
                *slot = t;
            }
            p.with_stepped_tilt_basis(&prev).tilt()
        };
        assert_eq!(with(legacy(0.0, 180.0)).map(|t| t.basis_version), Some(1));
        assert_eq!(with(legacy(90.0, 0.0)).map(|t| t.basis_version), Some(0));
        let moved = Tilt { basis_version: 0, a_deg: 90.0, b_deg: 0.0, origin: [1.0, 2.0, 3.0] };
        assert_eq!(with(Some(moved)).map(|t| t.basis_version), Some(0));
        assert_eq!(with(None), None);
    }
}
