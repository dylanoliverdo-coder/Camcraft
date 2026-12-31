//! #3196: the Stock page's "Face to size" group adds a Face on the stock
//! from numbers through one undoable `FaceToSize`; with "Set the stock to
//! this box" ticked the same undo step takes the box back too.
//! Provenance: our own page law.

use super::*;

use crate::egui_app::stock_face_to_size::{APPLY, GROUP, SET_STOCK};
use camcraft_app::commands::FaceToSizeSpec;
use camcraft_app::operation::SrcRef;

fn stock_page() -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    harness
}

fn face_src(st: &State, name: &str) -> Option<SrcRef> {
    let e = camcraft_app::model::find_by_name(&st.world, name)?;
    camcraft_app::model::operation_of(&st.world, &e).map(|o| o.src)
}

#[test]
fn the_stock_page_adds_a_face_to_size_as_one_undo_step() {
    let mut h = stock_page();
    for label in [GROUP, APPLY, SET_STOCK, "Top Z", "Final Z", "Depth per pass", "Stepover", "Climb cut"] {
        assert!(h.query_all_by_label(label).next().is_some(), "the group shows {label}");
    }
    let before = h.state().state.history.done_len();
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert_eq!(face_src(st, "Face to size"), Some(SrcRef::Stock), "a Face on the stock: {}", st.status);
    assert_eq!(st.history.done_len(), before + 1, "one history step");
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(face_src(st, "Face to size"), None, "the undo takes the Face back");
}

/// #8203: the button writes the depth per pass, the stepover, the feed and
/// the plunge feed of its draft into their own fields of the new Face.
/// The draft's four values differ, so two of them that change places on
/// the way (`FaceToSizeSpec::new` takes them by position) turn this red.
#[test]
fn add_face_to_size_writes_the_drafts_passes_and_feeds_into_their_own_fields() {
    let mut h = stock_page();
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &h.state().state;
    let e = camcraft_app::model::find_by_name(&st.world, "Face to size").expect("the Face is made");
    let op = camcraft_app::model::operation_of(&st.world, &e).expect("an operation");
    let tool = camcraft_app::model::find_by_name(&st.world, &op.tool)
        .and_then(|t| camcraft_app::model::tool_of(&st.world, &t))
        .expect("the Face's tool");
    // The draft: 0.5 mm per pass, 70 % of the tool as the stepover, and
    // #9636: the feed of the tool, a quarter of it to plunge.
    let stepover_draft = (tool.diameter * 0.7 * 100.0).round() / 100.0;
    let OpParams::Face { stepdown, stepover, feed, plunge_feed, .. } = op.params else {
        panic!("a Face: {:?}", op.params);
    };
    let its = tool.feed.min(1200.0);
    let quarter = (0.25 * its).floor();
    let drafted = [0.5, stepover_draft, its, quarter];
    for (i, a) in drafted.iter().enumerate() {
        assert!(drafted[i + 1..].iter().all(|b| (a - b).abs() > 1e-9), "the four draft values differ: {drafted:?}");
    }
    assert_eq!(stepdown, Some(0.5), "the depth per pass");
    assert_eq!(stepover, stepover_draft, "the stepover");
    assert_eq!(feed, its, "the cutting feed");
    assert_eq!(plunge_feed, quarter, "the plunge feed");
}

#[test]
fn face_to_size_with_a_ticked_box_sets_the_stock_in_the_same_undo_step() {
    let mut h = stock_page();
    let st = &mut h.state_mut().state;
    let held = camcraft_app::model::stock_world_aabb(&st.world);
    let tool = camcraft_app::model::named_entities(&st.world)
        .into_iter()
        .find(|(_, e)| camcraft_app::model::is_tool(&st.world, e))
        .map(|(n, _)| n)
        .expect("the seed has a tool");
    st.pending.push_back(CommandKind::FaceToSize(FaceToSizeSpec::new(
        Some("FTS".into()),
        tool,
        Some([90.0, 70.0, 30.0]),
        40.0,
        39.0,
        0.5,
        1.0,
        true,
        1000.0,
        200.0,
    )));
    st.drain_actions();
    let b = camcraft_app::model::stock_world_aabb(&st.world).expect("stock");
    assert!((b.max.z - 40.0).abs() < 1e-9 && (b.max.x - b.min.x - 90.0).abs() < 1e-9, "the box, top at Z40: {b:?} {}", st.status);
    assert_eq!(face_src(st, "FTS"), Some(SrcRef::Stock));
    assert!(st.history.undo(&st.world));
    assert_eq!(face_src(st, "FTS"), None);
    assert_eq!(camcraft_app::model::stock_world_aabb(&st.world), held, "the same undo puts the old stock back");
}

#[test]
fn a_refused_face_to_size_names_the_number_and_adds_nothing() {
    let mut h = stock_page();
    let st = &mut h.state_mut().state;
    let before = st.history.done_len();
    st.pending.push_back(CommandKind::FaceToSize(FaceToSizeSpec::new(
        None,
        String::new(),
        Some([90.0, 70.0, 30.0]),
        0.0,
        0.0,
        0.5,
        1.0,
        true,
        1000.0,
        200.0,
    )));
    st.drain_actions();
    assert!(st.status.contains("below the top Z"), "{}", st.status);
    assert_eq!(st.history.done_len(), before, "nothing entered the history");
}

fn field(h: &Harness<'static, ShellUi>, label: &str) -> String {
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).value().unwrap_or_default()
}

type Page = Harness<'static, ShellUi>;

fn pick(h: &mut Page, tool: &str) {
    h.get_by_label("Facing tool").click();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::Button, tool).click();
    h.run_steps(2);
}

fn type_in(h: &mut Page, label: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
}

/// The page with the mill A-SLOW (S4000 F400) picked, and A-SLOWER (F200) beside it.
fn page_with_two_mills() -> Page {
    let mut h = stock_page();
    let st = &mut h.state_mut().state;
    let slow = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let slow = camcraft_app::tools::Tool { rpm: 4000.0, feed: 400.0, cutting: Vec::new(), ..slow };
    st.pending.push_back(CommandKind::AddTool { name: "A-SLOW".into(), tool: slow.clone() });
    st.pending.push_back(CommandKind::AddTool { name: "A-SLOWER".into(), tool: camcraft_app::tools::Tool { feed: 200.0, ..slow } });
    h.run_steps(2);
    h.get_by_label("Facing tool").scroll_to_me();
    h.run();
    pick(&mut h, "A-SLOW");
    assert_eq!(shown(&h), (400.0, 100.0));
    h
}

/// The feed and the plunge feed that the group shows.
fn shown(h: &Page) -> (f64, f64) {
    let of = |label: &str| field(h, label).split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(f64::NAN);
    (of("Feed"), of("Plunge feed"))
}

/// #9636: the group shows the feeds of the tool that it names. A feed that the user
/// types stays with another tool, and the other one follows.
#[test]
fn a_typed_feed_stays_and_the_other_one_follows_the_tool() {
    let mut h = page_with_two_mills();
    type_in(&mut h, "Feed", "350");
    assert_eq!(shown(&h), (350.0, 87.0));
    pick(&mut h, "A-SLOWER");
    assert_eq!(shown(&h), (350.0, 50.0));
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &h.state().state;
    let e = camcraft_app::model::find_by_name(&st.world, "Face to size").unwrap_or_else(|| panic!("{}", st.status));
    let op = camcraft_app::model::operation_of(&st.world, &e).expect("an operation");
    let OpParams::Face { feed, plunge_feed, .. } = op.params else { panic!("a Face: {:?}", op.params) };
    assert_eq!((op.tool.as_str(), feed, plunge_feed), ("A-SLOWER", 350.0, 50.0), "what the group showed");
}

/// The number that is shown already is the word of the user when he types it.
#[test]
fn the_shown_number_that_is_typed_again_stays() {
    for (label, text, after) in [("Feed", "400", (400.0, 50.0)), ("Plunge feed", "100", (200.0, 100.0))] {
        let mut h = page_with_two_mills();
        type_in(&mut h, label, text);
        assert_eq!(shown(&h), (400.0, 100.0), "{label}");
        pick(&mut h, "A-SLOWER");
        assert_eq!(shown(&h), after, "{label}");
    }
}

/// #9696: another tool on the open page shows the feeds that the command gives: 400 is no
/// number of the new tool, and 200 is.
#[test]
fn another_tool_on_the_page_brings_the_feeds_of_the_command() {
    let mut h = page_with_two_mills();
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    let feeds = |p: &OpParams| match p {
        OpParams::Face { feed, plunge_feed, .. } => (*feed, *plunge_feed),
        other => panic!("a Face: {other:?}"),
    };
    let name = st.op_ui.name.clone();
    assert_eq!((name.as_str(), feeds(&st.op_ui.params)), ("Face to size", (400.0, 100.0)), "its page is open");
    st.put_tool_in_draft("A-SLOWER");
    assert_eq!(feeds(&st.op_ui.params), (200.0, 50.0));
    st.history.execute(&st.world, camcraft_app::commands::EditOperationLinks::new(&st.world, &name, Some("A-SLOWER"), None).expect("tool"));
    let e = camcraft_app::model::find_by_name(&st.world, &name).expect("the Face");
    let op = camcraft_app::model::operation_of(&st.world, &e).expect("an operation");
    assert_eq!(feeds(&op.params), (200.0, 50.0), "the command");
}

/// In inches the group shows a rounded number: what the user commits is the feed, not the number
/// of the tool behind it. That one, 395.55, reads 15.57 too.
#[test]
fn an_inch_text_in_the_group_is_the_feed() {
    let mut h = page_with_two_mills();
    let set = |h: &mut Page, feed: f64| {
        let st = &mut h.state_mut().state;
        let e = camcraft_app::model::find_by_name(&st.world, "A-SLOW").expect("tool");
        let tool = camcraft_app::tools::Tool { feed, ..camcraft_app::model::tool_of(&st.world, &e).expect("tool") };
        st.history.execute(&st.world, camcraft_app::commands::ChangeTool::new(&st.world, "A-SLOW", tool).expect("edit"));
        st.doc_version += 1;
        h.run_steps(2);
    };
    set(&mut h, 395.55);
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    assert_eq!(shown(&h), (15.57, 3.86));
    type_in(&mut h, "Feed", "15.570");
    type_in(&mut h, "Plunge feed", "3.860");
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let feeds = |h: &Page| {
        let st = &h.state().state;
        let e = camcraft_app::model::find_by_name(&st.world, "Face to size").unwrap_or_else(|| panic!("{}", *st.status));
        camcraft_app::open_feeds::pair(&camcraft_app::model::operation_of(&st.world, &e).expect("an operation").params).expect("a Face")
    };
    let near = |(f, d): (f64, f64)| (f - 395.478).abs() < 1e-9 && (d - 98.044).abs() < 1e-9;
    assert!(near(feeds(&h)), "{:?}", feeds(&h));
    set(&mut h, 200.0);
    assert!(near(feeds(&h)), "given: {:?}", feeds(&h));
}

/// A given feed has the rule of each inch field: the shown number typed again keeps its digits.
#[test]
fn a_given_feed_of_the_group_keeps_its_digits_in_inches() {
    let mut h = page_with_two_mills();
    type_in(&mut h, "Feed", "395.55");
    type_in(&mut h, "Plunge feed", "98.08");
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    h.run_steps(3);
    assert_eq!(shown(&h), (15.57, 3.86));
    type_in(&mut h, "Feed", "15.57");
    type_in(&mut h, "Plunge feed", "3.86");
    h.state_mut().state.pending.push_back(CommandKind::SetUnits(camcraft_app::units::Unit::Millimeters));
    h.run_steps(3);
    assert_eq!(shown(&h), (395.55, 98.08));
}
