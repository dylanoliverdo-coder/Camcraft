//! Tests of `start_exit_pick`, moved out of the file unchanged (400-line law).

use super::*;
use camcraft_app::operation::Tilt;
use camcraft_app::pick::PickTarget;

fn contour_state() -> State {
    let mut st = State::new();
    crate::egui_app::world::seed(&mut st);
    st.ui_target = UiTarget::Operation("Contour1".into());
    st.sync_ops_ui();
    st.op_tab = crate::egui_app::op_tabs::SEC_LEADS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab); // #5502
    st.properties_shown = true;
    st
}

fn wall_hit(entity: &str, at: [f64; 3]) -> FeaturePick {
    FeaturePick {
        entity: entity.to_owned(),
        target: PickTarget::Face { facet: 0, face: 0, sel: None },
        at,
        surface: None,
    }
}

#[test]
fn marks_draw_for_picked_start_and_exit_and_hide_elsewhere() {
    let mut st = contour_state();
    if let OpParams::Contour { picks, .. } = &mut st.op_ui.params {
        picks.start = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(30.0, 0.0))];
        picks.exit = vec![camcraft_app::path_picks::PathPick::xy(Point2::new(60.0, 30.0))];
    }
    let (start, exit) = marks(&st, 1.5);
    assert_eq!(start.len(), 4, "start point renders a 4-segment diamond");
    assert_eq!(exit.len(), 2, "exit point renders a 2-segment X-cross");

    st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    assert_eq!(marks(&st, 1.5), (Vec::new(), Vec::new()), "marks hide off the Lead tab");

    st.op_tab = crate::egui_app::op_tabs::SEC_LEADS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = false;
    assert_eq!(marks(&st, 1.5), (Vec::new(), Vec::new()), "marks hide when properties are hidden");
}

#[test]
fn tilted_contour_pick_is_refused_by_name() {
    let mut st = contour_state();
    if let OpParams::Contour { tilt, .. } = &mut st.op_ui.params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 15.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    arm(&mut st, StartExitRole::Start);
    take(&mut st, &wall_hit("Block", [60.0, 18.0, 15.0]));
    assert!(st.status.contains("tilt"), "{}", st.status);
    if let OpParams::Contour { picks, .. } = &st.op_ui.params {
        assert!(picks.start.is_empty());
    }
}

#[test]
fn a_slot_takes_the_viewport_pick_and_shows_its_marks() {
    // #3325: the Slot's Lead tab collects the same pick as the contour's.
    let mut st = contour_state();
    let slot = operation::KindInfo::ALL.iter().position(|k| k.label == "Slot").expect("the Slot");
    st.op_ui.params = crate::operations::retype(&st.op_ui.params, slot);
    assert!(matches!(st.op_ui.params, OpParams::Slot { .. }));
    // Flow slice 18a: the Slot's page opens its Entry and exit group.
    st.op_groups.show_only(st.op_ui.params.kind(), crate::egui_app::op_tabs::SEC_LEADS);
    arm(&mut st, StartExitRole::Exit);
    assert!(collecting(&st), "an armed Slot page collects the click");
    take(&mut st, &wall_hit("Block", [60.0, 18.0, 15.0]));
    assert!(st.status.starts_with("Slot exit point"), "{}", st.status);
    let picks = st.op_ui.params.path_picks();
    assert!(picks.start.is_empty());
    assert_eq!(picks.exit, vec![camcraft_app::path_picks::PathPick::xy(Point2::new(60.0, 18.0))]);
    assert_eq!(marks(&st, 1.5).1.len(), 2, "the exit point renders its X-cross");
}

#[test]
fn a_trochoidal_slot_takes_both_viewport_picks_and_shows_their_marks() {
    let mut st = contour_state();
    st.op_ui.params = crate::operations::retype(&st.op_ui.params, operation::OpType::TrochoidalSlot.ordinal());
    // Flow slice 18c: the page opens its Entry and exit group.
    st.op_groups.show_only(st.op_ui.params.kind(), crate::egui_app::op_tabs::SEC_LEADS);
    let OpParams::TrochoidalSlot { a, b, .. } = &st.op_ui.params else {
        panic!("expected a Trochoidal Slot");
    };
    let (a, b) = (*a, *b);
    for (role, at) in [(StartExitRole::Start, b), (StartExitRole::Exit, a)] {
        arm(&mut st, role);
        assert!(collecting(&st), "the armed Lead tab collects the click");
        take(&mut st, &wall_hit("Block", [at.x, at.y, 15.0]));
        assert!(st.status.starts_with(&format!("Trochoidal slot {}", role.label())), "{}", st.status);
    }
    let picks = st.op_ui.params.path_picks();
    assert_eq!(picks.start[0].xy, b);
    assert_eq!(picks.exit[0].xy, a);
    let (start, exit) = marks(&st, 1.5);
    assert_eq!((start.len(), exit.len()), (4, 2), "the bore and exit both have viewport marks");
}

#[test]
fn non_finite_pick_is_refused_by_name() {
    let mut st = contour_state();
    arm(&mut st, StartExitRole::Exit);
    take(&mut st, &wall_hit("Block", [f64::NAN, 18.0, 15.0]));
    assert!(st.status.contains("finite"), "{}", st.status);
    if let OpParams::Contour { picks, .. } = &st.op_ui.params {
        assert!(picks.exit.is_empty());
    }
}

#[test]
fn a_pocket_takes_the_viewport_pick_and_shows_its_marks() {
    // #3325: the 2D Pocket's Lead tab collects the same pick as the
    // 2D Offset's, and draws the start marker.
    let mut st = contour_state();
    st.op_ui.params = crate::operations::retype(&st.op_ui.params, operation::OpType::Pocket.ordinal());
    assert!(matches!(st.op_ui.params, OpParams::Pocket { .. }));
    st.op_groups.show_only(st.op_ui.params.kind(), crate::egui_app::op_tabs::SEC_LEADS);
    arm(&mut st, StartExitRole::Start);
    assert!(collecting(&st), "an armed Pocket page collects the click");
    take(&mut st, &wall_hit("Block", [60.0, 18.0, 15.0]));
    assert!(st.status.starts_with("2D Pocket start point"), "{}", st.status);
    let picks = st.op_ui.params.path_picks();
    assert_eq!(picks.start, vec![camcraft_app::path_picks::PathPick::xy(Point2::new(60.0, 18.0))]);
    assert_eq!(marks(&st, 1.5).0.len(), 4, "the start point renders its diamond");
    // Beside Pre-drilled entry the door refuses a pick: the click
    // writes nothing and says why, and no mark draws.
    let OpParams::Pocket { links, .. } = &mut st.op_ui.params else { panic!("a Pocket") };
    links.approach.predrilled = true;
    arm(&mut st, StartExitRole::Exit);
    take(&mut st, &wall_hit("Block", [10.0, 18.0, 15.0]));
    assert!(st.status.contains("clear Pre-drilled entry"), "{}", st.status);
    assert!(st.op_ui.params.path_picks().exit.is_empty(), "nothing is written");
    assert!(marks(&st, 1.5).0.is_empty(), "no mark of a pick that is refused");
}
