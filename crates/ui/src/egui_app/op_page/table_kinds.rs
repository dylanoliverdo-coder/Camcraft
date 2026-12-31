//! The groups of the kinds on the operation page after the Contour pilot
//! (flow slices 13 to 15), one static list each. Each control names the
//! project-file field that it edits and the label of the row that draws it.
//!
//! Provenance: our own page design; no vendor material.

use super::super::{bodies, summary};
use super::{Field, Group, GroupId, on, param};

/// The Face (flow slice 13, Face proposal 2): no lead and no accuracy rows;
/// its start and exit sit on Geometry.
pub(super) static FACE: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
        ],
        summary: summary::face_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::face_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance Z"),
            param("cut_z", "Cut Z"),
            param("floor_stock", "Floor stock"),
            param("top_z", "Top Z (first cut level)"),
            param("stepdown", "Stepdown"),
            param("equal_steps", "Equal depth steps"),
            param("picks.equal_steps", "Equal depth steps"),
        ],
        summary: summary::face_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stepover", "Stepover (Y spacing)"),
            param("blend_turns", "Arc turns at row ends"),
            param("blend_radius", "Arc radius"),
            param("holes", "Holes"),
        ],
        summary: summary::face_passes,
        rows: bodies::passes,
    },
];

/// The 2D Pocket (flow slice 14): the entry, the links and the start and
/// exit (not taken: the planner places them) on Entry and exit.
pub(super) static POCKET: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
        ],
        summary: summary::pocket_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), on(Field::Area, "Boundaries")],
        summary: summary::pocket_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance Z"),
            param("retract_z", "Hop below clearance"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("stepdown", "Stepdown"),
            param("floor_stock", "Floor stock"),
        ],
        summary: summary::pocket_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stepover", "Stepover"),
            param("stock_to_leave", "Stock to leave"),
            param("blend_turns", "Arc turns at corners and links"),
            param("blend_radius", "Arc turns at corners and links"),
            param("corner_relief", "Corner relief"),
            param("strategy", "Strategy"),
            param("optimal_load", "Optimal load (% of D)"),
            param("max_engagement", "Optimal load (% of D)"),
            param("pass_start", "Pass starts at"),
            param("rest", "Rest machining"),
        ],
        summary: summary::pocket_passes,
        rows: bodies::passes,
    },
    Group {
        id: GroupId::Leads,
        controls: &[
            param("entry", "Type"),
            param("helix_radius", "Helix radius"),
            param("links", "Linking"),
            param("links.pass", "Between passes"),
            param("links.level", "Between levels"),
            param("links.ramp_angle", "Max ramp angle"),
            param("picks", "Start"),
        ],
        summary: summary::pocket_leads,
        rows: bodies::leads,
    },
];

/// The Drill (flow slice 15): no Entry and exit group, so its first and
/// last hole sit on Geometry; Passes holds the cycle.
pub(super) static DRILL: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Feed"),
        ],
        summary: summary::drill_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("holes", "Holes"),
            param("cross", "Holes"),
            param("picks", "Start"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::drill_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("clearance_z", "Clearance Z"),
            param("top_z", "R plane (feed starts here)"),
            param("retract_z", "Hop below clearance"),
            param("bottom_z", "Override the hole floors"),
            param("break_through", "Break-through"),
            param("break_through_from", "Break-through from"),
        ],
        summary: summary::drill_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[param("cycle", "Cycle"), param("peck", "Peck depth"), param("deep_peck", "Deep-hole pecking"), param("dwell", "Dwell at bottom")],
        summary: summary::drill_passes,
        rows: bodies::passes,
    },
];

/// The 2D Adaptive (flow slice 16): the Pocket's groups; it steps by its
/// load, and its method (spiral or trochoidal) is a pass choice.
pub(super) static ADAPTIVE: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
            param("return_feed", "Return feed"),
            param("troch.return_feed", "Return feed"),
        ],
        summary: summary::adaptive_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), on(Field::Area, "Boundaries")],
        summary: summary::adaptive_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance Z"),
            param("retract_z", "Hop below clearance"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("stepdown", "Stepdown"),
        ],
        summary: summary::adaptive_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("method", "Method"),
            param("stepover", "Optimal load (% of D)"),
            param("optimal_load", "Optimal load (% of D)"),
            param("pass_start", "Pass starts at"),
            param("stock_to_leave", "Stock to leave"),
            param("blend_turns", "Arc turns at corners"),
            param("blend_radius", "Arc turns at corners"),
            param("corner_relief", "Corner relief"),
            param("troch", "Max engagement"),
            param("max_engagement", "Max engagement"),
            param("loop_width", "Loop width"),
            param("return", "Return"),
            param("lift", "Microlift height"),
            param("rest", "Rest machining"),
        ],
        summary: summary::adaptive_passes,
        rows: bodies::passes,
    },
    Group {
        id: GroupId::Leads,
        controls: &[
            param("entry", "Type"),
            param("helix_radius", "Helix radius"),
            param("links", "Linking"),
            param("links.pass", "Between passes"),
            param("links.level", "Between levels"),
            param("links.ramp_angle", "Max ramp angle"),
            param("picks", "Start"),
        ],
        summary: summary::adaptive_leads,
        rows: bodies::leads,
    },
];
