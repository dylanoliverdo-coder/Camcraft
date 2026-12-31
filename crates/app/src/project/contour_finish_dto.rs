//! The 2D Contour finish sequence's file mirror (#4303): the radial
//! finish allowance, the finishing passes and the spring passes.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

use crate::machining2d::ContourFinish;

fn default_allowance() -> f64 {
    ContourFinish::DEFAULT.allowance
}

fn default_passes() -> u32 {
    ContourFinish::DEFAULT.passes
}

/// An absent key takes the value a newly enabled sequence starts from,
/// so `"finish": {}` enables the sequence at its defaults.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContourFinishDto {
    #[serde(default = "default_allowance")]
    pub allowance: f64,
    #[serde(default = "default_passes")]
    pub passes: u32,
    #[serde(default)]
    pub spring_passes: u32,
}

impl From<ContourFinish> for ContourFinishDto {
    fn from(f: ContourFinish) -> Self {
        ContourFinishDto { allowance: f.allowance, passes: f.passes, spring_passes: f.spring_passes }
    }
}

impl From<ContourFinishDto> for ContourFinish {
    fn from(d: ContourFinishDto) -> Self {
        ContourFinish { allowance: d.allowance, passes: d.passes, spring_passes: d.spring_passes }
    }
}
