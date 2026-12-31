//! The groups of the marking kinds on the operation page (flow slice 18b):
//! 2D Chamfer, Deburr, Trace, Engrave and V-Carve, one static list each.
//! None has an Entry and exit group, so each start sits on Geometry. Each
//! control names the project-file field that it edits and the label of the
//! row that draws it.
//!
//! Provenance: our own page design; no vendor material.

use super::super::bodies;
use super::super::summary::kinds as summary;
use super::{Control, Field, Group, GroupId, on, param};

/// The Tool group of a kind with a feed, a plunge feed and a direction.
const TOOL: &[Control] = &[
    on(Field::Tool, "Tool"),
    on(Field::Coolant, "Coolant"),
    on(Field::Spindle, "Operation spindle speed"),
    param("feed", "Feed"),
    param("plunge_feed", "Plunge feed"),
    param("climb", "Climb milling"),
];

/// The Tool group of a kind that follows its edge either way (no direction).
const TOOL_NO_DIRECTION: &[Control] = &[
    on(Field::Tool, "Tool"),
    on(Field::Coolant, "Coolant"),
    on(Field::Spindle, "Operation spindle speed"),
    param("feed", "Feed"),
    param("plunge_feed", "Plunge feed"),
];

/// The Heights of the chain-following kinds (Trace, Engrave, V-Carve).
const LADDER: &[Control] = &[
    param("tilt", "Tilted plane (3+2)"),
    param("clearance_z", "Clearance Z"),
    param("top_z", "Top Z"),
    param("bottom_z", "Bottom Z"),
    param("retract_z", "Hop below clearance"),
    param("stepdown", "Stepdown"),
    param("picks.equal_steps", "Equal depth steps"),
    param("equal_steps", "Equal depth steps"),
];

/// The 2D Chamfer: the width, the angle, the side and the tolerance on
/// Geometry; the depth follows from them, so it has no Passes.
pub(super) static CHAMFER: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("width", "Chamfer width"),
            param("angle_deg", "Chamfer angle"),
            param("minimum_cone_radius", "Tip offset"),
            param("side", "Side"),
            param("tolerance", "Tolerance"),
            param("picks", "Start"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance Z"),
            param("top_z", "Top Z"),
            param("retract_z", "Hop below clearance"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
];

/// The Deburr: the break, the edge filters and what an unreachable edge
/// does on Geometry; the window that the tip rides in on Heights.
pub(super) static DEBURR: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL_NO_DIRECTION, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("width", "Break width"),
            param("sizing", "Break mode"),
            param("sizing.depth", "Break depth"),
            param("sizing.profile", "Break profile"),
            param("sizing.passes", "Number of passes"),
            // The file writes the break flat.
            param("break_mode", "Break mode"),
            param("break_depth", "Break depth"),
            param("break_profile", "Break profile"),
            param("passes", "Number of passes"),
            param("min_edge_angle_deg", "Minimum edge angle"),
            param("exclude_holes", "Skip round holes"),
            param("hole_min_diameter", "Minimum diameter"),
            param("hole_max_diameter", "Maximum diameter"),
            param("exclude_edges", "Excluded edges"),
            param("unreachable", "Unreachable edges"),
            param("picks", "Start"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[param("clearance_z", "Clearance Z"), param("top_z", "Window Top Z"), param("bottom_z", "Window Bottom Z")],
        summary: summary::heights,
        rows: bodies::heights,
    },
];

/// The Trace: the chain it follows, and the 3D edge follow, on Geometry.
pub(super) static TRACE: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("edge", "Edge follow (3D)"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group { id: GroupId::Heights, controls: LADDER, summary: summary::heights, rows: bodies::heights },
];

/// The Engrave: the Trace's rows; its text rows sit on Geometry.
pub(super) static ENGRAVE: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group { id: GroupId::Heights, controls: LADDER, summary: summary::heights, rows: bodies::heights },
];

/// The V-Carve: the outlines on Geometry, the floor clearing in Passes.
pub(super) static VCARVE: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL_NO_DIRECTION, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group { id: GroupId::Heights, controls: LADDER, summary: summary::heights, rows: bodies::heights },
    Group {
        id: GroupId::Passes,
        controls: &[param("flat_clear", "Flat clearing"), param("flat_stepover", "Floor stepover")],
        summary: summary::vcarve_passes,
        rows: bodies::passes,
    },
];
