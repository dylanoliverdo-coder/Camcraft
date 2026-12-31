//! The walk of `armed_picks`: every pick of `pick_collectors::ALL`, armed with
//! its real control on its page, over every door. A new pick has to say here
//! where its control is, and it ends by itself when that control does not say
//! that it is drawn (`pick_home::drawn`).
//! Provenance: our own page law; no vendor material.

use camcraft_app::commands::AddTool;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, JetTabsOp, OpParams, OpType};
use camcraft_app::waterjet::AutoTabs;
use egui::accesskit::Role;

use super::super::super::menu_acts::choose;
use super::*;
use crate::egui_app::op_tabs::{SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use crate::pick_collectors::ALL;
use crate::pick_home;
use crate::state::SetupPage;

/// The page with the control of `pick`, and the thing that the pick is for.
fn page_of(pick: Collector) -> (UiTarget, &'static str) {
    match pick {
        Collector::Axis | Collector::Plane | Collector::Points | Collector::Cylinder | Collector::Origin | Collector::Wcs | Collector::WcsAnchor | Collector::WcsCircle => (UiTarget::Wcs, "Setup1"),
        Collector::Locate => (UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures), "boss"),
        Collector::ModelAlign => (UiTarget::Model("Block".into()), "Block"),
        Collector::Text => (UiTarget::Stock, "Stock"),
        Collector::HolePick => (op("Drill1"), "Drill1"),
        Collector::SheetTabs => (op("Plasma1"), "Plasma1"),
        Collector::WireSync => (op("Wire1"), "Wire1"),
        Collector::TiltFace | Collector::StartExit | Collector::Boundary | Collector::Measure => (op("Contour1"), "Contour1"),
    }
}

/// The groups of the operation page of `pick`: the one with its control, and
/// another one.
fn groups_of(pick: Collector) -> Option<(OpType, usize, usize)> {
    Some(match pick {
        Collector::TiltFace => (OpType::Contour, SEC_HEIGHTS, SEC_LEADS),
        Collector::Boundary => (OpType::Contour, SEC_GEO, SEC_LEADS),
        Collector::StartExit => (OpType::Contour, SEC_LEADS, SEC_GEO),
        Collector::HolePick => (OpType::Drill, SEC_GEO, SEC_PASSES),
        Collector::SheetTabs => (OpType::PlasmaProfile, SEC_PASSES, SEC_GEO),
        Collector::WireSync => (OpType::WireContour, SEC_GEO, SEC_PASSES),
        _ => return None,
    })
}

fn show_group(h: &mut H, kind: OpType, tab: usize) {
    let s = st(h);
    s.op_groups.show_only(kind, tab);
    s.op_tab = tab;
    h.run_steps(3);
}

fn press(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

fn add_op(s: &mut State, name: &str, kind: OpType, tool: (&str, camcraft_app::tools::Tool), edit: impl FnOnce(&mut OpParams)) {
    s.history.execute(&s.world, AddTool::new(&s.world, tool.0, tool.1).expect("tool"));
    let mut params = crate::operations::quick_params(kind.ordinal());
    edit(&mut params);
    let create = CreateOperation::new(&s.world, name, tool.0, SrcRef::Entity("Block".into()), params).expect(name);
    s.history.execute(&s.world, create);
    s.doc_version += 1;
}

/// The job, on the page of `pick`, with the control of the pick drawn.
fn stage(pick: Collector) -> H {
    let mut h = job();
    let s = st(&mut h);
    match pick {
        Collector::HolePick => {
            let drill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("a drill").1;
            add_op(s, "Drill1", OpType::Drill, ("DR-0600", drill), |_| {});
        }
        Collector::SheetTabs => {
            let table = camcraft_app::machine::parse_mch(include_str!("../../../../../assets/machines/tormach-1300pl.mch")).expect("the plasma table");
            s.pending.push_back(CommandKind::EditMachineApply { path: "plasma.mch".into(), machine: Box::new(table) });
            s.drain_actions();
            add_op(s, "Plasma1", OpType::PlasmaProfile, ("Torch", camcraft_app::tools::torch_tool(1.5)), |p| {
            let OpParams::PlasmaProfile(op) = p else { panic!("a plasma profile") };
            (op.clearance_z, op.top_z, op.bottom_z) = (Height::fixed(55.0), Height::fixed(30.0), Height::fixed(0.0));
            op.tabs = Some(JetTabsOp { width: 2.0, auto: Some(AutoTabs::Count(4)), ..JetTabsOp::default() });
            });
        }
        Collector::TiltFace => {
            let tilt = camcraft_app::operation::Tilt { basis_version: 1, a_deg: 0.0, b_deg: 15.0, origin: [30.0, 30.0, 30.0] };
            *s.op_ui.params.tilt_slot().expect("a contour can be tilted") = Some(tilt);
            s.apply_operation_params("Contour1");
        }
        Collector::Locate => {
            s.history.execute(&s.world, ImportModel::from_mesh("boss", cylinder(20.0, 30.0, 48)));
            s.doc_version += 1;
            s.pending.push_back(CommandKind::TagFixture { name: "boss".into(), setup: Some("Setup1".into()) });
        }
        Collector::WireSync => {
            let machine = camcraft_app::machine::parse_mch(include_str!("../../../../app/tests/edm/wire-iso-fixture.mch")).expect("the fixture");
            s.pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".into(), machine: Box::new(machine) });
            s.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
            s.drain_actions();
            let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("wire kind");
            let tool = "EDM-W025".to_owned();
            let mut params = crate::operations::quick_params(kind);
            camcraft_app::operation::seed_condition(&s.world, &tool, &mut params);
            s.pending.push_back(CommandKind::CreateOperation { name: "Wire1".into(), tool, src: SrcRef::Entity("Block".into()), params });
        }
        _ => {}
    }
    h.run_steps(3);
    back(&mut h, pick);
    match pick {
        Collector::Plane => choose(&mut h, "Axes", "Face"),
        Collector::Points => choose(&mut h, "Axes", "Points"),
        Collector::Cylinder => choose(&mut h, "Axes", "Cylinder angle"),
        Collector::Origin => choose(&mut h, "From model box", "Point selection"),
        Collector::Boundary if !h.state().state.boundary_view.shown => press(&mut h, "Boundary"),
        Collector::WireSync => {
            press(&mut h, "4-axis (upper and lower profiles)");
            h.get_by_role_and_label(Role::Label, "Pairing").scroll_to_me();
            h.run_steps(3);
            let row = h.get_by_role_and_label(Role::Label, "Pairing").rect().center().y;
            h.query_all_by_role(Role::ComboBox).find(|n| (n.rect().center().y - row).abs() < 12.0).expect("the row").click();
            h.run_steps(3);
            press(&mut h, "By sync points");
        }
        _ => {}
    }
    h
}

/// To the page of `pick`, with its group shown.
fn back(h: &mut H, pick: Collector) {
    st(h).setup_groups.all_more = true; // the axes and the features are behind "Advanced"
    st(h).wcs_ui.anchor_source = if pick == Collector::WcsCircle { 2 } else { 0 };
    open(h, page_of(pick).0);
    if let Some((kind, own, _)) = groups_of(pick) {
        show_group(h, kind, own);
    }
}

/// What a walk found, all of it: one miss does not hide the next one.
#[derive(Default)]
struct Found(Vec<String>);

impl Found {
    fn want(&mut self, ok: bool, h: &H, what: &str) {
        if !ok {
            self.0.push(format!("{what} ({})", h.state().state.status));
        }
    }

    fn none(self) {
        assert!(self.0.is_empty(), "{:#?}", self.0);
    }
}

fn arm(h: &mut H, pick: Collector, found: &mut Found) {
    match pick {
        Collector::Locate => crate::locate_pick::arm(st(h), "boss", Some("Block")),
        Collector::Text => {
            if h.state().state.sketch_ui.text.is_none() {
                st(h).start_text_profile();
                h.run_steps(2);
            }
            pick_collectors::activate(st(h), pick);
            st(h).sketch_ui.text.as_mut().expect("the form").picking = true;
        }
        _ => pick.arm_as_its_button(st(h)),
    }
    // Far more than the one frame of grace: only its control keeps it alive.
    h.run_steps(5);
    found.want(pick.armed(&h.state().state), h, &format!("{pick:?}: its page draws its control, which says so"));
}

fn none_armed(h: &H) -> bool {
    let s = &h.state().state;
    !ALL.into_iter().any(|c| c.of_a_page() && c.armed(s))
}

const DOORS: [Way; 7] = [
    ("another operation", |h| open(h, op("Contour2"))),
    ("the page of a tool", |h| open(h, UiTarget::Tool("EM-0600-4FL".into()))),
    ("Close", |h| st(h).close_property_editor()),
    ("the start page", |h| crate::egui_app::home::open(st(h))),
    ("Properties closed", |h| super::super::super::menu_acts::pick_panel(h, "Properties")),
    ("AI Chat in front", |h| super::super::super::menu_acts::pick_panel(h, "AI Chat")),
    ("a new document", |h| st(h).pending.push_back(CommandKind::NewDocument)),
];

/// Every pick over every door that takes its control off the screen.
#[test]
fn every_pick_ends_with_its_control() {
    let mut found = Found::default();
    for pick in ALL.into_iter().filter(|c| c.of_a_page()) {
        for (what, door) in DOORS {
            let mut h = stage(pick);
            st(&mut h).machines_pane.user_dir = Some(None);
            arm(&mut h, pick, &mut found);
            let tab = h.state().state.document_id();
            door(&mut h);
            h.run_steps(3);
            if pick == Collector::Locate && what == "Close" {
                // Close goes to the page of the setup, and that one has the form too.
                let form = h.query_by_label("Workholding group").is_some() && h.state().state.setup_groups.is_open(crate::setup_groups::HomeGroup::Workholding);
                found.want(form && pick.armed(&h.state().state), &h, "Locate goes on: its form is still there");
                continue;
            }
            found.want(none_armed(&h), &h, &format!("{pick:?} after {what}"));
            if h.state().state.document_id() != tab {
                st(&mut h).pending.push_back(CommandKind::ActivateDocument(tab));
                h.run_steps(3);
                assert_eq!(h.state().state.document_id(), tab);
                found.want(none_armed(&h), &h, &format!("{pick:?} back on its tab after {what}"));
            }
        }
        if let Some((kind, _, other)) = groups_of(pick) {
            let mut h = stage(pick);
            arm(&mut h, pick, &mut found);
            show_group(&mut h, kind, other);
            found.want(none_armed(&h), &h, &format!("{pick:?} behind another group of its page"));
        }
    }
    found.none();
}

/// What happens to the thing itself: deleted, and the delete undone; another
/// setup active. A pick is armed only while its control is drawn for the same
/// thing, and an undo arms nothing.
#[test]
fn a_pick_does_not_outlive_its_thing() {
    let mut found = Found::default();
    for pick in ALL.into_iter().filter(|c| c.of_a_page()) {
        let (_, thing) = page_of(pick);
        let mut h = stage(pick);
        arm(&mut h, pick, &mut found);
        st(&mut h).pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
        h.run_steps(3);
        if matches!(page_of(pick).0, UiTarget::Wcs | UiTarget::Stock) {
            found.want(none_armed(&h), &h, &format!("{pick:?}: the page is of the setup that is active"));
        }
        if thing == "Stock" {
            continue;
        }
        let mut h = stage(pick);
        if matches!(thing, "Setup1" | "Block") {
            // A setup or a model that an operation uses is not deleted.
            for name in ["Contour1", "Contour2"] {
                st(&mut h).pending.push_back(CommandKind::DeleteByName(name.into()));
            }
            h.run_steps(3);
        }
        arm(&mut h, pick, &mut found);
        let delete = if thing == "Setup1" { CommandKind::DeleteSetup(thing.into()) } else { CommandKind::DeleteByName(thing.into()) };
        let steps = h.state().state.history.done_len();
        st(&mut h).pending.push_back(delete);
        h.run_steps(4);
        found.want(h.state().state.history.done_len() == steps + 1, &h, &format!("{pick:?}: {thing} is deleted"));
        found.want(none_armed(&h), &h, &format!("{pick:?} after its {thing} is deleted"));
        st(&mut h).pending.push_back(CommandKind::Undo);
        h.run_steps(4);
        found.want(none_armed(&h), &h, &format!("{pick:?} after the undo of the delete"));
    }
    found.none();
}

/// What keeps a pick: nothing, an undo and a redo, another look at the part, a
/// Generate, a new label of the operation, the same page again.
#[test]
fn a_pick_stays_while_its_control_is_drawn() {
    let acts: [Way; 6] = [
        ("time", |h| h.run_steps(10)),
        ("another look", |h| st(h).pending.push_back(CommandKind::FrameAll)),
        ("undo", |h| st(h).pending.push_back(CommandKind::Undo)),
        ("redo", |h| st(h).pending.push_back(CommandKind::Redo)),
        ("Generate", |h| st(h).pending.push_back(CommandKind::GenerateOperation("Contour2".into()))),
        ("a new label", |h| st(h).pending.push_back(CommandKind::RenameOperation { name: "Contour1".into(), label: "Rough".into() })),
    ];
    let mut found = Found::default();
    for pick in ALL.into_iter().filter(|c| c.of_a_page()) {
        let mut h = stage(pick);
        st(&mut h).pending.push_back(CommandKind::SetWcs { pos: [3.0, 0.0, 30.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        h.run_steps(3);
        arm(&mut h, pick, &mut found);
        for (what, act) in acts {
            act(&mut h);
            h.run_steps(3);
            // The page reads an operation again after an undo, a redo and a step,
            // and its start or exit pick stops with that (`op_draft`).
            if pick == Collector::StartExit && !pick.armed(&h.state().state) && !matches!(what, "time" | "another look") {
                arm(&mut h, pick, &mut found);
            }
            found.want(pick.armed(&h.state().state), &h, &format!("{pick:?} after {what}"));
        }
        let page = h.state().state.pane_target();
        open(&mut h, page);
        found.want(pick.armed(&h.state().state), &h, &format!("{pick:?} on the same page again"));
    }
    found.none();
}

/// The picks that write into the draft of an operation: they collect while their
/// button is on its page, and leaving it for the stock or another operation ends
/// them by the one rule, with its line and without their highlight.
#[test]
fn a_pick_of_a_left_operation_says_that_it_ended() {
    let mut found = Found::default();
    for pick in [Collector::TiltFace, Collector::WireSync] {
        for target in [UiTarget::Stock, op("Contour2")] {
            let mut h = stage(pick);
            // An edit that waits would be applied on the way out, and its line stays.
            let name = page_of(pick).1;
            st(&mut h).apply_operation_params(name);
            h.run_steps(4);
            arm(&mut h, pick, &mut found);
            st(&mut h).hover_mesh = Some(camcraft_app::geometry::Triangle::new(Point3::ZERO, Point3::ZERO, Point3::ZERO));
            open(&mut h, target.clone());
            let s = &h.state().state;
            let want = format!("The pick of {} ended: its page does not draw its button now.", pick.noun());
            found.want(none_armed(&h) && s.hover_mesh.is_none() && s.status == want, &h, &format!("{pick:?} left for {target:?}"));
        }
    }
    found.none();
}

/// Without a window: another project in the same tab, before any frame.
#[test]
fn no_pick_goes_into_another_document() {
    for pick in ALL.into_iter().filter(|c| c.of_a_page()) {
        let mut s = State::new();
        crate::actions::target(&mut s, page_of(pick).0);
        pick.arm_as_its_button(&mut s);
        pick_home::end_left(&mut s);
        assert!(pick.armed(&s), "{pick:?}");
        s.adopt_loaded_document(camcraft_app::project::LoadedDocument::blank());
        pick_home::end_left(&mut s);
        assert!(!pick.armed(&s), "{pick:?} in the opened project");
    }
}

/// Measure writes nothing: it goes along from page to page, and stays without
/// the properties. A pick that ends takes its highlight along.
#[test]
fn measure_goes_along_and_an_ended_pick_leaves_no_highlight() {
    let mut h = job();
    Collector::Measure.arm_as_its_button(st(&mut h));
    for target in [UiTarget::Wcs, UiTarget::Stock, op("Contour2")] {
        open(&mut h, target);
        assert!(Collector::Measure.armed(&h.state().state));
    }
    super::super::super::menu_acts::pick_panel(&mut h, "Properties");
    h.run_steps(3);
    assert!(Collector::Measure.armed(&h.state().state));

    let mut s = State::new();
    crate::actions::target(&mut s, UiTarget::Wcs);
    Collector::WcsCircle.arm_as_its_button(&mut s);
    s.hover_mesh = Some(camcraft_app::geometry::Triangle::new(Point3::ZERO, Point3::ZERO, Point3::ZERO));
    // The shell asks this before the dock, so before the view takes a click.
    crate::axis_pick::disarm_all(&mut s);
    assert!(!Collector::WcsCircle.armed(&s) && s.hover_mesh.is_none());
}

/// The page of a setup that is not active draws no pick button. Its one button makes
/// it active, and then three clicks in the view give its three points.
#[test]
fn three_points_of_an_inactive_setup_start_after_its_activate_button() {
    let mut h = job();
    open(&mut h, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    let s = st(&mut h);
    s.hidden_paths.push("Contour1".into());
    s.pending.push_back(CommandKind::FrameAll);
    h.run_steps(3);
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup1"), "the input state");
    assert!(h.query_by_label("Axes").is_none(), "no way to turn a setup that is not active");
    press(&mut h, "Activate Setup2");
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
    open(&mut h, UiTarget::Wcs);
    press(&mut h, "Advanced: Work zero");
    choose(&mut h, "Axes", "Points");
    crate::points_pick::arm(st(&mut h), "Setup2");
    h.run_steps(4);
    let count = |h: &H| h.state().state.points_pick.as_ref().map(|d| d.picks.len());
    let click = |h: &mut H, at: [f64; 3]| {
        let at = px(&h.state().state, at);
        interact::pick_at(st(h), at, Mods::default());
        h.run_steps(3);
    };
    for (n, at) in [[0.0, 0.0, 30.0], [60.0, 0.0, 30.0], [60.0, 60.0, 30.0]].into_iter().enumerate() {
        click(&mut h, at);
        assert_eq!(count(&h), Some(n + 1), "{}", h.state().state.status);
    }
}
