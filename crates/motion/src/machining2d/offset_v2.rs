//! 2D Offset on the path kernel (#4884): the area cleared by offset rings,
//! which are the rings of the V2 2D Pocket (`pocket_v2`, Waterline). The
//! accepted design gives both kinds the one base strategy "offset rings"
//! (`docs/design/path-kernel-k0-rev3.md` 1.2), as the old planner does. This
//! module has no geometry of its own: it names 2D Offset in each refusal.
//! Provenance: our own design record `docs/decisions/4884-v2-offset.md`.

use super::corner_relief::CornerRelief;
use super::face::GenError;
use super::pocket::PocketParams;
use super::pocket_strategy::PocketStrategy;
use super::pocket_v2::{V2_POCKET, pocket_v2, pocket_v2_settings};
use crate::cl::Toolpath;
use crate::geo2d::Region;

/// The text that leads each refusal that names a feature.
pub const V2_OFFSET: &str = "V2 2D Offset";

/// `p` on the rings: 2D Offset has no strategy of its own to choose.
fn on_rings(p: &PocketParams) -> PocketParams {
    PocketParams { strategy: PocketStrategy::Waterline, ..*p }
}

/// A text of the shared ring planner in the words of this kind (review of
/// #8793): its name, no pocket, and no strategy, which 2D Offset has not.
fn in_words(text: &str) -> String {
    [
        (V2_POCKET, V2_OFFSET),
        ("let the planner take the next strategy (zigzag rows)", "use the old planner"),
        ("let the planner take the next strategy", "use the old planner"),
        ("a pocket", "an area"),
        ("pocket", "area"),
    ]
    .iter()
    .fold(text.to_string(), |t, (from, to)| t.replace(from, to))
}

/// A refusal of the shared ring planner, in the words of this kind.
fn renamed(e: GenError) -> GenError {
    match e {
        GenError::Invalid(text) => GenError::Invalid(in_words(&text)),
        GenError::Empty(text) => GenError::Empty(in_words(&text)),
        GenError::At { msg, at } => GenError::At { msg: in_words(&msg), at },
        other => other,
    }
}

/// True when no setting of `p` alone is refused ([`pocket_v2_settings`]).
#[must_use]
pub fn offset_v2_settings(p: &PocketParams, corner_relief: &CornerRelief) -> bool {
    pocket_v2_settings(&on_rings(p), corner_relief)
}

/// The V2 path of a 2D Offset of `walls` (each outline with the
/// islands inside it, as `pocket_v2`), or
/// the refusal by name. The caller checks the stock above Top of Part.
pub fn offset_v2(p: &PocketParams, walls: &Region, corner_relief: &CornerRelief) -> Result<Toolpath, GenError> {
    crate::machining2d::v2_shared::camcraft_only(V2_OFFSET)?;
    let mut path = pocket_v2(&on_rings(p), walls, corner_relief).map_err(renamed)?;
    for note in &mut path.notes {
        *note = in_words(note);
    }
    Ok(path)
}

#[cfg(test)]
#[path = "offset_v2_tests.rs"]
mod tests;
