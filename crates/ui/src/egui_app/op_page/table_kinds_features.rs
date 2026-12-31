//! The groups of the 2D feature kinds on the operation page (flow slice
//! 18a): Slot, Circular, Bore and Thread, one static list each. Each control
//! names the project-file field that it edits and the label of the row that
//! draws it.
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

/// The Entry and exit group of a kind that enters by the shared entry rows.
const LEADS: &[Control] = &[
    param("entry", "Type"),
    param("helix_radius", "Helix radius"),
    param("links", "Linking"),
    param("links.pass", "Between passes"),
    param("links.level", "Between levels"),
    param("links.ramp_angle", "Max ramp angle"),
    param("picks", "Start"),
];

/// The Slot: its ends and width on Geometry, the ends where the pass starts
/// and stops on Entry and exit.
pub(super) static SLOT: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("a", "A X"),
            param("a.y", "A Y"),
            param("b", "B X"),
            param("b.y", "B Y"),
            param("width", "Slot width"),
            param("extend_start", "Extend past A"),
            param("extend_end", "Extend past B"),
            param("floor_radius", "Floor radius"),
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
            param("retract_z", "Hop below clearance"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("stepdown", "Stepdown"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stock_to_leave", "Stock to leave"),
            param("stepover", "Stepover"),
            param("blend_turns", "Arc turns at row ends"),
            param("blend_radius", "Arc turns at row ends"),
        ],
        summary: summary::slot_passes,
        rows: bodies::passes,
    },
    Group { id: GroupId::Leads, controls: LEADS, summary: summary::leads, rows: bodies::leads },
];

/// The Circular: its centre and radius on Geometry, typed or fitted to a
/// round pick.
pub(super) static CIRCULAR: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("center", "Center X"),
            param("center.y", "Center Y"),
            param("radius", "Radius"),
            param("vault", "Vault - dome floor"),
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
            param("retract_z", "Hop below clearance"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("stepdown", "Stepdown"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[param("pass_start", "Pass starts at"), param("stock_to_leave", "Stock to leave"), param("stepover", "Stepover")],
        summary: summary::circular_passes,
        rows: bodies::passes,
    },
    Group { id: GroupId::Leads, controls: LEADS, summary: summary::leads, rows: bodies::leads },
];

/// The Bore: the hole list on Geometry, the feed height (R plane) and the
/// hole floors in Heights, the strategy in Passes.
pub(super) static BORE: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("holes", "Holes"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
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
            param("stepdown", "Stepdown"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("strategy", "Strategy"),
            param("helical", "Strategy"),
            param("spring_pass", "Spring pass"),
            param("pass_start", "Pass starts at"),
            param("stock_to_leave", "Stock to leave"),
            param("tolerance", "Tolerance"),
        ],
        summary: summary::bore_passes,
        rows: bodies::passes,
    },
    Group {
        id: GroupId::Leads,
        controls: &[
            param("entry", "Type"),
            param("links", "Linking"),
            param("links.pass", "Between passes"),
            param("links.level", "Between levels"),
            param("links.ramp_angle", "Max ramp angle"),
            param("picks", "Start"),
        ],
        summary: summary::leads,
        rows: bodies::leads,
    },
];

/// The Thread: the hole or boss list on Geometry, the pitch and the passes
/// in Passes, the spindle and the cutter's hand in Tool. No Entry and exit
/// group: the start sits on Geometry.
pub(super) static THREAD: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
            param("passes.spindle_reverse", "Spindle"),
            param("passes.cutter_left", "Left-hand-cut thread mill"),
            param("spindle_reverse", "Spindle"),
            param("cutter_left_hand", "Left-hand-cut thread mill"),
        ],
        summary: summary::tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("holes", "Holes"),
            param("external", "External thread (on a boss)"),
            param("picks", "Start"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::geometry,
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
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("pitch", "Thread pitch"),
            param("hand", "Hand"),
            param("infeed", "Radial infeed per pass"),
            param("passes", "Pass depths"),
            param("passes.starts", "Starts"),
            param("passes.finish", "Finishing pass depth"),
            param("passes.spring", "Spring passes"),
            param("passes.allowance", "Depth allowance"),
            // The file writes the passes flat.
            param("pass_schedule", "Pass depths"),
            param("thread_starts", "Starts"),
            param("finish_depth", "Finishing pass depth"),
            param("spring_passes", "Spring passes"),
            param("depth_allowance", "Depth allowance"),
            // No row yet: a picked insert sets the pitch.
            param("insert", "Thread pitch"),
        ],
        summary: summary::thread_passes,
        rows: bodies::passes,
    },
];

/// The 2D Offset (flow slice 18c): the 2D Adaptive's groups, stepping by
/// its stepover.
pub(super) static OFFSET: &[Group] = &[
    Group { id: GroupId::Tool, controls: TOOL, summary: summary::tool, rows: bodies::tool },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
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
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stepover", "Stepover"),
            param("pass_start", "Pass starts at"),
            param("stock_to_leave", "Stock to leave"),
            param("blend_turns", "Arc turns at corners"),
            param("blend_radius", "Arc turns at corners"),
            param("corner_relief", "Corner relief"),
        ],
        summary: summary::offset_passes,
        rows: bodies::passes,
    },
    Group { id: GroupId::Leads, controls: LEADS, summary: summary::leads, rows: bodies::leads },
];

/// The Trochoidal slot (flow slice 18c): the slot's ends and the loop band
/// on Geometry, the loops in Passes, the end where it starts on Entry and
/// exit.
pub(super) static TROCHOID: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Cutting feed"),
            param("return_feed", "Return feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
        ],
        summary: summary::tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("a", "A X"),
            param("a.y", "A Y"),
            param("b", "B X"),
            param("b.y", "B Y"),
            param("width", "Slot width"),
            param("loop_width", "Loop width"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("clearance_z", "Clearance Z"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("retract_z", "Hop below clearance"),
            param("stepdown", "Stepdown"),
            param("picks.equal_steps", "Equal depth steps"),
            param("equal_steps", "Equal depth steps"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stock_to_leave", "Stock to leave"),
            param("step", "Forward step"),
            param("max_engagement", "Max engagement"),
            param("ret", "Return"),
            param("return", "Return"),
            param("lift", "Microlift height"),
            param("smoothing", "Smoothing radius"),
        ],
        summary: summary::trochoid_passes,
        rows: bodies::passes,
    },
    Group { id: GroupId::Leads, controls: &[param("picks", "Start")], summary: summary::leads, rows: bodies::leads },
];

/// The Slot undercut (flow slice 18c): the slot's line, its bulge and the
/// undercut on Geometry, the widening step in Passes. No Entry and exit
/// group: the run-in is a Geometry value and the start sits there.
pub(super) static UNDERCUT: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Cutting feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
        ],
        summary: summary::tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("a", "A X"),
            param("a.y", "A Y"),
            param("b", "B X"),
            param("b.y", "B Y"),
            param("bulge", "Bulge"),
            param("width", "Undercut width"),
            param("run_in", "Entry run-in"),
            param("neck_slot", "Neck slot width"),
            param("picks", "Start"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("clearance_z", "Clearance Z"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
            param("retract_z", "Hop below clearance"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[param("stepover", "Stepover")],
        summary: summary::undercut_passes,
        rows: bodies::passes,
    },
];
