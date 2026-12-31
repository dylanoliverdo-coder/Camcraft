//! #1119 slice 6: the setup rows that draw their own label and control -
//! part alignment and its typed turn, the relative link, the face and
//! the three-point planes - name each control. The typed angles share one
//! "Turn" label, so each field takes its axis.
//! Provenance: our own accessibility law over the AccessKit tree.

use super::*;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};

pub(super) fn two_setups() -> State {
    let mut state = State::new();
    let part = ImportModel::from_mesh("part", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 8.0)));
    state.history.execute(&state.world, part);
    for datum_from in [None, Some("Setup1".to_owned())] {
        state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from });
        state.drain_actions();
    }
    state
}

pub(super) fn rows(ui: &mut egui::Ui, st: &mut State) {
    st.drain_actions();
    crate::egui_app::setup_align_pick::picker(ui, st, "Setup1");
    crate::egui_app::setup_relative_pick::picker(ui, st, "Setup2");
    crate::egui_app::setup_plane_pick::row(ui, st, "Setup1");
    crate::egui_app::setup_points_pick::row(ui, st, "Setup1");
}

#[test]
fn the_setup_rows_name_each_control() {
    let mut h = Harness::builder().with_size(egui::vec2(700.0, 600.0)).build_ui_state(rows, two_setups());
    h.run();
    for name in [
        "Turn X",
        "Turn Y",
        "Turn Z",
        "Turn from previous X",
        "Turn from previous Z",
        "Face plane",
        "Points plane",
    ] {
        assert!(h.query_by_label(name).is_some(), "a control named {name:?}");
    }
    let ours: Vec<String> = super::name_census::unnamed(&h).into_iter().filter(|l| !l.starts_with("Splitter\t")).collect();
    assert!(ours.is_empty(), "widgets without a name (role, row, value): {ours:#?}");
}
