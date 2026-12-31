//! The operation page as data (flow slice 11): which groups a technology
//! has, in which order, and for each kind the groups of its page with their
//! controls, their summary and their rows. The page, the summaries, the
//! field marks and the footer read this table; none of them matches a kind.
//!
//! A group set belongs to a technology (flow v2, 3.4): its names and its
//! order never change inside it. A kind leaves out a group that it does not
//! have; it never renames or moves one.
//!
//! Each control names the field of the draft that it edits (flow v2, 10.1),
//! so a changed field has one row on the page and one name on the screen.
//!
//! Provenance: our own page design; no vendor material.

use egui::Ui;

use camcraft_app::operation::OpType;
use camcraft_app::schema::Operation;

use crate::state::State;

use super::super::op_tabs::{SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::super::theme::Tokens;
use super::{bodies, summary};

/// A group of the operation page. One name has one meaning on every page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupId {
    Tool,
    Geometry,
    Heights,
    Passes,
    Leads,
    Accuracy,
}

impl GroupId {
    /// The title in the group's header.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            GroupId::Tool => "Tool",
            GroupId::Geometry => "Geometry",
            GroupId::Heights => "Heights",
            GroupId::Passes => "Passes",
            // O8 (provisional): the group holds the entry, the leads, the start
            // and the exit; fallback "Lead in / Lead out".
            GroupId::Leads => "Entry and exit",
            GroupId::Accuracy => "Accuracy and output",
        }
    }

    /// The accessible name of the header. The Tool row has the same word as
    /// its group, so that group says what it is.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            GroupId::Tool => "Tool group",
            _ => self.title(),
        }
    }

    /// The section of the tab pages with the same rows (`State::op_tab`, and
    /// the guards in `params_page`), while those pages exist (slice 18).
    pub(crate) const fn section(self) -> usize {
        match self {
            GroupId::Tool => SEC_FEEDS,
            GroupId::Geometry => SEC_GEO,
            GroupId::Heights => SEC_HEIGHTS,
            GroupId::Passes => SEC_PASSES,
            GroupId::Leads => SEC_LEADS,
            GroupId::Accuracy => SEC_ACCURACY,
        }
    }
}

/// The group set of milling, 2D and 3D. The sets of the other technologies
/// (turning, wire, sheet, probing, the tilted tool axis) come here with
/// their first page.
pub(crate) const MILLING: &[GroupId] =
    &[GroupId::Tool, GroupId::Geometry, GroupId::Heights, GroupId::Passes, GroupId::Leads, GroupId::Accuracy];

/// The field of the draft that a control edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    /// The tool of the operation.
    Tool,
    /// The coolant of the operation.
    Coolant,
    /// The spindle speed that only this operation has.
    Spindle,
    /// What the operation cuts: the source and the picks.
    Source,
    /// The Boundary group (`AreaControls`).
    Area,
    /// A parameter, by the name that the project file and MCP give it. A
    /// dotted path names a part of one; the longest path that fits wins.
    Param(&'static str),
}

/// One control: its field and the label of its row.
pub(crate) struct Control {
    pub field: Field,
    pub label: &'static str,
}

const fn param(path: &'static str, label: &'static str) -> Control {
    Control { field: Field::Param(path), label }
}

const fn on(field: Field, label: &'static str) -> Control {
    Control { field, label }
}

/// What a group's rows are drawn from.
pub(super) struct Rows<'a> {
    pub target: &'a str,
    pub live: Option<&'a Operation>,
    pub setup: Option<&'a str>,
    pub pal: &'a Tokens,
}

/// One group of a kind's page.
pub(crate) struct Group {
    pub id: GroupId,
    pub controls: &'static [Control],
    /// The one line of the folded group, from the draft.
    pub summary: fn(&State) -> String,
    pub(super) rows: fn(&mut Ui, &mut State, &Rows<'_>),
}

/// The page of one kind: the set of its technology and its groups.
pub(crate) struct Page {
    pub kind: OpType,
    pub set: &'static [GroupId],
    pub groups: &'static [Group],
}

/// The kinds that are on the new page. A kind that is not here keeps its tab
/// page until its slice (13 to 18).
pub(crate) static PAGES: &[Page] = &[
    Page { kind: OpType::Contour, set: MILLING, groups: CONTOUR },
    Page { kind: OpType::Face, set: MILLING, groups: kinds::FACE },
    Page { kind: OpType::Pocket, set: MILLING, groups: kinds::POCKET },
    Page { kind: OpType::Drill, set: MILLING, groups: kinds::DRILL },
    Page { kind: OpType::Adaptive2D, set: MILLING, groups: kinds::ADAPTIVE },
    Page { kind: OpType::Finish3D, set: MILLING, groups: kinds3d::FINISH3D },
    Page { kind: OpType::Slot, set: MILLING, groups: features::SLOT },
    Page { kind: OpType::Circular, set: MILLING, groups: features::CIRCULAR },
    Page { kind: OpType::Bore, set: MILLING, groups: features::BORE },
    Page { kind: OpType::Thread, set: MILLING, groups: features::THREAD },
    Page { kind: OpType::Pocket3D, set: MILLING, groups: kinds3d::POCKET3D },
    Page { kind: OpType::Chamfer2D, set: MILLING, groups: marks::CHAMFER },
    Page { kind: OpType::Deburr, set: MILLING, groups: marks::DEBURR },
    Page { kind: OpType::Trace, set: MILLING, groups: marks::TRACE },
    Page { kind: OpType::Engrave, set: MILLING, groups: marks::ENGRAVE },
    Page { kind: OpType::VCarve, set: MILLING, groups: marks::VCARVE },
    Page { kind: OpType::Offset2D, set: MILLING, groups: features::OFFSET },
    Page { kind: OpType::TrochoidalSlot, set: MILLING, groups: features::TROCHOID },
    Page { kind: OpType::SlotUndercut, set: MILLING, groups: features::UNDERCUT },
];

// The groups of the kinds after the Contour (the 400-line law).
#[path = "table_kinds.rs"]
mod kinds;
#[path = "table_kinds_3d.rs"]
mod kinds3d;
#[path = "table_kinds_features.rs"]
mod features;
#[path = "table_kinds_marks.rs"]
mod marks;

static CONTOUR: &[Group] = &[
    Group {
        id: GroupId::Tool,
        controls: &[
            on(Field::Tool, "Tool"),
            on(Field::Coolant, "Coolant"),
            on(Field::Spindle, "Operation spindle speed"),
            param("feed", "Feed"),
            param("plunge_feed", "Plunge feed"),
            param("finish_feed", "Override finish feed"),
        ],
        summary: summary::contour_tool,
        rows: bodies::tool,
    },
    Group {
        id: GroupId::Geometry,
        controls: &[
            on(Field::Source, "Source"),
            param("side", "Side"),
            param("climb", "Climb milling"),
            param("chain_overrides", "Per-chain overrides"),
            on(Field::Area, "Boundaries"),
        ],
        summary: summary::contour_geometry,
        rows: bodies::geometry,
    },
    Group {
        id: GroupId::Heights,
        controls: &[
            param("tilt", "Tilted plane (3+2)"),
            param("clearance_z", "Clearance"),
            param("retract_z", "Retract"),
            param("top_z", "Top"),
            param("bottom_z", "Bottom"),
            param("stepdown", "Stepdown"),
            param("floor_stock", "Floor stock"),
        ],
        summary: summary::contour_heights,
        rows: bodies::heights,
    },
    Group {
        id: GroupId::Passes,
        controls: &[
            param("stock_to_leave", "Stock to leave"),
            param("blend_turns", "Arc turns at corners"),
            param("blend_radius", "Arc turns at corners"),
            param("finish", "Finish in this operation"),
            param("tab_count", "Tab count"),
            param("tab_width", "Tab width"),
            param("tab_height", "Tab height"),
            param("picks.tabs", "Tab count"),
        ],
        summary: summary::contour_passes,
        rows: bodies::passes,
    },
    Group {
        id: GroupId::Leads,
        controls: &[
            param("lead", "Lead in/out"),
            param("entry", "Type"),
            param("helix_radius", "Helix radius"),
            param("level_link", "Between levels"),
            param("ramp_angle", "Max ramp angle"),
            param("links", "Linking"),
            param("links.pass", "Between passes"),
            param("links.level", "Between levels"),
            param("links.ramp_angle", "Max ramp angle"),
            param("picks", "Lead in/out"),
        ],
        summary: summary::contour_leads,
        rows: bodies::leads,
    },
    Group {
        id: GroupId::Accuracy,
        controls: &[param("tolerance", "Tolerance"), param("links.approach.compensation", "Compensation")],
        summary: summary::contour_accuracy,
        rows: bodies::accuracy,
    },
];

/// The page of `kind`, `None` while it is on the tab page.
#[must_use]
pub(crate) fn page_of(kind: OpType) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.kind == kind)
}

impl Page {
    /// The groups in the order of the technology's set, whatever the order of
    /// the kind's own list.
    pub(crate) fn in_order(&self) -> impl Iterator<Item = &'static Group> {
        let groups: &'static [Group] = self.groups;
        self.set.iter().filter_map(move |id| groups.iter().find(|g| g.id == *id))
    }

    /// The group with the rows of the section `sec`.
    pub(crate) fn group(&self, sec: usize) -> Option<&'static Group> {
        let groups: &'static [Group] = self.groups;
        groups.iter().find(|g| g.id.section() == sec)
    }

    /// The control of a changed field, and its group. For a parameter it is
    /// the control with the longest path that holds `field`'s.
    pub(crate) fn control(&self, field: ChangedField<'_>) -> Option<(&'static Group, &'static Control)> {
        let groups: &'static [Group] = self.groups;
        let mut all = groups.iter().flat_map(|g| g.controls.iter().map(move |c| (g, c)));
        match field {
            ChangedField::Own(own) => all.find(|(_, c)| c.field == own),
            ChangedField::Param(path) => all
                .filter_map(|(g, c)| match c.field {
                    Field::Param(p) if holds(p, path) => Some((p.len(), g, c)),
                    _ => None,
                })
                .max_by_key(|(len, _, _)| *len)
                .map(|(_, g, c)| (g, c)),
        }
    }
}

/// A field of the draft that differs from the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChangedField<'a> {
    /// A field that is no parameter.
    Own(Field),
    /// The dotted path of a parameter.
    Param(&'a str),
}

/// `path` is `of` or a part of it.
fn holds(of: &str, path: &str) -> bool {
    path.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The section and the header name of each group of `kind`, in order.
#[cfg(test)]
pub(crate) fn names_of(kind: OpType) -> Vec<(usize, GroupId)> {
    page_of(kind).map_or_else(Vec::new, |p| p.in_order().map(|g| (g.id.section(), g.id)).collect())
}

/// The summary of the group `sec` of the edited operation; empty for a kind
/// without a page here, or without that group.
#[cfg(test)]
#[must_use]
pub(crate) fn summary_of(state: &State, sec: usize) -> String {
    page_of(state.op_ui.params.kind()).and_then(|p| p.group(sec)).map_or_else(String::new, |g| (g.summary)(state))
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
