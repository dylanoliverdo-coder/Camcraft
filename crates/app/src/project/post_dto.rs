//! Project file DTOs for `ProgramInfo` and `PostOptions` (split out of `file.rs`).
//!
//! Provenance: our own persistence DTOs (issues #34, #258, #596, #760, #1532).

use serde::{Deserialize, Serialize};

/// The file mirror of the `ProgramInfo` singleton (#258): each value
/// absent when not stated. A loaded value is checked by the same rules
/// `SetProgramInfo` runs; one they refuse is a corrupt file.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ProgramDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// The file mirror of the `PostOptions` singleton (issue #34): each
/// choice spelled by its word, absent when it is the default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PostOptionsDto {
    /// `"g76"` for the cycle; absent is the G32 passes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threading: Option<String>,
    /// `"inch"` / `"mm"`: the unit the program ends in (#596), additive
    /// (no version step); absent leaves the program's unit modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_units: Option<String>,
    /// What the post does between setups (#1532): `"optional-stop"`,
    /// `"continue"` or `"file-per-setup"`; absent is the default pause
    /// (M0), additive (no version step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between_setups: Option<String>,
    /// How a Z-rotated work offset posts (#760): `"control"`; absent is
    /// the default `"bake"` (additive, no version step).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wcs_rotation: Option<String>,
    /// Per-post declared script option overrides keyed by `post_key` (#258),
    /// additive (no version step); absent leaves all script defaults intact.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub script: std::collections::BTreeMap<
        String,
        std::collections::BTreeMap<String, crate::post::options::OptionValue>,
    >,
}
