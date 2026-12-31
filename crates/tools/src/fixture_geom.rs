//! The coaxial stack the fixture laws read of a tool (#1444, #4773): the plain stack, raised over an undercut head's full height and widened to a sinker electrode's corners. Split from `undercut.rs` along that seam (#987 source budget); structure only.
//!
//! Provenance: the head shapes of [`crate::undercut`] and the electrode
//! outline of [`crate::electrode`]; the stack law is our own.

use crate::tools::{Tool, ToolGeom};
use crate::undercut::Undercut;

/// The tool's coaxial stack for the fixture laws: [`Tool::geom`], with
/// the flute band raised to the head's top. A lollipop's `flute_len` is
/// where the neck leaves the ball, but the ball goes on to its pole at
/// `2r`; the plain stack sweeps only the neck there and misses the
/// upper hemisphere. The raised band encloses the whole ball (and the
/// neck below the pole, which is narrower). The shank band shrinks by
/// the same amount, so the neck top and the holder stay where they
/// are; an accepted stack reaches at least the ball's pole. A sinker
/// electrode's flute and stem widen to its farthest corner (#4773).
/// Every other tool, and a refused head, reads [`Tool::geom`] unchanged.
#[must_use]
pub fn fixture_geom(tool: &Tool) -> ToolGeom {
    let g = tool.geom();
    // #4773: an electrode does not spin; its stack reaches its corners.
    if let Some(r) = crate::electrode::swept_radius(tool) {
        return ToolGeom { radius: g.radius.max(r), shank_radius: g.shank_radius.max(r), ..g };
    }
    let Some(u) = Undercut::of(tool) else { return g };
    let top = u.head_top();
    if top.partial_cmp(&g.flute_len) != Some(std::cmp::Ordering::Greater) {
        return g;
    }
    let neck_top = g.flute_len + g.shank_len;
    ToolGeom { flute_len: top, shank_len: (neck_top - top).max(0.0), ..g }
}
