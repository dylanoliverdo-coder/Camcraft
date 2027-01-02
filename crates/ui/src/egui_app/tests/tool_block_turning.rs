//! The speed of a turning operation: a change of it keeps the feed per revolution. The numbers that it writes stand
//! on the page, and the document has them like typed ones.
//! Structural only: no golden PNG. Provenance: our own page law.

use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, DeleteOperation, EditOperationParams, GenerateOperation, LoadMachine, SelectPost, SetSetupMachine, SetStock, SetUnits};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::PostRef;
use camcraft_app::tools::{Tool, TurningData};
use camcraft_app::units::Unit;
use camcraft_app::{posting, project};

use super::*;

/// A facing cut of F300 and F150 on a bar of 34 mm, with an insert of 90 m/min whose tool states the speed `of_tool`,
/// on a lathe with the feed limit `limit` on each axis.
fn lathe(of_tool: f64, limit: f64, unit: Unit) -> State {
    let mut st = State::new();
    let axis = |name: &str| AxisLimits { name: name.into(), feed: Some(limit), ..Default::default() };
    let lathe = Machine { model: "L".into(), kind: Some("lathe".into()), spindle_max: Some(4000.0), axes: ["X", "Z"].map(axis).to_vec(), ..Default::default() };
    st.history.execute(&st.world, LoadMachine::new(&st.world, "l.mch".into(), Some(lathe)).expect("lathe"));
    st.history.execute(&st.world, SelectPost::new(&st.world, PostRef::Named("Fanuc Lathe".into())).expect("post"));
    if unit == Unit::Inches {
        st.history.execute(&st.world, SetUnits::new(&st.world, unit).expect("inches"));
    }
    let bar = camcraft_app::stock::StockShape::Cylinder { diameter: 34.0, height: 32.0 };
    st.history.execute(&st.world, SetStock::new(&st.world, bar, Default::default()).expect("bar"));
    let insert = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "TN-1600-0R8").map(|(_, t)| t).expect("insert");
    let insert = Tool { rpm: of_tool, turning: Some(TurningData { vc: 90.0, feed_per_rev: 0.2, max_rpm: Some(3000.0) }), ..insert };
    st.history.execute(&st.world, AddTool::new(&st.world, "TN", insert).expect("tool"));
    let facing = OpParams::Facing { tolerance: 0.05, clearance_z: Height::fixed(45.0), top_z: Height::fixed(32.0), bottom_z: Height::fixed(30.0), stepdown: 0.5, feed: 300.0, plunge_feed: 150.0, picks: Default::default() };
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Op", "TN", SrcRef::Stock, facing).expect("facing"));
    st
}

/// The first cut of a shipped example, a facing of F300 and F150, that posts. The tool states S1500 and 90 m/min, and
/// each axis of the lathe the feed `limit`.
fn cone(limit: f64, unit: Unit) -> State {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/turning/cone-thread/cone-thread.camproj");
    project::load(&st.world, &path).expect("the example");
    for (name, _) in camcraft_app::setup::operation_order(&st.world).iter().filter(|(n, _)| n != "Face").rev() {
        st.history.execute(&st.world, DeleteOperation::new(&st.world, name).expect("delete"));
    }
    let tool = model::find_by_name(&st.world, "TN-1600-0R8").and_then(|e| model::tool_of(&st.world, &e)).expect("insert");
    let tool = Tool { rpm: 1500.0, turning: Some(TurningData { vc: 90.0, feed_per_rev: 0.2, max_rpm: Some(3000.0) }), cutting: Vec::new(), ..tool };
    st.history.execute(&st.world, ChangeTool::new(&st.world, "TN-1600-0R8", tool).expect("tool"));
    st.history.execute(&st.world, SelectPost::new(&st.world, PostRef::Named("Fanuc Lathe".into())).expect("post"));
    if unit == Unit::Inches {
        st.history.execute(&st.world, SetUnits::new(&st.world, unit).expect("inches"));
    }
    limits(&mut st, limit);
    st.history.execute(&st.world, EditOperationParams::with_params_patch(&st.world, "Face", &json!({ "feed": 300.0, "plunge_feed": 150.0 })).expect("feeds"));
    st
}

/// Mount the lathe of `st` with the feed limit `limit` on each axis.
fn limits(st: &mut State, limit: f64) {
    let mut lathe = camcraft_app::machine::of(&st.world).1.expect("a lathe");
    lathe.axes.iter_mut().for_each(|a| a.feed = Some(limit));
    // The example states it on its setup.
    let setup = camcraft_app::setup::active(&st.world).expect("a setup");
    st.history.execute(&st.world, SetSetupMachine::new(&st.world, &setup, Some(("l.mch".into(), Some(lathe)))).expect("lathe"));
    st.doc_version += 1;
}

/// The two feeds of the page, per minute.
fn feeds(h: &Harness<'static, State>) -> (f64, f64) {
    let OpParams::Facing { feed, plunge_feed, .. } = h.state().op_ui.params else { panic!("a facing") };
    (feed, plunge_feed)
}

fn per_rev(h: &Harness<'static, State>, of_tool: f64) -> (f64, f64) {
    let ((feed, plunge), rpm) = (feeds(h), h.state().op_ui.spindle_rpm.unwrap_or(of_tool));
    (feed / rpm, plunge / rpm)
}

fn press(h: &mut Harness<'static, State>, button: &str) {
    h.get_by_role_and_label(Role::Button, button).click();
    h.run_steps(3);
}

fn type_speed(h: &mut Harness<'static, State>, rpm: &str) {
    let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
    f.focus();
    f.type_text(rpm);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

fn apply(h: &mut Harness<'static, State>) {
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    h.state_mut().drain_actions();
    h.run_steps(3);
}

/// The G96, G97 and F words that the document of `st` posts, or the refusal.
fn posted(st: &mut State) -> Result<Vec<String>, String> {
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Face").expect("path"));
    let text = posting::post_setup_unwritten(&st.world).map(|p| p.program).map_err(|e| e.to_string())?;
    let code = text.lines().map(|l| l.split('(').next().unwrap_or_default());
    let mut words: Vec<String> = code.clone().filter(|l| l.contains("G96") || l.contains("G97")).map(|l| l.trim().to_owned()).collect();
    let mut fs: Vec<String> = code.flat_map(|l| l.split_whitespace()).filter(|w| w.starts_with('F')).map(str::to_owned).collect();
    fs.sort();
    fs.dedup();
    words.extend(fs);
    Ok(words)
}

/// The document of `st` in a new window, from its file.
fn reopened(st: &State) -> State {
    let dir = std::env::temp_dir().join(format!("tool-block-turning-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let path = dir.join("saved.camproj");
    std::fs::write(&path, project::save_text(&st.world).expect("save")).expect("write");
    let new = State::new();
    project::load(&new.world, &path).expect("load");
    new
}

/// An operation at G96 has no field until "Use fixed rpm". That keeps the feed per revolution, and so does a typed
/// speed: the feed of now stands in its field, with the one per revolution under it. "Clear" gives G96 and the
/// first feeds back.
#[test]
fn a_change_of_the_speed_keeps_the_feed_per_revolution() {
    for of_tool in [200.0, 1500.0] {
        let mut h = open_tool_group(lathe(of_tool, 20_000.0, Unit::Millimeters), 300.0);
        let first = per_rev(&h, of_tool);
        let lines = |h: &Harness<'static, State>| [first.0, first.1].iter().all(|f| h.query_by_label(&format!("= {f:.3} mm/rev")).is_some());
        assert!(h.query_by_role_and_label(Role::SpinButton, "Spindle speed").is_none());
        assert!(h.query_by_label("G96 S90 m/min \u{b7} max 3000 rpm").is_some() && lines(&h));
        press(&mut h, "Use fixed rpm");
        assert_eq!(h.state().op_ui.spindle_rpm, Some(842.0), "90 m/min on 34 mm");
        let now = per_rev(&h, of_tool);
        assert!((now.0 - first.0).abs() < 1e-9 && (now.1 - first.1).abs() < 1e-9 && lines(&h), "the button, tool at {of_tool}: {now:?} and {first:?}");
        let field = h.get_by_role_and_label(Role::SpinButton, "Feed").accesskit_node().value().unwrap_or_default();
        assert_eq!(field, format!("{:.1} mm/min", 300.0 * 842.0 / of_tool));
        type_speed(&mut h, "300");
        assert_eq!(h.state().op_ui.spindle_rpm, Some(300.0));
        let now = per_rev(&h, of_tool);
        assert!((now.0 - first.0).abs() < 1e-9 && (now.1 - first.1).abs() < 1e-9 && lines(&h), "a typed speed, tool at {of_tool}: {now:?} and {first:?}");
        assert!(h.query_by_label("32 m/min").is_some(), "read at the bar");
        press(&mut h, "Clear");
        assert_eq!((h.state().op_ui.spindle_rpm, feeds(&h)), (None, (300.0, 150.0)));
        assert!(!h.state().has_page_edits());
    }
}

/// The F words of the program are the same before and after a press, in mm and in inches, and one Undo takes the
/// speed and the feeds back together.
#[test]
fn the_program_feeds_as_before_after_a_press_and_one_undo_takes_it_back() {
    for (unit, cut, plunge) in [(Unit::Millimeters, "F0.2", "F0.1"), (Unit::Inches, "F0.0079", "F0.0039")] {
        let mut h = open_page(cone(20_000.0, unit), "Face", 300.0);
        let words = posted(h.state_mut()).expect("G96");
        assert!(words[0].contains("G96") && words.ends_with(&[plunge.to_owned(), cut.to_owned()]), "{words:?}");
        let before = project::save_text(&h.state().world).expect("save");
        press(&mut h, "Use fixed rpm");
        apply(&mut h);
        let fixed = posted(h.state_mut()).expect("G97");
        assert!(fixed[0].contains(&format!("G97 S{:.0}", h.state().op_ui.spindle_rpm.expect("a speed"))) && fixed.ends_with(&[plunge.to_owned(), cut.to_owned()]), "{fixed:?}");
        let st = h.state_mut();
        // The path is a step of its own.
        assert!(st.history.undo(&st.world) && st.history.undo(&st.world));
        assert_eq!(project::save_text(&st.world).expect("save"), before);
    }
}

/// The document of a press is the one of a user who types the same three numbers, and its file gives the same
/// program or the same refusal, with a limit that comes before the press or after it.
#[test]
fn a_press_is_the_three_numbers_typed() {
    for unit in [Unit::Millimeters, Unit::Inches] {
        for share in [1.1, 0.9, 50.0] {
            for later in [false, true] {
                // The limit is a little over or under the plunge feed that the press writes: that one feeds along Z.
                let mut h = open_page(cone(20_000.0, unit), "Face", 300.0);
                press(&mut h, "Use fixed rpm");
                let (rpm, limit) = (h.state().op_ui.spindle_rpm.expect("a speed"), share * feeds(&h).1);
                let at = format!("{unit:?}, limit {limit}, loaded later {later}");
                let mut h = open_page(cone(if later { 20_000.0 } else { limit }, unit), "Face", 300.0);
                press(&mut h, "Use fixed rpm");
                apply(&mut h);
                let (feed, plunge) = feeds(&h);
                if later {
                    limits(h.state_mut(), limit);
                }
                let mut typed = cone(limit, unit);
                let edit = json!({ "feed": feed, "plunge_feed": plunge, "spindle_rpm": rpm });
                typed.history.execute(&typed.world, EditOperationParams::with_params_patch(&typed.world, "Face", &edit).expect("typed"));
                let st = h.state_mut();
                assert_eq!(project::save_text(&st.world).expect("save"), project::save_text(&typed.world).expect("save"), "{at}");
                let answer = posted(&mut typed);
                assert_eq!(answer.as_ref().is_err_and(|why| why.contains("tops out at")), share < 1.0, "{at}: {answer:?}");
                assert_eq!(answer.is_ok(), share > 1.0, "{at}: {answer:?}");
                assert_eq!((posted(&mut reopened(st)), posted(st)), (answer.clone(), answer), "{at}");
            }
        }
    }
}

/// A higher speed is a higher feed per minute: over the limit of an axis the post refuses it, as each other feed.
#[test]
fn a_feed_over_a_limit_after_a_higher_speed_is_refused() {
    let mut h = open_page(cone(250.0, Unit::Millimeters), "Face", 300.0);
    assert!(posted(h.state_mut()).is_ok());
    press(&mut h, "Use fixed rpm");
    type_speed(&mut h, "3000");
    apply(&mut h);
    assert_eq!(feeds(&h), (600.0, 300.0));
    let why = posted(h.state_mut()).expect_err("F300");
    assert!(why.contains("feeds 300 mm/min") && why.contains("tops out at 250"), "{why}");
}

/// Ten changes of the speed back and forth, some of them applied, do not move the feed per revolution, and "Clear"
/// gives the first numbers back to the last bit, also those that no field can show.
#[test]
fn ten_changes_of_the_speed_do_not_drift() {
    for first in [(300.0, 150.0), (123.456_789_012_345, 1.0 / 3.0)] {
        let mut st = lathe(1500.0, 20_000.0, Unit::Millimeters);
        st.history.execute(&st.world, EditOperationParams::with_params_patch(&st.world, "Op", &json!({ "feed": first.0, "plunge_feed": first.1 })).expect("feeds"));
        let mut h = open_tool_group(st, 300.0);
        press(&mut h, "Use fixed rpm");
        for (i, rpm) in ["37", "2999", "1", "3333", "841", "7", "1777", "13", "3999", "611"].iter().enumerate() {
            type_speed(&mut h, rpm);
            if first.0 == 300.0 && i == 4 {
                apply(&mut h);
            }
            let now = per_rev(&h, 1500.0);
            assert!((now.0 * 1500.0 / first.0 - 1.0).abs() < 1e-11 && (now.1 * 1500.0 / first.1 - 1.0).abs() < 1e-11, "S{rpm}: {now:?}");
        }
        press(&mut h, "Clear");
        assert_eq!((h.state().op_ui.spindle_rpm, feeds(&h)), (None, first));
    }
}

/// On the page as the window draws it, with no card, each control of the speed is whole in a narrow panel too.
#[test]
fn the_controls_of_the_speed_are_whole_on_a_page_with_tabs() {
    for width in [250.0_f32, 284.0, 300.0, 460.0] {
        for rpm in [842.0, 3999.0] {
            let mut st = lathe(1500.0, 20_000.0, Unit::Millimeters);
            st.pending.push_back(CommandKind::Select(Some("Op".into())));
            st.ui_target = UiTarget::Operation("Op".into());
            st.drain_actions();
            st.sync_ops_ui();
            st.op_tab = crate::egui_app::op_tabs::SEC_FEEDS;
            st.op_ui.spindle_rpm = Some(rpm);
            let mut h = Harness::builder().with_size(egui::Vec2::new(width, 1400.0)).build_ui_state(
                |ui, st: &mut State| {
                    theme::apply(ui.ctx());
                    crate::egui_app::op_page::operation_page(ui, st, "Op", &crate::egui_app::theme::current());
                },
                st,
            );
            h.run_steps(5);
            let field = h.get_by_role_and_label(Role::SpinButton, "Feed").rect().right();
            for button in ["rpm", "Clear"] {
                if let Some(b) = h.query_by_role_and_label(Role::Button, button) {
                    assert!(b.rect().right() <= field.max(width - 14.0) + 0.5, "{button} at {width}, S{rpm}: {:?}, the fields end at {field}", b.rect());
                }
            }
            assert!(h.query_by_role_and_label(Role::Button, "Clear").is_some());
        }
    }
}

/// "Use fixed rpm" is not above the lowest ceiling: the one of the insert, or the one of the machine.
#[test]
fn the_fixed_speed_is_held_to_the_ceilings() {
    for (insert, spindle, want) in [(500.0, 4000.0, 500.0), (3000.0, 600.0, 600.0), (3000.0, 4000.0, 842.0)] {
        let mut st = lathe(1500.0, 20_000.0, Unit::Millimeters);
        let tool = model::find_by_name(&st.world, "TN").and_then(|e| model::tool_of(&st.world, &e)).expect("insert");
        let data = TurningData { vc: 90.0, feed_per_rev: 0.2, max_rpm: Some(insert) };
        st.history.execute(&st.world, ChangeTool::new(&st.world, "TN", Tool { rpm: 400.0, turning: Some(data), ..tool }).expect("tool"));
        let machine = Machine { spindle_max: Some(spindle), ..camcraft_app::machine::of(&st.world).1.expect("a lathe") };
        st.history.execute(&st.world, LoadMachine::new(&st.world, "held.mch".into(), Some(machine)).expect("lathe"));
        let mut h = open_tool_group(st, 300.0);
        press(&mut h, "Use fixed rpm");
        assert_eq!(h.state().op_ui.spindle_rpm, Some(want), "insert {insert}, machine {spindle}");
    }
}

/// A speed that makes a feed too low to write is refused in words, and nothing changes: such a feed has no word in
/// the program, and the cut would run at the feed before it.
#[test]
fn a_speed_that_makes_a_feed_too_low_is_refused() {
    let mut st = cone(20_000.0, Unit::Millimeters);
    st.history.execute(&st.world, EditOperationParams::with_params_patch(&st.world, "Face", &json!({ "feed": 0.6, "plunge_feed": 150.0, "spindle_rpm": 1500.0 })).expect("feeds"));
    let mut h = open_page(st, "Face", 300.0);
    let before = h.state().op_ui.to_store();
    type_speed(&mut h, "1");
    assert_eq!(*h.state().status, "spindle speed not changed: at 1 rpm the feed of 0.0004 mm/rev is too low to write");
    assert_eq!((h.state().op_ui.spindle_rpm, h.state().op_ui.to_store()), (Some(1500.0), before.clone()));
    assert!(!h.state().has_page_edits());
    // The lowest that goes: 0.6 at 1500 rpm is 0.01 at 25.
    for low in ["20", "24"] {
        type_speed(&mut h, low);
        assert_eq!(h.state().op_ui.spindle_rpm, Some(1500.0), "S{low}");
    }
    type_speed(&mut h, "25");
    assert_eq!((h.state().op_ui.spindle_rpm, feeds(&h)), (Some(25.0), (0.01, 2.5)));
}

/// A thread cuts at its lead whatever the speed. Its plunge feed is a feed per revolution like each other one: it
/// goes with the speed, with the small line under it, and the lead does not move.
#[test]
fn a_thread_keeps_the_plunge_feed_per_revolution() {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/turning/cone-thread/cone-thread.camproj");
    project::load(&st.world, &path).expect("the example");
    st.history.execute(&st.world, EditOperationParams::with_params_patch(&st.world, "Thread", &json!({ "plunge_feed": 100.0, "spindle_rpm": 1000.0 })).expect("feeds"));
    let of = |h: &Harness<'static, State>| {
        let OpParams::Threading { feed, plunge_feed, pitch, .. } = &h.state().op_ui.params else { panic!("a thread") };
        (*feed, *plunge_feed, *pitch)
    };
    let mut h = open_page(st, "Thread", 300.0);
    let (feed, _, pitch) = of(&h);
    assert_eq!(h.query_all_by_label("= 0.100 mm/rev").count(), 1, "under the plunge feed alone");
    type_speed(&mut h, "500");
    assert_eq!(of(&h), (feed, 50.0, pitch));
    assert_eq!(h.query_all_by_label("= 0.100 mm/rev").count(), 1);
}
