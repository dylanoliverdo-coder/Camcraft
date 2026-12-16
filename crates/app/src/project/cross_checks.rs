//! The cross-entity checks of a project load, before any world write: each
//! one reads the whole entity list. Own design note: refuse a corrupt file
//! whole rather than leave a half-loaded document.

use super::*;

/// Every cross-entity load check, in order: operation spindle speeds
/// (#5172), pattern members (#3012), model group members (#4596) and
/// shared geometry rows (#5985).
pub(super) fn validate_all(entities: &[EntityDto]) -> Result<(), ProjectError> {
    super::validate_spindle::validate_ops(entities)?;
    super::pattern_dto::validate_members(entities)?;
    super::model_group_dto::validate_members(entities)?;
    super::shared_geometry_dto::validate_all(entities)
}
