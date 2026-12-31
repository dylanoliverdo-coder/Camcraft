//! What the pages of before said between their fields is never behind a fold of the
//! setup page: it stands one time in its group, and the header has no tick beside it. A
//! folded group says it by its mark, and the row in Issues.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, DeleteEntity, InsertPlate, PlatePlacement};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;

use super::super::*;
use super::{home, value, H};
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::setup_home::checklist;
use crate::setup_groups::HomeGroup;
use crate::state::SetupPage;

fn st(h: &mut H) -> &mut State {
    &mut h.state_mut().state
}

/// The page of the setup with each group folded.
fn folded(h: &mut H) {
    st(h).setup_groups.all_more = false;
    let name = camcraft_app::setup::active(&h.state().state.world).unwrap_or_default();
    crate::actions::target(st(h), UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(3);
    for g in HomeGroup::ALL {
        st(h).setup_groups.set_open(g, false);
    }
    h.run_steps(3);
    assert!(HomeGroup::ALL.iter().all(|g| !h.state().state.setup_groups.is_open(*g)), "the input state: all folded");
}

/// `words` stand one time in the open group, and not under the folded header; the header of
/// `group` has no tick.
fn said(h: &mut H, group: HomeGroup, title: &str, words: &str) {
    said_in(h, group, title, None, words);
}

/// [`said`], and one time with the fold `inner` behind "Advanced" open and closed.
fn said_in(h: &mut H, group: HomeGroup, title: &str, inner: Option<&str>, words: &str) {
    folded(h);
    // In the page: the status line and a toast can say it too.
    let count = |h: &H| {
        let page = h.state().dock.rect_of(&Tab::Properties).expect("the pane");
        h.query_all_by_label_contains(words).filter(|n| page.x_range().contains(n.rect().center().x)).count()
    };
    assert_eq!(count(h), 0, "{title}, folded: the header has the mark and Issues the row: {words}");
    assert!(!value(h, title).starts_with("set "), "{title}: a tick beside {words:?}: {}", value(h, title));
    st(h).setup_groups.set_open(group, true);
    h.run_steps(3);
    assert_eq!(count(h), 1, "{title}, open: {words}");
    st(h).setup_groups.toggle_more(group);
    h.run_steps(3);
    assert_eq!(count(h), 1, "{title}, with Advanced: {words}");
    for turn in ["first", "second"].into_iter().take(if inner.is_some() { 2 } else { 0 }) {
        let fold = inner.expect("a fold");
        h.get_by_label(fold).scroll_to_me();
        h.run_steps(3);
        h.get_by_label(fold).click();
        h.run_steps(4);
        assert_eq!(count(h), 1, "{title}, {fold} after the {turn} click: {words}");
        assert!(!value(h, title).starts_with("set "), "{title}, {fold}");
    }
    st(h).setup_groups.toggle_more(group);
}

/// The state of a zero that nothing is wrong with: a tick, and no line.
fn quiet(h: &mut H, title: &str, words: &str) {
    folded(h);
    assert_eq!(h.query_all_by_label_contains(words).count(), 0, "{title}: {words}");
    assert!(value(h, title).starts_with("set "), "{title}: {}", value(h, title));
}

#[test]
fn what_is_wrong_with_a_zero_is_on_the_folded_page() {
    let mut h = home(ShellUi::seeded());
    let zero = |h: &mut H, [roll_deg, yaw_deg]: [f64; 2], flip: [bool; 3]| {
        st(h).run(CommandKind::SetWcsFlip { flip: [false; 3] });
        st(h).run(CommandKind::SetWcs { pos: [0.0; 3], roll_deg, pitch_deg: 0.0, yaw_deg });
        st(h).run(CommandKind::SetWcsFlip { flip });
        h.run_steps(2);
    };
    let at = (HomeGroup::WorkZero, "Work zero");
    const X: [bool; 3] = [true, false, false];
    const NONE: [bool; 3] = [false; 3];
    zero(&mut h, [0.0, 0.0], NONE);
    quiet(&mut h, at.1, "Bake mode");
    zero(&mut h, [15.0, 0.0], X);
    assert!(st(&mut h).wcs_flip_refusal().is_some(), "the input state");
    said_in(&mut h, at.0, at.1, Some("Quarter turns"), "The post refuses this flip");
    said(&mut h, at.0, at.1, "tilted off machine Z and generation will refuse it");
    zero(&mut h, [0.0, 0.0], X);
    assert_eq!(st(&mut h).wcs_flip_refusal(), None, "the input state");
    said_in(&mut h, at.0, at.1, Some("Quarter turns"), "The posted program is mirrored");
    zero(&mut h, [0.0, 90.0], NONE);
    said(&mut h, at.0, at.1, "Bake mode:");
    zero(&mut h, [0.0, 0.0], NONE);
    for gone in ["Bake mode", "mirrored", "refuses this flip", "tilted off"] {
        quiet(&mut h, at.1, gone);
    }
}

/// A project that names a post which this version does not have: the page says so in
/// full, and there is no tick.
#[test]
fn a_post_that_is_gone_is_named_on_the_page() {
    let mut old = ShellUi::seeded().state;
    old.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    old.run(CommandKind::SelectPostNamed("Haas".into()));
    let text = camcraft_app::project::save_text(&old.world).expect("saved");
    assert!(text.contains("Haas"), "the input state: {}", *old.status);
    let mut sh = ShellUi::blank();
    sh.state.adopt_loaded_document(camcraft_app::project::load_document_text(&text.replace("Haas", "Old post")).expect("it opens"));
    let post = camcraft_app::setup_mount::post_of(&sh.state.world, camcraft_app::setup::active(&sh.state.world).as_deref());
    assert_eq!(post, camcraft_app::schema::PostRef::Named("Old post".into()), "the input state");
    let mut h = home(sh);
    said(&mut h, HomeGroup::Machine, "Machine", "Post Old post (built-in, missing)");
    st(&mut h).setup_groups.set_open(HomeGroup::Machine, true);
    h.run_steps(3);
    // The row can cut the middle of a long name, never the "missing".
    assert!(h.query_all_by_label_contains("missing)").count() >= 2, "the row of the post has it too");
}

/// A profile that hangs over the stock.
#[test]
fn a_profile_off_the_stock_is_named_on_the_folded_page() {
    let mut h = dxf_profile::stock_only();
    dxf_profile::place(&mut h, dxf_profile::bytes("plate.dxf", Some(4)), None);
    h.run_steps(3);
    said_in(&mut h, HomeGroup::Stock, "Stock", Some("Profiles"), "profile 'plate' extends 30 mm off the stock top");
}

/// A raw-stock mark on a model that moved since: the post judges the model as the part.
#[test]
fn a_void_raw_stock_mark_is_named_on_the_folded_page() {
    let mut h = home(ShellUi::seeded());
    let s = st(&mut h);
    let casting = camcraft_app::geometry::cube(Point3::new(-30.0, -30.0, -10.0), Point3::new(30.0, 30.0, 20.0));
    s.history.execute(&s.world, camcraft_app::commands::ImportModel::from_mesh("casting", casting));
    let shape = camcraft_app::stock::StockShape::FromModel { source: "casting".into() };
    s.run(CommandKind::SetStockPose { shape, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    s.run(CommandKind::SetRawStockOnly(true));
    let words = "the raw-stock-only mark on 'casting' no longer matches the model";
    let ctx = camcraft_app::setup::active(&s.world);
    assert_eq!(camcraft_app::stock_source::void_note_of(&s.world, ctx.as_deref()), None, "the input state");
    s.run(CommandKind::MoveModel { name: "casting".into(), pos: [7.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    said(&mut h, HomeGroup::Stock, "Stock", words);
}

/// A stock that is turned so that the simulation cannot cut it.
#[test]
fn a_tilted_stock_is_named_on_the_folded_page() {
    let mut h = home(ShellUi::seeded());
    let s = st(&mut h);
    let rot = camcraft_app::commands::from_euler_degrees([0.0, 20.0, 0.0]).expect("a turn");
    let shape = camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    s.run(CommandKind::SetStockPose { shape, pos: [0.0; 3], rot });
    said_in(&mut h, HomeGroup::Stock, "Stock", Some("Position and rotation"), crate::state::SIM_NOTE_TILTED);
}

/// A post with fewer work offsets than the one that the setup has: the words of the post
/// gate, with the fold open and closed.
#[test]
fn an_offset_that_the_post_does_not_have_is_named_on_the_folded_page() {
    let mut h = home(ShellUi::seeded());
    let s = st(&mut h);
    let max = |s: &State| camcraft_app::setup::work_offset_names(&s.world, camcraft_app::setup::active(&s.world).as_deref()).max;
    let mut with = |fits: fn(u32) -> bool| {
        let post = camcraft_app::posting::BUILTINS.iter().map(|(n, _)| *n).find(|n| {
            s.run(CommandKind::SelectPostNamed((*n).to_owned()));
            fits(max(s))
        });
        post.expect("a post").to_owned()
    };
    let _ = with(|n| n >= 9);
    let few = with(|n| n == 6);
    let _ = with(|n| n >= 9);
    s.run(CommandKind::SetDocumentWorkOffset { slot: Some(8) });
    quiet(&mut h, "Work zero", "uses work offset 9");
    st(&mut h).run(CommandKind::SelectPostNamed(few));
    assert!(!camcraft_app::setup_offsets::range_problems(&h.state().state.world).is_empty(), "the input state: the post refuses it");
    said(&mut h, HomeGroup::WorkZero, "Work zero", "uses work offset 9, but its post");
}

/// The setup takes what the one before it leaves, and nobody knows yet what that is.
#[test]
fn a_stock_that_is_not_known_yet_has_no_tick() {
    use camcraft_app::setup_stock::StockSource;
    let mut sh = ShellUi::blank();
    sh.state = crate::egui_app::suites::setup_stock_tests::two_setups();
    sh.state.machines_pane.user_dir = Some(None);
    sh.state.run(CommandKind::SetSetupStockSource { setup: "Setup2".into(), source: StockSource::FromPrevious });
    let mut h = home(sh);
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some("Setup2"), "the input state");
    said(&mut h, HomeGroup::Stock, "Stock", "Incoming stock not known yet: Face2");
    st(&mut h).run(CommandKind::GenerateOperation("Face2".into()));
    st(&mut h).settle();
    quiet(&mut h, "Stock", "Incoming stock not known yet");
    assert!(value(&h, "Stock").contains("As Setup1 leaves it"), "{}", value(&h, "Stock"));
}

/// Two setups with one work offset: the "!" of the later one says what it is about. No
/// group has a "!" with no text on the page.
#[test]
fn an_exclamation_mark_says_why() {
    let mut h = home(ShellUi::seeded());
    let s = st(&mut h);
    s.run(CommandKind::CreateSetup { name: Some("Setup1".into()), datum_from: None });
    s.run(CommandKind::AddSetup { carry: true });
    said(&mut h, HomeGroup::WorkZero, "Work zero", "Setup1 and Setup2 both post work offset");
    st(&mut h).run(CommandKind::ActivateSetup(Some("Setup1".into())));
    quiet(&mut h, "Work zero", "both post work offset");
    // Nobody placed the zero of a setup with an operation.
    let zero = camcraft_app::setup::wcs_entity_name(&h.state().state.world, Some("Setup1"));
    st(&mut h).run(CommandKind::DeleteByName(zero));
    said(&mut h, HomeGroup::WorkZero, "Work zero", "the work zero is still the model origin - see Issues");
}

/// Two tools of the setup with one number.
#[test]
fn a_clash_of_tool_numbers_is_named_on_the_folded_page() {
    let mut h = home(ShellUi::seeded());
    let s = st(&mut h);
    let first = model::operation_of(&s.world, &model::find_by_name(&s.world, "Contour1").expect("the seed")).expect("an operation");
    let tool = model::tool_of(&s.world, &model::find_by_name(&s.world, &first.tool).expect("its tool")).expect("a tool");
    for name in ["Seven", "Seven too"] {
        s.history.execute(&s.world, AddTool::new(&s.world, name, tool.clone()).expect("tool"));
        s.history.execute(&s.world, CreateOperation::new(&s.world, &format!("Cut {name}"), name, first.src.clone(), first.params.clone()).expect("op"));
        // No command gives two tools one number; a project of an older version can.
        let e = model::find_by_name(&s.world, name).expect("the tool");
        e.entity_view(&s.world).set(camcraft_app::schema::ToolDef { tool: tool.clone(), number: Some(7) });
    }
    s.doc_version += 1;
    h.run_steps(3);
    let used: Vec<String> = ["Seven", "Seven too"].map(str::to_owned).into();
    let why = camcraft_app::tool_numbers::clash(&h.state().state.world, &used).expect("the input state: a clash");
    said(&mut h, HomeGroup::Tools, "Tools", &why);
}

/// A plate in a job with an operation, no stock and no part: no check can judge it, so
/// the group has no tick. With a stock it has.
#[test]
fn a_plate_that_nothing_can_judge_has_no_tick() {
    let mut sh = ShellUi::seeded();
    let s = &mut sh.state;
    let params = camcraft_app::plate::preset("12 x 12 in").expect("preset").params();
    let below = Location { pos: Point3::new(-152.4, -152.4, -200.0), ..Default::default() };
    s.history.execute(&s.world, InsertPlate::new(&s.world, &params, None, PlatePlacement::At(below)).expect("a plate"));
    s.doc_version += 1;
    let ctx = camcraft_app::setup::active(&s.world);
    let unjudged = |s: &State| camcraft_app::fixture_stack::unjudged(&s.world).len();
    assert_eq!(unjudged(s), 0, "the input state: a stock");
    assert_ne!(checklist::workholding(s, ctx.as_deref()).0, Check::None, "it holds a plate");
    let bodies: Vec<String> = model::named_entities(&s.world)
        .into_iter()
        .filter(|(_, e)| model::is_stock(&s.world, e) || (model::is_model(&s.world, e) && !model::is_fixture(&s.world, e)))
        .map(|(n, _)| n)
        .collect();
    for name in bodies {
        s.history.execute(&s.world, DeleteEntity::new(&s.world, &name).expect("gone"));
    }
    s.doc_version += 1;
    assert_eq!(unjudged(s), 1, "the input state: no stock and no part");
    assert_eq!(checklist::workholding(s, ctx.as_deref()).0, Check::Issue);
}

/// The end of a header line that is cut stands on its hover.
#[test]
fn a_cut_header_line_is_whole_on_its_hover() {
    let mut h = home(ShellUi::seeded());
    st(&mut h).run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    folded(&mut h);
    let ctx = camcraft_app::setup::active(&h.state().state.world);
    let line = checklist::work_zero(&h.state().state, ctx.as_deref()).1;
    let hover = |h: &mut H| {
        let at = h.get_by_label("Work zero group").rect().center();
        h.hover_at(at);
        h.run_steps(60);
        h.query_all_by_label_contains(&format!("{line}\n")).count()
    };
    let wide = hover(&mut h);
    let pane = h.state().dock.rect_of(&Tab::Properties).expect("the pane").width();
    // The pane of the default window cuts this line when it is long; a line that fits
    // is not said two times.
    let mut long = home(ShellUi::seeded());
    st(&mut long).run(CommandKind::SetWcs { pos: [1234.567, 2345.678, 3456.789], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    folded(&mut long);
    let ctx = camcraft_app::setup::active(&long.state().state.world);
    let line = checklist::work_zero(&long.state().state, ctx.as_deref()).1;
    let at = long.get_by_label("Work zero group").rect().center();
    long.hover_at(at);
    long.run_steps(60);
    let cut = long.query_all_by_label_contains(&line).count();
    assert!(cut >= 1, "pane {pane}: {line:?} is on no hover (the short one: {wide})");
}

/// A vise that stands off the stock: the hold is on the folded page, its button in the
/// group. The seat takes the line away.
#[test]
fn the_hold_of_a_vise_is_on_the_folded_page() {
    use camcraft_app::commands::{InsertVise, SetStock, VisePlacement};
    use crate::egui_app::fixture_says::PUT_IN_VISE;
    let mut h = home(ShellUi::seeded());
    st(&mut h).run(CommandKind::AddSetup { carry: false });
    let setup = camcraft_app::setup::active(&h.state().state.world).expect("a setup");
    let state = st(&mut h);
    let shape = camcraft_app::stock::StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 };
    state.history.execute(&state.world, SetStock::new(&state.world, shape, Location::default()).expect("stock"));
    let vise = camcraft_app::vise::size("125 mm").expect("125 mm").half_open().with_opening(60.0);
    let low = Location { pos: Point3::new(0.0, 30.0, -4.0), ..Location::default() };
    state.history.execute(&state.world, InsertVise::new(&state.world, &vise, Some(&setup), VisePlacement::At(low)).expect("a vise"));
    state.doc_version += 1;
    h.run_steps(2);
    let at = (HomeGroup::Workholding, "Workholding", "starts 4.000 mm over its floor");
    said(&mut h, at.0, at.1, at.2);
    h.get_by_label(PUT_IN_VISE).click();
    h.run_steps(4);
    quiet(&mut h, at.1, at.2);
}

/// "Stock" on the row of a vise goes to the Stock row of the Browser: the row that is
/// marked is what Delete acts on, not the thing that was selected before.
#[test]
fn the_way_from_a_vise_to_the_stock_marks_the_stock() {
    let mut h = home(ShellUi::seeded());
    st(&mut h).run(CommandKind::AddSetup { carry: false });
    let setup = camcraft_app::setup::active(&h.state().state.world).expect("a setup");
    let state = st(&mut h);
    let shape = camcraft_app::stock::StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 };
    state.run(CommandKind::SetStockPose { shape, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    let vise = camcraft_app::vise::size("125 mm").expect("125 mm").half_open();
    state.run(CommandKind::InsertBuiltinVise { setup: Some(setup.clone()), params: vise, fit_stock: true, pos: [0.0; 3], yaw_deg: 0.0 });
    crate::actions::target(st(&mut h), UiTarget::SetupNode(setup.clone(), SetupPage::Fixtures));
    let name = camcraft_app::fixture::tagged(&h.state().state.world, Some(&setup))[0].0.clone();
    st(&mut h).run(CommandKind::Select(Some(name.clone())));
    h.run_steps(3);
    let page = h.state().dock.rect_of(&Tab::Properties).expect("the pane");
    let stock = h.query_all_by_label("Stock").map(|n| n.rect()).find(|r| page.contains(r.center())).expect("the button").center();
    h.drag_at(stock);
    h.drop_at(stock);
    h.run_steps(4);
    assert_eq!(h.state().state.ui_target, UiTarget::Stock);
    let marked = h.state().state.selected_names();
    assert!(!marked.contains(&name) && marked == [camcraft_app::setup::stock_entity_name(&h.state().state.world, Some(&setup))], "{marked:?}");
}
