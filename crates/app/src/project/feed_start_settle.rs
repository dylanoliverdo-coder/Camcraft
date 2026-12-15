//! Load step for #5098: a project saved by v0.29.0 can hold a stated
//! feed-start height on an operation kind that does not read it. The
//! command door refuses such a value now; the load door reads it as
//! `Auto` (generation already ignored it) and names the operation in a
//! load note, so the file opens and the next save writes no key.
//!
//! Provenance: our own persistence contract; no vendor material consulted.

use super::{EntityDto, EntityKind, ParamsDto};

/// Read each stated feed start on a non-reading kind as `Auto`,
/// returning one load note for each operation that changed.
pub(super) fn settle(entities: &mut [EntityDto]) -> Vec<String> {
    let mut notes = Vec::new();
    for dto in entities.iter_mut() {
        if dto.kind != Some(EntityKind::Operation) {
            continue;
        }
        let Some(op) = dto.operation.as_mut() else {
            continue;
        };
        let mut params = op.params.to_params();
        if params.read_unread_feed_start_as_auto() {
            op.params = ParamsDto::from_params(&params);
            notes.push(format!(
                "operation '{}': {} does not read the feed-start height - the stated value is read as Auto",
                dto.name,
                params.kind().info().label
            ));
        }
    }
    notes
}
