//! The edge-follow record of a Trace (#6509): the tool rides the picked
//! 3D model edges with a control point that is not its tip - a radius
//! from the tool axis and a height above the tip - on a stated side, and
//! may cut only a kept run of one picked edge. Absent, the Trace is the
//! planar trace it always was.
//!
//! Provenance: the control point of a form tool along an edge is general
//! machining practice (machine-tool handbooks); our own validate-early law
//! (AGENTS.md Prime Directive). No vendor material consulted.

use crate::operation::types::params::OpParams;

/// The longest control point radius or height (mm) a command takes.
pub const EDGE_FOLLOW_MAX_MM: f64 = 1000.0;

/// Which side of the picked edge the tool axis stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeFollowSide {
    /// On the edge itself.
    #[default]
    On,
    /// Left of an open chain, in its drawn direction.
    Left,
    /// Right of an open chain, in its drawn direction.
    Right,
    /// Outside a closed loop, seen from above.
    Outside,
    /// Inside a closed loop, seen from above.
    Inside,
}

impl EdgeFollowSide {
    /// The word the project file and MCP use.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Left => "left",
            Self::Right => "right",
            Self::Outside => "outside",
            Self::Inside => "inside",
        }
    }
}

/// The edge-follow record (mm). `keep` is the kept run of the one picked
/// edge: from the foot of its first point to the foot of its second, read
/// in plan view in the setup's frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeFollow {
    /// The control point's distance from the tool axis.
    pub radial: f64,
    /// The control point's height above the tool tip: the tip rides this
    /// far under the edge.
    pub depth: f64,
    pub side: EdgeFollowSide,
    pub keep: Option<[[f64; 2]; 2]>,
}

impl OpParams {
    /// The by-name refusal of an edge-follow record that cannot describe
    /// a cut. The commands ask it; a project file is not refused by it.
    #[must_use]
    pub fn edge_follow_refusal(&self) -> Option<String> {
        let OpParams::Trace { edge: Some(e), .. } = self else {
            return None;
        };
        if !(e.radial.is_finite() && (0.0..=EDGE_FOLLOW_MAX_MM).contains(&e.radial)) {
            return Some(format!(
                "Trace edge follow: the control point radius {} mm must be from 0 to {EDGE_FOLLOW_MAX_MM} mm",
                e.radial
            ));
        }
        if !(e.depth.is_finite() && e.depth.abs() <= EDGE_FOLLOW_MAX_MM) {
            return Some(format!(
                "Trace edge follow: the control point height {} mm must be a finite number within {EDGE_FOLLOW_MAX_MM} mm",
                e.depth
            ));
        }
        if e.radial > 0.0 && e.side == EdgeFollowSide::On {
            return Some(
                "Trace edge follow: a control point radius over 0 needs a side - left or right of an open edge, outside or inside of a closed loop".into(),
            );
        }
        if let Some(k) = e.keep {
            if !k.iter().flatten().all(|v| v.is_finite()) {
                return Some("Trace edge follow: the kept run's points must be finite".into());
            }
            if (k[0][0] - k[1][0]).hypot(k[0][1] - k[1][1]) <= 1e-3 {
                return Some("Trace edge follow: the kept run needs two points apart".into());
            }
        }
        None
    }
}
