//! File mirror of a Trace's edge-follow record (#6509).
//! Provenance: our own project format.
//!
//! A file whose Trace states the record steps to
//! [`EDGE_FOLLOW_PROJECT_VERSION`], so an older reader refuses it by
//! version instead of dropping the record and posting the planar trace
//! the author did not see. A file without one keeps its old version.

use serde::{Deserialize, Serialize};

use super::*;
use crate::operation::{EdgeFollow, EdgeFollowSide};

/// v100 (#6509), conditional: an operation states a Trace edge-follow
/// record (`edge`). A v100 file has the current PROJECT_VERSION shape plus
/// the key, and may also hold the records of the other conditional steps
/// (`apply.rs`). The step stands above #6132's v99 document work offset
/// and #4718's v98 so that each reader of an earlier step refuses it.
pub const EDGE_FOLLOW_PROJECT_VERSION: u32 = 100;
const _: () = assert!(
    EDGE_FOLLOW_PROJECT_VERSION > super::wcs_pick::DOC_WORK_OFFSET_PROJECT_VERSION
        && EDGE_FOLLOW_PROJECT_VERSION > super::floor_stock_version::FLOOR_STOCK_PROJECT_VERSION
        && EDGE_FOLLOW_PROJECT_VERSION > super::file::WCS_FROM_PIVOT_PROJECT_VERSION
        && EDGE_FOLLOW_PROJECT_VERSION > super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION,
    "the edge-follow step of #6509 must stand above every other conditional step"
);
// v100 is not the next ladder number. If PROJECT_VERSION moves, a v100
// file (the v88 shape plus the key) would read as the new version and skip
// its migrations. Stop the build so that a person maps v100 again.
const _: () = assert!(
    PROJECT_VERSION == 88,
    "v100 (#6509) reads as the v88 shape: map the edge-follow step again when PROJECT_VERSION moves"
);

/// The side word of the file and of MCP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeSideDto {
    #[default]
    On,
    Left,
    Right,
    Outside,
    Inside,
}

/// The edge-follow record as the file states it (mm).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeFollowDto {
    /// The control point's distance from the tool axis.
    #[serde(default)]
    pub radial: f64,
    /// The control point's height above the tool tip.
    #[serde(default)]
    pub depth: f64,
    #[serde(default)]
    pub side: EdgeSideDto,
    /// The kept run: two plan points `[[x, y], [x, y]]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep: Option<[[f64; 2]; 2]>,
}

impl From<&EdgeFollow> for EdgeFollowDto {
    fn from(e: &EdgeFollow) -> Self {
        let side = match e.side {
            EdgeFollowSide::On => EdgeSideDto::On,
            EdgeFollowSide::Left => EdgeSideDto::Left,
            EdgeFollowSide::Right => EdgeSideDto::Right,
            EdgeFollowSide::Outside => EdgeSideDto::Outside,
            EdgeFollowSide::Inside => EdgeSideDto::Inside,
        };
        Self { radial: e.radial, depth: e.depth, side, keep: e.keep }
    }
}

impl From<&EdgeFollowDto> for EdgeFollow {
    fn from(d: &EdgeFollowDto) -> Self {
        let side = match d.side {
            EdgeSideDto::On => EdgeFollowSide::On,
            EdgeSideDto::Left => EdgeFollowSide::Left,
            EdgeSideDto::Right => EdgeFollowSide::Right,
            EdgeSideDto::Outside => EdgeFollowSide::Outside,
            EdgeSideDto::Inside => EdgeFollowSide::Inside,
        };
        Self { radial: d.radial, depth: d.depth, side, keep: d.keep }
    }
}

/// Whether any operation of the file states an edge-follow record.
pub(super) fn holds_edge_follow(entities: &[EntityDto]) -> bool {
    entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| matches!(&op.params, ParamsDto::Trace { edge: Some(_), .. }))
}

/// The newest version a file can carry over `geometry`: the floor-stock
/// and WCS-from-pivot steps, #6132's document work-offset step, then the
/// edge-follow step above them (`NEWEST_PROJECT_VERSION`; kept out of
/// `file.rs` by the 400-line law).
pub(super) const fn newest_above(geometry: u32) -> u32 {
    let floor = super::floor_stock_version::newest_above(geometry);
    let doc = super::wcs_pick::DOC_WORK_OFFSET_PROJECT_VERSION;
    let below = if doc > floor { doc } else { floor };
    if EDGE_FOLLOW_PROJECT_VERSION > below { EDGE_FOLLOW_PROJECT_VERSION } else { below }
}

/// Read a file of a conditional step at the current project shape. The
/// edge-follow step (v100) adds one Trace key to that shape, which the
/// DTOs read natively; such a file may also hold the records of the
/// other conditional steps, which the document work-offset (#6132) and
/// floor-stock readers then take.
pub(super) fn normalize_conditional_versions(file: &mut super::ProjectFile) {
    if file.version == EDGE_FOLLOW_PROJECT_VERSION && EDGE_FOLLOW_PROJECT_VERSION > super::PROJECT_VERSION {
        file.version = super::PROJECT_VERSION;
    }
    super::wcs_pick::normalize_conditional_versions(&mut file.version);
    super::floor_stock_version::normalize_conditional_versions(file);
}
