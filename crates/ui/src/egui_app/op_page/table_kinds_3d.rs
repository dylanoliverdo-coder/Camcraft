//! The groups of the 3D milling kinds on the operation page (flow slices 17
//! and 18), one static list each. Each control names the project-file
//! field that it edits and the label of the row that draws it.
//!
//! Provenance: our own page design; no vendor material.

use super::super::bodies;
use super::super::summary::kinds as summary;
use super::{Field, Group, GroupId, on, param};

/// The 3D Finish (flow slice 17): the pattern chooser (O15), the cusp
/// height in Passes and the chord tolerance in Accuracy and output; no Entry and exit group, so the start sits on
/// Geometry.
pub(super) static FINISH3D: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("climb", "Climb milling"),
            param("boundary_pass", "Boundary pass first"),
            param("boundary_feed", "Boundary feed"),
        ],
        summary: summary::tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), param("picks", "Start"), on(Field::Area, "Boundaries")],
        summary: summary::geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("clearance_z", "Clearance Z"),
            param("retract_z", "Hop below clearance"),
            param("top_z", "Top Z"),
            param("bottom_z", "Bottom Z"),
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("pattern", "Pattern"),
            param("direction_angle", "Direction angle"),
            param("stock_to_leave", "Stock to leave"),
            param("pass_start", "Pass starts at"),
            param("stepdown", "Stepdown"),
            param("stepover", "Stepover"),
            param("min_step", "Minimum step"),
            param("ramp", "Ramp between lines"),
            param("ramp_angle", "Ramp angle"),
            param("entry_ramp", "Ramp ring entries"),
            param("gap_link", "Gap link"),
            param("steep_stepover", "Steep stepover"),
            param("pencil_reference", "Reference ball"),
            param("waterlines", "Steep flanks"),
            param("fill_openings", "Fill openings"),
            param("holder_tilt", "Holder tilt"),
            param("tolerance", "Cusp height"),
        ],
        summary: summary::finish3d_passes,
        rows: bodies::passes,
    },
    Group {
        id: GroupId::Accuracy,
        controls: &[param("chord_tolerance", "Chord tolerance")],
        summary: summary::finish3d_accuracy,
        rows: bodies::accuracy,
    },
];

/// The 3D Pocket (flow slice 18b): the Pocket's groups over the model's
/// levels; the entry, the links and the start on Entry and exit.
pub(super) static POCKET3D: &[Group] = &[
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
        summary: summary::tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[on(Field::Source, "Source"), on(Field::Area, "Boundaries")],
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
        ],
        summary: summary::heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stepover", "Stepover"),
            param("stock_to_leave", "Stock to leave"),
            param("strategy", "Strategy"),
            param("optimal_load", "Optimal load (% of D)"),
            param("max_engagement", "Optimal load (% of D)"),
            param("method", "Method"),
            param("pass_start", "Pass starts at"),
            param("shell", "Offset shells"),
            param("rest_rough", "Rest roughing"),
            param("feed_opt", "Feed optimization"),
        ],
        summary: summary::pocket3d_passes,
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
        summary: summary::leads,
        rows: bodies::leads,
    },
];
