//! Checks over all entity rows of a project file (#4779), run before any
//! world write. A row's placement must be finite with a usable rotation:
//! the loader would turn a zero-norm rotation into the identity without a
//! word. Each row's name must be its own: the by-name lookups keep only
//! one of two rows with one name, so the post could read the wrong row.
//! Provenance: our own checks over the project file's entity rows.

use super::*;

/// Refuse a corrupt row by name. `Ok` when every row has a usable
/// placement and a name that no other row has.
pub(super) fn check(entities: &[EntityDto]) -> Result<(), ProjectError> {
    let mut names = std::collections::HashSet::new();
    for dto in entities {
        if !dto.translation.iter().all(|v| v.is_finite())
            || !dto.rotation.iter().all(|v| v.is_finite())
            || crate::geometry::normalize_quat(dto.rotation).is_none()
        {
            return Err(corrupt(format!(
                "'{}' has a non-finite or degenerate placement (origin or rotation)",
                dto.name
            )));
        }
        if !names.insert(dto.name.as_str()) {
            return Err(corrupt(format!("two entities are named '{}'", dto.name)));
        }
    }
    Ok(())
}
