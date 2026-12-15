//! The Center Punch's file mirror (#4587): the op's parameters as plain
//! keys. Additive - no older file names the kind, so an absent key
//! never needs a default. `head` is always written, so that a params
//! patch can name it.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use crate::operation::{CenterPunchOp, MarkHead};

/// The head's word in the file.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarkHeadDto {
    #[default]
    Torch,
    Marker,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CenterPunchDto {
    pub clearance_z: HeightDto,
    pub top_z: HeightDto,
    pub min_diameter: f64,
    pub max_diameter: f64,
    pub dwell: f64,
    #[serde(default)]
    pub head: MarkHeadDto,
}

impl CenterPunchDto {
    pub(super) fn from_op(p: &CenterPunchOp) -> Self {
        CenterPunchDto {
            clearance_z: p.clearance_z.into(),
            top_z: p.top_z.into(),
            min_diameter: p.min_diameter,
            max_diameter: p.max_diameter,
            dwell: p.dwell,
            head: match p.head {
                MarkHead::Torch => MarkHeadDto::Torch,
                MarkHead::Marker => MarkHeadDto::Marker,
            },
        }
    }

    pub(super) fn to_params(&self) -> OpParams {
        OpParams::CenterPunch(CenterPunchOp {
            clearance_z: self.clearance_z.into(),
            top_z: self.top_z.into(),
            min_diameter: self.min_diameter,
            max_diameter: self.max_diameter,
            dwell: self.dwell,
            head: match self.head {
                MarkHeadDto::Torch => MarkHead::Torch,
                MarkHeadDto::Marker => MarkHead::Marker,
            },
        })
    }
}
