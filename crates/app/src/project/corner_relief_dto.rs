//! Corner-relief project-file DTOs (split from `project/params.rs`).

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CornerReliefKindDto {
    #[default]
    None,
    Dogbone,
    #[serde(rename = "t_bone", alias = "tbone", alias = "t-bone", alias = "T-bone")]
    TBone,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TBoneDirectionDto {
    #[default]
    LongEdge,
    ShortEdge,
    Horizontal,
    Vertical,
}

impl TBoneDirectionDto {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CornerReliefChoiceDto {
    None,
    Dogbone,
    #[serde(rename = "t_bone_first", alias = "tbone_first")]
    TBoneFirst,
    #[serde(rename = "t_bone_second", alias = "tbone_second")]
    TBoneSecond,
    #[serde(rename = "t_bone_x", alias = "tbone_x")]
    TBoneX,
    #[serde(rename = "t_bone_y", alias = "tbone_y")]
    TBoneY,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct CornerReliefOverrideDto {
    pub at: [f64; 2],
    pub choice: CornerReliefChoiceDto,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CornerReliefDto {
    #[serde(default)]
    pub kind: CornerReliefKindDto,
    #[serde(default, skip_serializing_if = "TBoneDirectionDto::is_default")]
    pub tbone_direction: TBoneDirectionDto,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<CornerReliefOverrideDto>,
}

impl CornerReliefDto {
    pub(super) fn is_default(&self) -> bool {
        self.kind == CornerReliefKindDto::None
            && self.tbone_direction == TBoneDirectionDto::default()
            && self.overrides.is_empty()
    }
}

/// The corner relief as the file states it (moved from `params_impl.rs`,
/// #6509 review).
pub(super) fn cr_to_dto(cr: &crate::machining2d::CornerRelief) -> CornerReliefDto {
    use crate::machining2d::{CornerReliefChoice as C, CornerReliefKind as K, TBoneDirection as D};
    CornerReliefDto {
        kind: match cr.kind {
            K::None => CornerReliefKindDto::None,
            K::Dogbone => CornerReliefKindDto::Dogbone,
            K::TBone => CornerReliefKindDto::TBone,
        },
        tbone_direction: match cr.tbone_direction {
            D::LongEdge => TBoneDirectionDto::LongEdge,
            D::ShortEdge => TBoneDirectionDto::ShortEdge,
            D::Horizontal => TBoneDirectionDto::Horizontal,
            D::Vertical => TBoneDirectionDto::Vertical,
        },
        overrides: cr
            .overrides
            .iter()
            .map(|ov| CornerReliefOverrideDto {
                at: [ov.at.x, ov.at.y],
                choice: match ov.choice {
                    C::None => CornerReliefChoiceDto::None,
                    C::Dogbone => CornerReliefChoiceDto::Dogbone,
                    C::TBoneFirst => CornerReliefChoiceDto::TBoneFirst,
                    C::TBoneSecond => CornerReliefChoiceDto::TBoneSecond,
                    C::TBoneX => CornerReliefChoiceDto::TBoneX,
                    C::TBoneY => CornerReliefChoiceDto::TBoneY,
                },
            })
            .collect(),
    }
}

/// The corner relief a file states, read back.
pub(super) fn cr_from_dto(dto: &CornerReliefDto) -> crate::machining2d::CornerRelief {
    use crate::machining2d::{CornerRelief, CornerReliefChoice as C, CornerReliefKind as K, CornerReliefOverride, TBoneDirection as D};
    CornerRelief {
        kind: match dto.kind {
            CornerReliefKindDto::None => K::None,
            CornerReliefKindDto::Dogbone => K::Dogbone,
            CornerReliefKindDto::TBone => K::TBone,
        },
        tbone_direction: match dto.tbone_direction {
            TBoneDirectionDto::LongEdge => D::LongEdge,
            TBoneDirectionDto::ShortEdge => D::ShortEdge,
            TBoneDirectionDto::Horizontal => D::Horizontal,
            TBoneDirectionDto::Vertical => D::Vertical,
        },
        overrides: dto
            .overrides
            .iter()
            .map(|ov| CornerReliefOverride {
                at: crate::geo2d::Point2::new(ov.at[0], ov.at[1]),
                choice: match ov.choice {
                    CornerReliefChoiceDto::None => C::None,
                    CornerReliefChoiceDto::Dogbone => C::Dogbone,
                    CornerReliefChoiceDto::TBoneFirst => C::TBoneFirst,
                    CornerReliefChoiceDto::TBoneSecond => C::TBoneSecond,
                    CornerReliefChoiceDto::TBoneX => C::TBoneX,
                    CornerReliefChoiceDto::TBoneY => C::TBoneY,
                },
            })
            .collect(),
    }
}
