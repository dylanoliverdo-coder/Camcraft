//! Viewport drag and geometry-pick modes.
//! Provenance: our own view-state types, moved from state.rs.

/// Which viewport drag is live; ephemeral UI state, deliberately not
/// undoable (AGENTS.md). The shell's pointer layer owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragMode {
    Orbit,
    Pan,
    Zoom,
}

/// Where a Face/Edge viewport pick lands while the Boundary group is
/// collecting (M11.5): an include or exclude boundary, or the open
/// boundary - into the page's draft, committed by Apply like every
/// other draft field. `None` on [`super::State::boundary_pick`] is the plain
/// selection pick. Ephemeral view state, never a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryPick {
    /// A new include boundary: the first pick creates it, and the target
    /// becomes [`BoundaryPick::Extra`] of it (`boundary_draft::take_pick`).
    Include,
    /// A new exclude boundary, likewise.
    Exclude,
    /// The open boundary (created by the first pick if there is none).
    Open,
    /// An existing entry of `AreaControls::extra` (M11.5 UX re-pick).
    Extra(usize),
    /// Protected faces and edges for "Do not touch" (#2055).
    DoNotTouch,
}

/// What a viewport click selects. Transient view state - the mode
/// itself is not undoable; what the click does with it is (a pick in
/// Face/Edge mode queues `CommandKind::SetOperationGeometry`). The
/// same rule `wcs_ui.pick_anchor` follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeoPick {
    /// Whole entities: click raycasts to a facet and selects the model.
    Model,
    /// One planar face of a feature: click raycasts, then maps the facet
    /// to its feature face id.
    Face,
    /// One tangent-continuous edge chain: click finds the nearest visible
    /// feature edge in screen space (Alt narrows it to that single
    /// segment). Falls back to Face behavior when nothing is close.
    Edge,
    /// One feature corner (M13.4): the nearest visible vertex in screen
    /// space, depth-tested against the part. Nothing else falls through.
    Vertex,
}
