//! The 2D Pocket's rest machining group as a typed edit (#5857). An edit
//! names what it does to each field, so it does not depend on what the
//! project file writes or skips:
//!
//! - an omitted field keeps its value;
//! - a stated value sets it, a default included;
//! - a cleared field goes back to its default ([`seed`]);
//! - [`RestEdit::Off`] turns the group off; [`RestEdit::On`] on a group
//!   that is off starts from [`seed`], as the page's switch does.
//!
//! The page (switch) and MCP (`params.rest`) both apply their input
//! here, and the result goes to `EditOperationParams`, whose door checks
//! the values (`RestParams::validate_alone`).
//!
//! Provenance: our own edit model over this project's `RestParams`.

use crate::machining2d::{RestParams, RestSource};

/// The accepted field names of the group, in order, with the default
/// that a cleared field takes. Discovery lists these; the editor accepts
/// exactly these.
pub const FIELDS: [(&str, &str); 5] = [
    ("source", "entered_tool"),
    ("previous_tool_diameter", "twice this operation's tool diameter, at least 1 mm (12 mm when no tool is known)"),
    ("previous_corner_radius", "0"),
    ("previous_stock_to_leave", "0"),
    ("allowance", "0"),
];

/// What an edit does to one field.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Field<T> {
    /// Omitted: the field keeps its value.
    #[default]
    Keep,
    /// A stated value.
    Set(T),
    /// Cleared: the field takes its default.
    Reset,
}

impl<T: Copy> Field<T> {
    fn on(self, now: T, default: T) -> T {
        match self {
            Field::Keep => now,
            Field::Set(v) => v,
            Field::Reset => default,
        }
    }
}

/// One edit for each field of the group.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RestFields {
    pub source: Field<RestSource>,
    pub previous_tool_diameter: Field<f64>,
    pub previous_corner_radius: Field<f64>,
    pub previous_stock_to_leave: Field<f64>,
    pub allowance: Field<f64>,
}

/// An edit of the whole group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RestEdit {
    /// Rest machining off.
    Off,
    /// Rest machining on, with these field edits.
    On(RestFields),
}

impl RestEdit {
    /// The page's switch turned on: every field kept, or seeded.
    #[must_use]
    pub fn arm() -> Self {
        RestEdit::On(RestFields::default())
    }

    /// The group after this edit. `tool_diameter` is the operation's
    /// tool (mm), which seeds the previous tool.
    #[must_use]
    pub fn apply(&self, now: Option<RestParams>, tool_diameter: Option<f64>) -> Option<RestParams> {
        let RestEdit::On(f) = self else {
            return None;
        };
        let d = seed(tool_diameter);
        let n = now.unwrap_or(d);
        Some(RestParams {
            source: f.source.on(n.source, d.source),
            previous_tool_diameter: f.previous_tool_diameter.on(n.previous_tool_diameter, d.previous_tool_diameter),
            previous_corner_radius: f.previous_corner_radius.on(n.previous_corner_radius, d.previous_corner_radius),
            previous_stock_to_leave: f.previous_stock_to_leave.on(n.previous_stock_to_leave, d.previous_stock_to_leave),
            allowance: f.allowance.on(n.allowance, d.allowance),
        })
    }
}

/// The defaults of the group (#1815): the entered tool, a previous tool
/// twice this tool's diameter (at least 1 mm; 12 mm when no tool is
/// known), and zeros.
#[must_use]
pub fn seed(tool_diameter: Option<f64>) -> RestParams {
    let previous_tool_diameter = match tool_diameter {
        Some(d) if d.is_finite() && d > 0.0 => (d * 2.0).max(1.0),
        _ => 12.0,
    };
    RestParams {
        source: RestSource::EnteredTool,
        previous_tool_diameter,
        previous_corner_radius: 0.0,
        previous_stock_to_leave: 0.0,
        allowance: 0.0,
    }
}
