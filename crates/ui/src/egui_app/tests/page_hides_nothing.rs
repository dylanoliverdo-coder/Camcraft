//! Nothing of an operation page is out of sight without a word: where a number
//! stands in its field, the Z of a picked point, a feed that no cycle reads, a
//! pick that a fold ends, an edit in a group that a refusal would fold.
//! Provenance: our own page law; no vendor material.

use super::*;

/// Every painted text of the last frame with its rect.
fn texts(h: &H) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) => out.push((t.galley.text().to_owned(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

/// The number, or the automatic value, stands half way up its field, and a
/// number starts at the left of it. Gives what does not.
fn uneven(h: &H, what: &str) -> (usize, Vec<String>) {
    let (mut seen, mut bad) = (0, Vec::new());
    let texts = texts(h);
    let page = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    for (role, left) in [(Role::SpinButton, true), (Role::CheckBox, false)] {
        for n in h.query_all_by_role(role) {
            let field = n.rect();
            let Some((text, at)) = texts.iter().find(|(t, r)| !t.is_empty() && page.contains(r.center()) && field.contains(r.center())) else { continue };
            seen += 1;
            let up = at.center().y - field.center().y;
            if up.abs() > 1.0 {
                bad.push(format!("{what}: '{text}' is {up:.1} px off the middle of {field:?}"));
            }
            if left && at.left() - field.left() > 12.0 {
                bad.push(format!("{what}: '{text}' starts {:.1} px from the left", at.left() - field.left()));
            }
        }
    }
    (seen, bad)
}

#[test]
fn a_number_stands_half_way_up_its_field_and_at_the_left() {
    let pages = [
        ("Contour, Tool", of(OpType::Contour, ToolKind::EndMill, SEC_FEEDS, |_| {})),
        ("Contour, Heights", of(OpType::Contour, ToolKind::EndMill, SEC_HEIGHTS, |_| {})),
        ("Drill, Passes", of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |_| {})),
        ("3D Finish, Passes", of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |_| {})),
    ];
    let mut bad = Vec::new();
    for (what, h) in &pages {
        let (seen, faults) = uneven(h, what);
        assert!(seen >= 2, "{what}: {seen} fields read");
        bad.extend(faults);
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn the_fields_of_the_cutting_data_end_with_the_others() {
    let h = of(OpType::Contour, ToolKind::EndMill, SEC_FEEDS, |_| {});
    let right = |label: &str| h.get_by_role_and_label(Role::SpinButton, label).rect().right();
    let feed = right("Feed");
    for label in ["Feed per tooth (fz)", "Plunge fz"] {
        assert!((right(label) - feed).abs() < 2.0, "{label} ends at {}, Feed at {feed}", right(label));
    }
    let switch = h.get_by_role_and_label(Role::Button, "rpm").rect();
    assert!(right("Spindle speed") <= switch.left() && (switch.right() - feed).abs() < 5.0, "the speed ends at {}, its switch is {switch:?}, Feed ends at {feed}", right("Spindle speed"));
}

#[test]
fn a_typed_x_of_a_picked_point_drops_its_z() {
    use camcraft_app::geo2d::Point2;
    use camcraft_app::path_picks::PathPick;
    for (kind, tool, sec) in [(OpType::Finish3D, ToolKind::BallNose, SEC_GEO), (OpType::Deburr, ToolKind::Taper, SEC_GEO)] {
        let mut h = of(kind, tool, sec, |p| {
            let picks = p.path_picks_mut().expect("picks");
            picks.start = vec![PathPick { xy: Point2::new(6.0, 0.0), z: Some(4.0) }];
        });
        let start = |h: &H| h.state().state.op_ui.params.path_picks().start.first().copied().expect("the start");
        if h.query_by_role_and_label(Role::SpinButton, "Start X").is_none() {
            show(&mut h, SEC_LEADS);
        }
        assert!(h.query_by_label_contains("picked at Z 4").is_some(), "{kind:?}: the Z that chooses the corner is in sight");
        assert_eq!(start(&h).z, Some(4.0), "{kind:?}: a look keeps it");
        let f = h.get_by_role_and_label(Role::SpinButton, "Start X");
        f.focus();
        f.type_text("2");
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!((start(&h).xy, start(&h).z), (Point2::new(2.0, 0.0), None), "{kind:?}");
        assert!(h.query_by_label_contains("picked at Z").is_none(), "{kind:?}");
    }
}

#[test]
fn a_feed_that_a_tap_does_not_read_never_stops_apply() {
    let mut h = of(OpType::Drill, ToolKind::Tap, SEC_PASSES, |_| {});
    let was = drill_feeds(&h);
    drill(&mut h.state_mut().state.op_ui.params, |c, _, _, feed, plunge| (*c, *feed, *plunge) = (CycleChoice::Drill, 0.0, 0.0));
    h.run_steps(2);
    assert_eq!(drill_feeds(&h), (0.0, 0.0), "a drill cycle shows the field, and it keeps what was typed");
    drill(&mut h.state_mut().state.op_ui.params, |c, _, _, _, _| *c = CycleChoice::Tap);
    h.run_steps(2);
    assert_eq!(drill_feeds(&h), was);
}

#[test]
fn a_fold_ends_a_pick_with_its_line_when_another_group_is_open() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_GEO, |_| {});
    h.state_mut().state.op_groups.set_open(OpType::Drill, SEC_PASSES, true);
    crate::hole_pick::arm(&mut h.state_mut().state);
    h.run_steps(3);
    assert!(h.state().state.op_ui.picks.holes);
    header(&h, SEC_GEO).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(!s.op_ui.picks.holes && s.op_groups.is_open(OpType::Drill, SEC_PASSES));
    assert!(s.status.contains("The pick of holes ended"), "{}", s.status);

    // The fold of the boundary rows, inside the group.
    let mut h = page(TALL, &[SEC_GEO]);
    h.get_by_label("Boundary").click();
    h.run_steps(8);
    crate::pick_collectors::arm_boundary(&mut h.state_mut().state, crate::state::BoundaryPick::Include);
    h.run_steps(3);
    assert!(h.state().state.boundary_pick.is_some(), "{}", h.state().state.status);
    h.get_by_label("Boundary").click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(s.boundary_pick.is_none());
    assert!(s.status.contains("The pick of a boundary ended"), "{}", s.status);
}

#[test]
fn the_header_of_a_waterline_names_its_stated_stepdown() {
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |p| {
        let OpParams::Finish3D { pattern, stepdown, .. } = p else { panic!("a finish") };
        (*pattern, *stepdown) = (camcraft_app::finishing3d::FinishPattern::Waterline, Some(2.0));
    });
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("levels of 2") && !s.contains("levels from the cusp"), "{s}");
    if let OpParams::Finish3D { stepdown, .. } = &mut h.state_mut().state.op_ui.params {
        *stepdown = None;
    }
    assert!(says(&h, SEC_PASSES).contains("levels from the cusp"));
}

#[test]
fn a_refusal_folds_no_group_that_holds_an_edit() {
    let mut h = page(TALL, &[SEC_FEEDS, SEC_LEADS, SEC_PASSES]);
    let s = &mut h.state_mut().state;
    if let OpParams::Contour { feed, .. } = &mut s.op_ui.params {
        *feed += 1.0;
    }
    h.run_steps(2);
    h.state_mut().state.show_refused(SEC_HEIGHTS);
    h.run_steps(2);
    let mut now = open(&h);
    now.sort_unstable();
    let mut want = [SEC_HEIGHTS, SEC_FEEDS];
    want.sort_unstable();
    assert_eq!(now, want, "the refused one opens, the edited one stays, the others fold");
}

#[test]
fn the_same_feed_per_tooth_typed_again_writes_both_feeds() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (300.0, 100.0)));
    let s = &h.state().state;
    let t = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)).expect("the drill");
    // A feed whose feed per tooth reads whole.
    let plunge = 0.05 * t.rpm * f64::from(t.flutes.expect("flutes"));
    drill(&mut h.state_mut().state.op_ui.params, |_, _, _, _, p| *p = plunge);
    h.run_steps(2);
    let f = h.get_by_role_and_label(Role::SpinButton, "Plunge fz");
    f.focus();
    f.type_text("0.050");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (plunge, plunge));
}

#[test]
fn auto_with_a_spot_names_no_depth() {
    let h = of(OpType::Drill, ToolKind::Taper, SEC_PASSES, |p| drill(p, |c, holes, _, _, _| (*c, *holes) = (CycleChoice::Auto, vec![hole(10.0, 0.0)])));
    assert!(h.query_by_label_contains("Auto -> Spot for this tool").is_some(), "{}", says(&h, SEC_PASSES));
    assert!(h.query_by_label_contains("a depth of").is_none(), "a spot does not go to the end of the hole");
}
