//! The file mirror of a sheet cut's corner loops and overcut (#4584):
//! two plain keys beside the plasma, waterjet and laser profile's own -
//! `corner_loops` (absent = none) and `overcut` (absent = 0). Additive:
//! an older file names neither, and reads as the plain cut it was.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use serde::{Deserialize, Serialize};

use crate::sheet::{ContourFinish, CornerLoops, LoopShape};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoopShapeDto {
    Triangle,
    Arc,
}

/// Corner loops: the least turn of an outside corner that takes one
/// (degrees), how far the cut runs past the corner (mm), and the shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CornerLoopsDto {
    pub min_angle: f64,
    pub size: f64,
    pub shape: LoopShapeDto,
}

impl CornerLoopsDto {
    pub(super) fn from_loops(l: CornerLoops) -> Self {
        CornerLoopsDto {
            min_angle: l.min_angle,
            size: l.size,
            shape: match l.shape {
                LoopShape::Triangle => LoopShapeDto::Triangle,
                LoopShape::Arc => LoopShapeDto::Arc,
            },
        }
    }
}

/// The op's finish from its two keys.
pub(super) fn finish_of(loops: Option<CornerLoopsDto>, overcut: f64) -> ContourFinish {
    ContourFinish {
        corner_loops: loops.map(|l| CornerLoops {
            min_angle: l.min_angle,
            size: l.size,
            shape: match l.shape {
                LoopShapeDto::Triangle => LoopShape::Triangle,
                LoopShapeDto::Arc => LoopShape::Arc,
            },
        }),
        overcut,
    }
}

/// serde's `skip_serializing_if` for the absent overcut.
#[allow(clippy::trivially_copy_pass_by_ref)]
pub(super) fn is_zero(v: &f64) -> bool {
    *v == 0.0
}
