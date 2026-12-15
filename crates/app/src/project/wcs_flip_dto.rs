//! #1720 (v67): the file form of a WCS row's reversed axes.
//!
//! Provenance: our own file grammar; no vendor material.

use serde::{Deserialize, Serialize};

/// #1720 (v67): the reversed axes of a WCS row. Only a set axis writes
/// its key; an unknown key is a corrupt file.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WcsFlipDto {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub x: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub y: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub z: bool,
}
