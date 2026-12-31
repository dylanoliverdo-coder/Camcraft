//! What an operation page says is what the program does: the feed on the
//! header of a hole kind, the cycle that Auto picks, the levels of a Face, the
//! tolerance of a finish; an edit, a pick and a searched row do not go out of
//! sight without a word; and each value that moves the path has its row.
//! Provenance: our own page law; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::drilling::CycleChoice;
use camcraft_app::operation::{Height, OpParams, OpType};
use camcraft_app::tools::ToolKind;

use super::super::super::op_page::table::{page_of, summary_of};
use super::super::super::op_tabs::{SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::*;

#[path = "page_hides_nothing.rs"]
mod page_hides_nothing;

/// The page of a new operation of `kind` with the first catalog tool of
/// `tool`, after `edit`, with the group `sec` open.
fn of(kind: OpType, tool: ToolKind, sec: usize, edit: impl FnOnce(&mut OpParams)) -> H {
    let mut h = shell_harness();
    h.set_size(TALL);
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    let (name, t) = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == tool).expect("a tool");
    // The feed per tooth needs a stated number of flutes.
    let t = camcraft_app::tools::Tool { flutes: t.flutes.or(Some(2)), ..t };
    if model::find_by_name(&s.world, name).is_none() {
        s.history.execute(&s.world, camcraft_app::commands::AddTool::new(&s.world, name, t).expect("tool"));
    }
    crate::actions::add_operation_with(s, kind.ordinal(), name);
    s.drain_actions();
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    assert_eq!(s.op_ui.params.kind(), kind, "{}", s.status);
    edit(&mut s.op_ui.params);
    show(&mut h, sec);
    h
}

fn show(h: &mut H, sec: usize) {
    let s = &mut h.state_mut().state;
    s.op_groups.show_only(s.op_ui.params.kind(), sec);
    s.op_tab = sec;
    h.run_steps(3);
}

fn says(h: &H, sec: usize) -> String {
    summary_of(&h.state().state, sec)
}

fn hole(entry: f64, floor: f64) -> camcraft_app::drilling::Hole {
    camcraft_app::drilling::Hole { xy: camcraft_app::geo2d::Point2::new(20.0, 20.0), radius: 3.0, entry_z: entry, floor_z: floor, through: false, stepped: false }
}

fn drill(p: &mut OpParams, edit: impl FnOnce(&mut CycleChoice, &mut Vec<camcraft_app::drilling::Hole>, &mut Option<Height>, &mut f64, &mut f64)) {
    let OpParams::Drill { cycle, holes, bottom_z, feed, plunge_feed, .. } = p else { panic!("a drill") };
    edit(cycle, holes, bottom_z, feed, plunge_feed);
}

fn drill_feeds(h: &H) -> (f64, f64) {
    let OpParams::Drill { feed, plunge_feed, .. } = &h.state().state.op_ui.params else { panic!("a drill") };
    (*feed, *plunge_feed)
}

#[test]
fn the_header_of_a_drill_names_the_feed_that_posts() {
    let h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (500.0, 120.0)));
    let s = says(&h, SEC_FEEDS);
    assert!(s.contains("F 120") && !s.contains("500"), "{s}");
}

#[test]
fn the_same_number_typed_again_is_the_feed_of_both() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |p| drill(p, |_, _, _, feed, plunge| (*feed, *plunge) = (500.0, 120.0)));
    let f = h.get_by_role_and_label(Role::SpinButton, "Feed");
    f.focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (500.0, 120.0), "a look into the field writes nothing");
    let f = h.get_by_role_and_label(Role::SpinButton, "Feed");
    f.focus();
    f.type_text("120");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(drill_feeds(&h), (120.0, 120.0));
}

#[test]
fn the_feed_per_tooth_of_a_drill_writes_both_feeds() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_FEEDS, |_| {});
    let was = drill_feeds(&h).1;
    let row = h.get_by_role_and_label(Role::SpinButton, "Plunge fz");
    row.focus();
    row.type_text("0.05");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    let (feed, plunge) = drill_feeds(&h);
    assert!(plunge > 0.0 && plunge != was && feed == plunge, "feed {feed}, plunge feed {plunge}");
}

#[test]
fn a_tap_shows_the_feed_of_its_pitch_and_no_field_that_posts_nothing() {
    for cycle in [CycleChoice::Tap, CycleChoice::FloatingTap, CycleChoice::ChipBreakTap, CycleChoice::Auto] {
        let mut h = of(OpType::Drill, ToolKind::Tap, SEC_FEEDS, |_| {});
        // The stored feeds are another number too: the page of a tap goes back
        // to them (`settle_tap_feeds`).
        let s = &mut h.state_mut().state;
        let set = |p: &mut OpParams| drill(p, |c, _, _, feed, plunge| (*c, *feed, *plunge) = (cycle, 777.0, 777.0));
        set(&mut s.op_ui.params);
        set(&mut s.op_ui.base.as_mut().expect("a stored operation").params);
        h.run_steps(3);
        assert_eq!(drill_feeds(&h), (777.0, 777.0), "{cycle:?}");
        let s = &h.state().state;
        let t = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)).expect("the tap");
        let derived = camcraft_app::units::feed(t.pitch * t.rpm, s.units());
        let head = says(&h, SEC_FEEDS);
        assert!(head.contains(&derived) && !head.contains("777"), "{cycle:?}: {head}, not {derived}");
        assert!(h.query_by_role_and_label(Role::SpinButton, "Feed").is_none(), "{cycle:?}: a field that posts nothing");
        assert!(h.query_by_label_contains(&derived).is_some() && h.query_by_label_contains("pitch").is_some(), "{cycle:?}: the page names {derived} and its source");
    }
}

#[test]
fn the_cycle_that_auto_names_counts_to_the_stated_bottom() {
    // A mouth and a floor 3 mm apart, and a Bottom 12 mm down: a drill of
    // 4 mm pecks there (Generate counts to the Bottom).
    let mut d = 0.0;
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |_| {});
    let s = &mut h.state_mut().state;
    if let Some(t) = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)) {
        d = t.diameter;
    }
    let top = camcraft_app::setup_stock::effective_stock_aabb(&s.world, None).expect("stock").max.z;
    drill(&mut s.op_ui.params, |c, holes, bottom, _, _| {
        *c = CycleChoice::Auto;
        *holes = vec![hole(top, top - 0.75 * d)];
        *bottom = None;
    });
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("Auto: Drill"), "{s}");
    drill(&mut h.state_mut().state.op_ui.params, |_, _, bottom, _, _| *bottom = Some(Height::fixed(top - 3.0 * d)));
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.to_lowercase().contains("peck") || s.contains("Chip"), "{s}");
    assert!(h.query_by_label_contains("Auto -> Drill for this tool").is_none(), "the note names the same cycle");
    // Holes that get different cycles are not one word.
    drill(&mut h.state_mut().state.op_ui.params, |_, holes, bottom, _, _| {
        *holes = vec![hole(top, top - 0.75 * d), hole(top, top - 3.0 * d)];
        *bottom = None;
    });
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("each hole"), "{s}");
    // Uncut stock over a mouth counts as depth too.
    drill(&mut h.state_mut().state.op_ui.params, |_, holes, _, _, _| *holes = vec![hole(top - 2.0 * d, top - 2.75 * d)]);
    h.run_steps(2);
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("each hole"), "{s}");
}

/// Both depths peck, so the cycle is one; its depth is not the one from the mouth. And
/// with no stock box Generate reads the part.
#[test]
fn stock_over_a_mouth_or_no_stock_names_no_cycle_and_no_depth() {
    use super::super::super::holes_page::says::{AutoCycle, auto_cycle};
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |_| {});
    let s = &mut h.state_mut().state;
    let d = model::find_by_name(&s.world, &s.op_ui.tool).and_then(|e| model::tool_of(&s.world, &e)).expect("the drill").diameter;
    let top = camcraft_app::setup_stock::effective_stock_aabb(&s.world, None).expect("stock").max.z;
    let set = |s: &mut State, mouth: f64| {
        drill(&mut s.op_ui.params, |c, holes, bottom, _, _| (*c, *holes, *bottom) = (CycleChoice::Auto, vec![hole(mouth, mouth - 6.0 * d)], None));
    };
    set(s, top);
    let AutoCycle::One { depth: Some(depth), .. } = auto_cycle(s) else { panic!("a mouth at the top of the stock has one cycle") };
    assert!((depth - 6.0 * d).abs() < 1e-9, "{depth}");
    set(s, top - 0.5 * d);
    assert!(matches!(auto_cycle(s), AutoCycle::EachHole), "stock over the mouth");
    set(s, top);
    let stock = camcraft_app::setup::stock_entity_name(&s.world, camcraft_app::setup::active(&s.world).as_deref());
    s.pending.push_back(CommandKind::DeleteByName(stock));
    s.drain_actions();
    assert!(camcraft_app::setup_stock::effective_stock_aabb(&s.world, None).is_none(), "the input state: {}", s.status);
    assert!(matches!(auto_cycle(s), AutoCycle::EachHole), "no stock box");
}

/// A Drill, a Bore and a Thread that hold a boundary say so, as Generate refuses it;
/// a Circular that holds none says nothing.
#[test]
fn a_boundary_that_the_kind_does_not_take_is_said_when_it_is_there() {
    use crate::egui_app::{boundary::NOT_USED, issues_card::rows::collect};
    let noted = |h: &H| collect(&h.state().state).iter().any(|r| r.cause.contains("boundary settings do not apply"));
    for (kind, tool) in [(OpType::Drill, ToolKind::Drill), (OpType::Bore, ToolKind::EndMill), (OpType::Thread, ToolKind::ThreadMill), (OpType::Circular, ToolKind::EndMill)] {
        let mut h = of(kind, tool, SEC_GEO, |_| {});
        assert!(!noted(&h) && h.query_by_label(NOT_USED).is_none(), "{kind:?}: nobody made a setting");
        h.state_mut().state.op_ui.area.offset = 1.0;
        h.run_steps(3);
        assert!(noted(&h) && h.query_by_label(NOT_USED).is_some(), "{kind:?}: Generate refuses it");
    }
}

#[test]
fn a_chip_break_tap_asks_for_its_peck() {
    let h = of(OpType::Drill, ToolKind::Tap, SEC_PASSES, |p| {
        let OpParams::Drill { cycle, peck, .. } = p else { panic!("a drill") };
        (*cycle, *peck) = (CycleChoice::ChipBreakTap, 0.0);
    });
    assert!(h.query_by_role_and_label(Role::CheckBox, "Auto").is_none(), "Generate refuses an automatic peck of this cycle");
    assert!(h.query_by_label_contains("by the cycle").is_none());
    assert!(h.query_by_role_and_label(Role::SpinButton, "Peck depth").is_some(), "the field to type it in");
}

#[test]
fn the_header_of_a_face_counts_its_steps_without_a_top() {
    let h = of(OpType::Face, ToolKind::EndMill, SEC_HEIGHTS, |p| {
        let OpParams::Face { top_z, stepdown, .. } = p else { panic!("a face") };
        (*top_z, *stepdown) = (None, Some(2.0));
    });
    let s = says(&h, SEC_PASSES);
    assert!(s.contains("levels of 2") && !s.contains("one level"), "{s}");
}

#[test]
fn the_page_of_a_face_names_its_automatic_corners() {
    let h = of(OpType::Face, ToolKind::EndMill, SEC_GEO, |_| {});
    assert!(h.query_all_by_label_contains("corner").count() >= 2, "the start and the exit name their corner in sight");
}

#[test]
fn a_finish_without_a_tolerance_names_none() {
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_ACCURACY, |p| {
        let OpParams::Finish3D { chord_tolerance, .. } = p else { panic!("a finish") };
        *chord_tolerance = Some(0.02);
    });
    assert!(says(&h, SEC_ACCURACY).contains("0.02"));
    if let OpParams::Finish3D { pattern, .. } = &mut h.state_mut().state.op_ui.params {
        *pattern = camcraft_app::finishing3d::FinishPattern::Pencil;
    }
    h.run_steps(2);
    let s = says(&h, SEC_ACCURACY);
    assert!(!s.contains("0.02"), "{s}");
}

#[test]
fn a_searched_row_opens_its_group_again_after_a_fold() {
    let mut h = page(TALL, &[SEC_HEIGHTS]);
    let field = super::super::super::panes::op_field_search::FieldRef { label: "Stepdown", section: SEC_HEIGHTS };
    super::super::super::panes::op_field_search::open_section(&mut h.state_mut().state, field);
    h.run_steps(2);
    h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_HEIGHTS, false);
    h.run_steps(2);
    assert_eq!(open(&h), [0_usize; 0]);
    super::super::super::panes::op_field_search::open_section(&mut h.state_mut().state, field);
    h.run_steps(2);
    assert_eq!(open(&h), [SEC_HEIGHTS]);
}

/// The header of the group `sec` of the open page.
fn header<'a>(h: &'a H, sec: usize) -> egui_kittest::Node<'a> {
    let kind = h.state().state.op_ui.params.kind();
    let name = page_of(kind).and_then(|p| p.group(sec)).expect("the group").id.name();
    h.get_by_role_and_label(Role::Button, name)
}

#[test]
fn a_folded_group_says_that_it_holds_an_edit() {
    let mut h = page(TALL, &[SEC_FEEDS]);
    let s = &mut h.state_mut().state;
    if let OpParams::Contour { feed, .. } = &mut s.op_ui.params {
        *feed += 1.0;
    }
    h.run_steps(2);
    header(&h, SEC_FEEDS).click();
    h.run_steps(3);
    assert_eq!(open(&h), [0_usize; 0], "the click folds it");
    let said = |h: &H, sec: usize| header(h, sec).accesskit_node().description().unwrap_or_default();
    assert!(said(&h, SEC_FEEDS).contains("1 not applied"), "{}", said(&h, SEC_FEEDS));
    assert!(!said(&h, SEC_PASSES).contains("not applied"), "{}", said(&h, SEC_PASSES));
}

#[test]
fn a_fold_that_ends_a_pick_says_so() {
    use crate::start_exit_pick::{StartExitRole, arm};
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_GEO, |_| {});
    crate::hole_pick::arm(&mut h.state_mut().state);
    h.run_steps(2);
    assert!(h.state().state.op_ui.picks.holes);
    header(&h, SEC_GEO).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(!s.op_ui.picks.holes);
    assert!(s.status.contains("The pick of holes ended"), "{}", s.status);

    let mut h = page(TALL, &[SEC_LEADS]);
    arm(&mut h.state_mut().state, StartExitRole::Start);
    h.run_steps(2);
    header(&h, SEC_LEADS).click();
    h.run_steps(3);
    let s = &h.state().state;
    assert!(s.op_ui.start_exit_pick.is_none());
    assert!(s.status.contains("ended"), "{}", s.status);
}

#[test]
fn a_typed_point_ends_the_pick_of_its_row() {
    use crate::start_exit_pick::{StartExitRole, arm};
    let mut h = page(TALL, &[SEC_LEADS]);
    arm(&mut h.state_mut().state, StartExitRole::Start);
    h.run_steps(2);
    h.get_all_by_label("Type X Y").next().expect("the start's").click();
    h.run_steps(3);
    assert!(h.state().state.op_ui.start_exit_pick.is_none(), "a click in the view would move the typed point");
}

#[test]
fn the_way_back_to_automatic_does_not_lie_over_the_number() {
    let mut h = of(OpType::Drill, ToolKind::Drill, SEC_PASSES, |p| {
        let OpParams::Drill { peck, .. } = p else { panic!("a drill") };
        *peck = 2.5;
    });
    h.run_steps(2);
    let (field, auto) = (h.get_by_role_and_label(Role::SpinButton, "Peck depth").rect(), h.get_by_role_and_label(Role::CheckBox, "Auto").rect());
    let both = field.intersect(auto);
    assert!(both.width() <= 0.0 || both.height() <= 0.0, "the field {field:?} and Auto {auto:?}");
}

/// Each value that moves the path has its row, with the words of the table.
#[test]
fn the_values_that_had_no_row_have_one() {
    let field = |h: &H, l: &str| h.query_by_role_and_label(Role::SpinButton, l).is_some();
    let mut h = of(OpType::Finish3D, ToolKind::BallNose, SEC_PASSES, |_| {});
    assert!(field(&h, "Stock to leave"), "3D Finish");
    show(&mut h, SEC_GEO);
    let starts = |h: &H| h.query_all_by_label("Type X Y").count();
    assert_eq!(starts(&h), 2, "3D Finish");
    let h = of(OpType::Pocket3D, ToolKind::EndMill, SEC_LEADS, |_| {});
    assert_eq!(starts(&h), 2, "3D Pocket");
    let kind = OpType::Deburr;
    let sec = if super::super::super::op_tabs::has_section(kind, SEC_LEADS) { SEC_LEADS } else { SEC_GEO };
    let h = of(kind, ToolKind::Taper, sec, |_| {});
    assert_eq!(starts(&h), 2, "Deburr");
    let h = of(OpType::Slot, ToolKind::EndMill, SEC_HEIGHTS, |_| {});
    assert!(h.query_by_label_contains("Hop below clearance").is_some(), "Slot");
}
