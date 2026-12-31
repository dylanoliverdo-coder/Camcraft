//! One active viewport collector across setup, model and operation actions.
//! The collector that collects owns the viewport gestures (#5866): it
//! declares which ones it takes, and the click lock and the box select ask
//! it here instead of keeping their own lists of drafts.
//! Provenance: our own UI draft ownership rule (#4565 review, #5866).

use crate::pick_home::Home;
use crate::state::State;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Collector {
    Axis,
    Plane,
    Wcs,
    Points,
    Cylinder,
    Origin,
    Locate,
    ModelAlign,
    TiltFace,
    StartExit,
    HolePick,
    SheetTabs,
    Text,
    WireSync,
    WcsAnchor,
    WcsCircle,
    Boundary,
    Measure,
}

pub(crate) const ALL: [Collector; 18] = [
    Collector::Axis,
    Collector::Plane,
    Collector::Wcs,
    Collector::Points,
    Collector::Cylinder,
    Collector::Origin,
    Collector::Locate,
    Collector::ModelAlign,
    Collector::TiltFace,
    Collector::StartExit,
    Collector::HolePick,
    Collector::SheetTabs,
    Collector::Text,
    Collector::WireSync,
    Collector::WcsAnchor,
    Collector::WcsCircle,
    Collector::Boundary,
    Collector::Measure,
];

/// A left-button gesture in the viewport.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Gesture {
    /// A click: one pick.
    Click,
    /// A Ctrl/Shift drag that would draw the box select. The box only
    /// adds to the open operation's machining geometry (`box_pick`).
    BoxDrag,
}

impl Collector {
    /// Does this collector take viewport picks now? A paused or disarmed
    /// draft does not (a Start/Exit pick off its Leads tab is paused).
    fn collecting(self, state: &State) -> bool {
        match self {
            Collector::Axis => crate::axis_pick::collecting(state),
            Collector::Plane => crate::plane_pick::collecting(state),
            Collector::Wcs => crate::wcs_pick::collecting(state),
            Collector::Points => state.points_pick.is_some(),
            Collector::Cylinder => crate::cylinder_pick::collecting(state),
            Collector::Origin => crate::origin_pick::collecting(state),
            Collector::Locate => state.locate_pick.is_some(),
            Collector::ModelAlign => crate::model_align_pick::collecting(state),
            Collector::TiltFace => crate::tilt_face_pick::collecting(state),
            Collector::StartExit => crate::start_exit_pick::collecting(state),
            Collector::HolePick => crate::hole_pick::collecting(state),
            Collector::SheetTabs => crate::sheet_tab_pick::collecting(state),
            Collector::Text => state.text_pick_collecting(),
            Collector::WireSync => state.wire_sync.armed,
            Collector::WcsAnchor => state.wcs_ui.pick_anchor,
            Collector::WcsCircle => state.wcs_ui.pick_circle,
            Collector::Boundary => state.boundary_pick.is_some(),
            Collector::Measure => crate::measure_pick::collecting(state),
        }
    }

    /// Is it armed, on the open page or not (a paused draft is not)?
    pub(crate) fn armed(self, state: &State) -> bool {
        match self {
            Collector::Axis => state
                .axis_pick
                .as_ref()
                .is_some_and(|d| d.picking.is_some()),
            Collector::Plane => state.plane_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Wcs => state.wcs_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Points => state.points_pick.is_some(),
            Collector::Cylinder => state.cylinder_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Origin => state.origin_pick.as_ref().is_some_and(|d| d.picking),
            Collector::Locate => state.locate_pick.is_some(),
            Collector::ModelAlign => state.model_align.as_ref().is_some_and(|d| d.picking),
            Collector::TiltFace => state.tilt_face.as_ref().is_some_and(|d| d.picking),
            Collector::StartExit => state.op_ui.start_exit_pick.is_some(),
            Collector::HolePick => state.op_ui.picks.holes,
            Collector::SheetTabs => state.op_ui.picks.sheet_tabs,
            Collector::Text => state.text_pick_collecting(),
            Collector::WireSync => state.wire_sync.armed,
            Collector::WcsAnchor => state.wcs_ui.pick_anchor,
            Collector::WcsCircle => state.wcs_ui.pick_circle,
            Collector::Boundary => state.boundary_pick.is_some(),
            Collector::Measure => crate::measure_pick::collecting(state),
        }
    }

    /// Stop it, and keep what it picked for the page (#664).
    pub(crate) fn stop(self, state: &mut State) {
        match self {
            Collector::Axis => crate::axis_pick::disarm(state),
            Collector::Plane => crate::plane_pick::pause(state),
            Collector::Wcs => crate::wcs_pick::pause(state),
            Collector::Points => crate::points_pick::disarm(state),
            Collector::Cylinder => crate::cylinder_pick::pause(state),
            Collector::Origin => crate::origin_pick::pause(state),
            Collector::Locate => crate::locate_pick::disarm(state),
            Collector::ModelAlign => {
                if let Some(d) = &mut state.model_align {
                    d.picking = false;
                }
            }
            Collector::TiltFace => {
                if let Some(d) = &mut state.tilt_face {
                    d.picking = false;
                }
            }
            Collector::StartExit => crate::start_exit_pick::disarm(state),
            Collector::HolePick => crate::hole_pick::disarm(state),
            Collector::SheetTabs => crate::sheet_tab_pick::disarm(state),
            Collector::Text => {
                if let Some(d) = &mut state.sketch_ui.text {
                    d.picking = false;
                }
            }
            Collector::WireSync => crate::wire_sync_pick::disarm(state),
            Collector::WcsAnchor => state.wcs_ui.pick_anchor = false,
            Collector::WcsCircle => state.wcs_ui.pick_circle = false,
            Collector::Boundary => state.boundary_pick = None,
            Collector::Measure => crate::measure_pick::disarm(state),
        }
    }

    /// The group of the setup page that has its button.
    pub(crate) fn group(self) -> Option<crate::setup_groups::HomeGroup> {
        use crate::setup_groups::HomeGroup;
        match self {
            Collector::Axis | Collector::Plane | Collector::Wcs | Collector::Points | Collector::Cylinder | Collector::Origin | Collector::WcsAnchor | Collector::WcsCircle => Some(HomeGroup::WorkZero),
            Collector::Text => Some(HomeGroup::Stock),
            Collector::Locate => Some(HomeGroup::Workholding),
            Collector::ModelAlign | Collector::TiltFace | Collector::StartExit | Collector::HolePick | Collector::SheetTabs | Collector::WireSync | Collector::Boundary | Collector::Measure => None,
        }
    }

    /// Does the pick belong to a control on a page? Measure is a tool of the view:
    /// it writes nothing, and it goes along from page to page.
    pub(crate) fn of_a_page(self) -> bool {
        self != Collector::Measure
    }

    /// What it picks, for the line that says that it ended.
    pub(crate) fn noun(self) -> &'static str {
        match self {
            Collector::Axis => "an axis",
            Collector::Plane => "the plane",
            Collector::Wcs => "the origin and its axes",
            Collector::Points => "the three points",
            Collector::Cylinder => "the cylinder wall",
            Collector::Origin => "the origin point",
            Collector::Locate => "the locating faces",
            Collector::ModelAlign => "the face to align",
            Collector::TiltFace => "the tilted plane",
            Collector::StartExit => "the start or exit point",
            Collector::HolePick => "holes",
            Collector::SheetTabs => "tabs",
            Collector::Text => "the text position",
            Collector::WireSync => "the sync points",
            Collector::WcsAnchor | Collector::WcsCircle => "the work zero",
            Collector::Boundary => "a boundary",
            Collector::Measure => "Measure",
        }
    }

    /// Arm it as its button does: a new pick has to say how, and is then in
    /// the walk of `tests::armed_picks`.
    #[cfg(test)]
    pub(crate) fn arm_as_its_button(self, state: &mut State) {
        match self {
            Collector::Axis => {
                crate::axis_pick::arm(state, "Setup1", camcraft_app::pick::InPlaneAxis::X)
            }
            Collector::Plane => crate::plane_pick::arm(state, "Setup1"),
            Collector::Wcs => crate::wcs_pick::arm(state, "Setup1"),
            Collector::Points => crate::points_pick::arm(state, "Setup1"),
            Collector::Cylinder => crate::cylinder_pick::arm(state, "Setup1"),
            Collector::Origin => crate::origin_pick::arm(state, "Setup1"),
            Collector::Locate => crate::locate_pick::arm(state, "vise", Some("Block")),
            Collector::ModelAlign => crate::model_align_pick::arm(state, "Block"),
            Collector::TiltFace => crate::tilt_face_pick::arm(state),
            Collector::StartExit => {
                crate::start_exit_pick::arm(state, crate::start_exit_pick::StartExitRole::Start)
            }
            Collector::HolePick => crate::hole_pick::arm(state),
            Collector::SheetTabs => crate::sheet_tab_pick::arm(state),
            Collector::Text => {
                activate(state, self);
                state.start_text_profile();
                state.sketch_ui.text.as_mut().expect("text draft").picking = true;
            }
            Collector::WireSync => crate::wire_sync_pick::arm(state),
            Collector::WcsAnchor => crate::wcs_circle_pick::arm_anchor(state),
            Collector::WcsCircle => crate::wcs_circle_pick::arm_circle(state),
            Collector::Boundary => arm_boundary(state, crate::state::BoundaryPick::Include),
            Collector::Measure => crate::measure_pick::arm(state),
        }
    }

    /// The gestures this collector takes. Every collector takes a click
    /// (`pick_at` routes it to the draft first). None takes the box drag:
    /// the box writes the operation's machining geometry, which is not a
    /// collector's draft, so while one collects the drag orbits instead.
    pub(crate) fn accepts(self, gesture: Gesture) -> bool {
        match gesture {
            Gesture::Click => true,
            Gesture::BoxDrag => false,
        }
    }
}

/// The collector that collects now, if any.
pub(crate) fn current(state: &State) -> Option<Collector> {
    ALL.into_iter().find(|c| c.collecting(state))
}

/// Does the collector that collects now take `gesture`? `None` when no
/// collector collects: the ordinary operation pick (and its tab lock) decides.
pub(crate) fn owner_accepts(state: &State, gesture: Gesture) -> Option<bool> {
    current(state).map(|c| c.accepts(gesture))
}

/// Retire incompatible drafts before an action starts collecting. Keep the
/// chosen draft so actions that support resuming keep their previous picks.
pub(crate) fn activate(state: &mut State, next: Collector) {
    if next != Collector::Axis {
        crate::axis_pick::disarm(state);
    }
    if next != Collector::Plane {
        crate::plane_pick::disarm(state);
    }
    if next != Collector::Wcs {
        crate::wcs_pick::disarm(state);
    }
    if next != Collector::Points {
        state.points_pick = None;
    }
    if next != Collector::Cylinder {
        state.cylinder_pick = None;
    }
    if next != Collector::Origin {
        state.origin_pick = None;
    }
    if next != Collector::Locate {
        crate::locate_pick::disarm(state);
    }
    if next != Collector::ModelAlign {
        state.model_align = None;
    }
    if next != Collector::TiltFace {
        crate::tilt_face_pick::disarm(state);
    }
    if next != Collector::StartExit {
        crate::start_exit_pick::disarm(state);
    }
    if next != Collector::HolePick {
        crate::hole_pick::disarm(state);
    }
    if next != Collector::SheetTabs {
        crate::sheet_tab_pick::disarm(state);
    }
    if next != Collector::Text && let Some(draft) = &mut state.sketch_ui.text {
        draft.picking = false;
    }
    if next != Collector::WireSync {
        crate::wire_sync_pick::disarm(state);
    }
    if next != Collector::WcsAnchor {
        state.wcs_ui.pick_anchor = false;
    }
    if next != Collector::WcsCircle {
        state.wcs_ui.pick_circle = false;
    }
    if next != Collector::Boundary {
        state.boundary_pick = None;
    }
    if next != Collector::Measure {
        crate::measure_pick::disarm(state);
    }
    state.pick_home = next.of_a_page().then(|| Home::of(next, state));
}

/// Start collecting an operation boundary through the same ownership guard.
pub(crate) fn arm_boundary(state: &mut State, target: crate::state::BoundaryPick) {
    activate(state, Collector::Boundary);
    state.boundary_pick = Some(target);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pick_action_retires_every_other_collector() {
        let mut state = State::new();
        for previous in ALL {
            for next in ALL {
                previous.arm_as_its_button(&mut state);
                next.arm_as_its_button(&mut state);
                for candidate in ALL {
                    assert_eq!(
                        candidate.armed(&state),
                        candidate == next,
                        "only the newly armed action collects"
                    );
                }
            }
        }
    }

    #[test]
    fn every_collector_takes_clicks_and_no_collector_takes_the_box_drag() {
        for c in ALL {
            assert!(c.accepts(Gesture::Click), "{c:?} takes clicks");
            assert!(!c.accepts(Gesture::BoxDrag), "{c:?} leaves the box drag to the camera");
        }
        let state = State::new();
        assert_eq!(current(&state), None, "nothing collects in a fresh state");
        assert_eq!(owner_accepts(&state, Gesture::BoxDrag), None);
    }
}
