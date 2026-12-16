//! The edge-follow Trace's door into generation (#6509): the picked 3D
//! chains and the operation's record become the motion kernel's
//! `edge_trace` parameters, with the refusals of what this slice does
//! not take yet named.
//!
//! Provenance: our own glue over `machining2d::edge_trace`; no vendor
//! material consulted.

use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{self, EdgeKeep, EdgeSide, EdgeTraceParams, GenError, Links};

use crate::operation::heights::ResolvedHeights;
use crate::operation::material::req_z;
use crate::operation::{EdgeFollow, EdgeFollowSide};

/// The Trace's own numbers the edge follow reads.
pub(super) struct TraceNumbers {
    pub stepdown: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
}

/// What this slice does not take beside an edge follow, refused by name
/// before any chain is read.
pub(super) fn refusal(tilted: bool, sketch: bool, picks: bool, avoid: bool) -> Option<&'static str> {
    if tilted {
        return Some("Trace edge follow does not take a 3+2 tilt yet - clear the tilt or the edge follow");
    }
    if sketch {
        return Some("Trace edge follow rides picked model edges, not a sketch - pick model edges or clear the edge follow");
    }
    if picks {
        return Some("Trace edge follow does not take a start or exit point yet - use the kept run, or clear the point");
    }
    if avoid {
        return Some("Trace edge follow does not plan round 'Do not touch' items yet - clear them or the edge follow");
    }
    None
}

/// Plan the edge follow over `chains` (the generator's frame).
pub(super) fn plan(chains: &[Vec<Point3>], e: &EdgeFollow, hl: &ResolvedHeights, lk: &Links, n: &TraceNumbers) -> Result<Toolpath, GenError> {
    let side = match e.side {
        EdgeFollowSide::On => EdgeSide::On,
        EdgeFollowSide::Left => EdgeSide::Left,
        EdgeFollowSide::Right => EdgeSide::Right,
        EdgeFollowSide::Outside => EdgeSide::Outside,
        EdgeFollowSide::Inside => EdgeSide::Inside,
    };
    let keep = e.keep.map(|k| EdgeKeep { from: Point2 { x: k[0][0], y: k[0][1] }, to: Point2 { x: k[1][0], y: k[1][1] } });
    let p = EdgeTraceParams {
        clearance_z: hl.clearance,
        retract_z: hl.retract,
        top_z: req_z(hl.top, "Top of Part Z")?,
        plunge_height: lk.approach.plunge_height.max(0.0),
        floor_z: req_z(hl.bottom, "Bottom of Part Z")?,
        radial: e.radial,
        depth: e.depth,
        side,
        stepdown: n.stepdown,
        feed: n.feed,
        plunge_feed: n.plunge_feed,
        climb: n.climb,
    };
    machining2d::edge_trace(chains, keep, &p)
}
