//! The Tool group of the operation page: the tool, one spindle speed, the feed and the coolant in one block. A
//! typed speed is for this operation, a tap runs the speed of its tool, and a turning operation keeps its feed
//! per revolution.
//! Structural only: no golden PNG. Provenance: our own page law.

use super::*;

#[path = "tool_block_turning.rs"]
mod turning;

/// The page of `kind` with the shipped tool `tool`, with its Tool group alone, in a panel `width` wide.
fn tool_group(kind: &str, tool: &str, width: f32, change: impl FnOnce(&mut State)) -> Harness<'static, State> {
    let mut st = document();
    if tool != "MILL" {
        mcp(&mut st, "add_tool", json!({ "catalog": tool, "name": tool }));
    }
    if kind == "Drill" {
        mcp(&mut st, "add_hole_pattern", json!({ "kind": kind, "tool": tool, "name": "Op", "pattern": { "points": [[0.0, 0.0]] }, "diameter": 6.0, "depth": 5.0 }));
    } else {
        mcp(&mut st, "add_operation", json!({ "kind": kind, "tool": tool, "source": "stock", "name": "Op" }));
    }
    change(&mut st);
    open_tool_group(st, width)
}

/// The page of the operation `Op` with its Tool group alone.
fn open_tool_group(st: State, width: f32) -> Harness<'static, State> {
    open_page(st, "Op", width)
}

/// The page of the operation `name` with its Tool group alone, or its Feeds tab.
fn open_page(mut st: State, name: &'static str, width: f32) -> Harness<'static, State> {
    st.pending.push_back(CommandKind::Select(Some(name.into())));
    st.ui_target = UiTarget::Operation(name.into());
    st.drain_actions();
    st.sync_ops_ui();
    let feeds = crate::egui_app::op_tabs::SEC_FEEDS;
    st.op_tab = feeds;
    st.op_groups.show_only(st.op_ui.params.kind(), feeds);
    let mut h = Harness::builder().with_size(egui::Vec2::new(width, 1400.0)).build_ui_state(
        move |ui, st: &mut State| card(ui, |ui| crate::egui_app::op_page::operation_page(ui, st, name, &crate::egui_app::theme::current())),
        st,
    );
    h.run_steps(5);
    h
}

/// Where each of `rows` stands on the page, from the top; infinite for one that is not there.
fn tops(h: &Harness<'static, State>, rows: &[&str]) -> Vec<f32> {
    let shown: Vec<(String, egui::Rect)> = h.root().children_recursive().filter(|n| n.accesskit_node().bounding_box().is_some()).map(|n| (text(&n), n.rect())).collect();
    let top = |words: &str| shown.iter().filter(|(t, r)| t == words && r.is_positive()).map(|(_, r)| r.top()).fold(f32::INFINITY, f32::min);
    rows.iter().map(|r| top(r)).collect()
}

/// The rows of the block, from the top, with the line that says where the values come from.
fn block<'a>(tool: &'a str, line: &'a str) -> [&'a str; 8] {
    [tool, "Choose from library\u{2026}", "Spindle speed", "Surface speed", "Feed", line, "Coolant", "Cutting data"]
}

const LINE: &str = "= T1 \u{b7} flat end mill \u{d8}10.000";
const OPEN: &str = "Mild steel \u{b7} general values of the tool";

/// The block is tidy at each width, on a mill and on a Drill. The tool field stands after its icon.
#[test]
fn the_tool_block_is_tidy() {
    for (kind, tool, rows) in [
        ("2D Contour", "MILL", block(LINE, OPEN)),
        ("Drill", "DR-0600", block("= T2 \u{b7} drill \u{d8}6.000 \u{b7} 118\u{b0}", "Mild steel")),
    ] {
        for width in [300.0, 460.0, 252.0] {
            for own in [None, Some(4800.0)] {
                let mut h = tool_group(kind, tool, width, |_| {});
                h.state_mut().op_ui.spindle_rpm = own;
                h.run_steps(4);
                let at = format!("{kind}, {width} wide, own {own:?}");
                let tops = tops(&h, &rows);
                assert!(tops.windows(2).all(|w| w[0] < w[1]) && tops.iter().all(|t| t.is_finite()), "{at}: {rows:?} at {tops:?}");
                let found: Vec<String> = faults(&h).into_iter().filter(|f| !f.starts_with("Tool: starts at")).collect();
                assert!(found.is_empty(), "{at}: {found:#?}");
            }
        }
    }
}

/// Each kind has the rows in one order: the tool, the speed, the feed, where they come from and what is wrong
/// with them, the coolant, "Advanced", and the cutting data that folds.
#[test]
fn each_kind_has_the_tool_block_in_one_order() {
    use camcraft_app::operation::{KindInfo, SrcRef, seed_params};
    let mut seen = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| camcraft_app::open_feeds::takes(&seed_params(*i))) {
        for slow in [false, true] {
            let mut st = document();
            if slow {
                mcp(&mut st, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 5.0 } }));
            }
            let params = crate::operations::retype(&seed_params(i), i);
            st.pending.push_back(CommandKind::CreateOperation { name: "Op".into(), tool: "MILL".into(), src: SrcRef::Stock, params });
            st.drain_actions();
            if camcraft_app::model::find_by_name(&st.world, "Op").is_none() {
                continue; // Not with this tool and source.
            }
            let h = open_tool_group(st, 300.0);
            // A Face runs the feed of its tool, so nothing waits there.
            let waits = slow && info.label != "Face";
            let warns = h.query_by_label_contains("\u{26a0}").map(|n| n.rect().top()).expect("the tool has no values for steel");
            assert_eq!(h.query_by_label_contains("type the feed and the plunge feed of the operation").is_some(), waits, "{}", info.label);
            let mut rows = block(LINE, if waits { "Mild steel \u{b7} nobody gave the feed" } else { OPEN });
            // The page of a trochoidal slot has a feed for the way back too.
            if h.query_by_role_and_label(Role::SpinButton, "Cutting feed").is_some() {
                rows[4] = "Cutting feed";
            }
            let tops = tops(&h, &rows);
            assert!(tops.windows(2).all(|w| w[0] < w[1]) && tops.iter().all(|t| t.is_finite()), "{}, slow {slow}: {rows:?} at {tops:?}", info.label);
            assert!(tops[5] < warns && warns < tops[6], "{}: the warning under its line", info.label);
            if let Some(fold) = h.query_by_role_and_label(Role::Button, "Advanced").map(|n| n.rect().top()) {
                assert!(tops[6] < fold && fold < tops[7], "{}: \"Advanced\" after the coolant", info.label);
                assert_eq!(h.query_by_role_and_label(Role::SpinButton, "Plunge feed").is_some(), waits, "{}: the fold", info.label);
            }
            seen.push(info.label);
        }
    }
    seen.dedup();
    assert!(seen.len() >= 11, "{seen:?}");
}

/// The line and the warning say where the speed and the feed come from: they stay when "Cutting data" is folded.
#[test]
fn the_warning_stays_when_the_cutting_data_is_folded() {
    let mut h = tool_group("2D Contour", "MILL", 300.0, |_| {});
    assert!(h.query_by_label("Flutes").is_some());
    h.query_all_by_label("Cutting data").last().expect("the heading").click();
    h.run_steps(20);
    assert!(h.query_by_label("Flutes").is_none(), "it is folded");
    assert!(h.query_by_label(OPEN).is_some() && h.query_by_label_contains("\u{26a0} MILL has no values").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Use suggestion").is_some());
}

/// The button with the unit behind the number is the way to type a surface speed.
#[test]
fn the_unit_behind_the_number_is_a_button() {
    let mut h = tool_group("2D Contour", "MILL", 300.0, |_| {});
    h.get_by_role_and_label(Role::Button, "rpm").click();
    h.run_steps(4);
    assert!(h.state().spindle_as_vc && h.state().op_ui.spindle_rpm.is_none(), "it changes no speed");
    let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
    f.focus();
    f.type_text("100");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    let rpm = h.state().op_ui.spindle_rpm.expect("a speed");
    assert!((rpm - 100_000.0 / (std::f64::consts::PI * 10.0)).abs() < 1.0, "{rpm}");
    h.get_by_role_and_label(Role::Button, "m/min").click();
    h.run_steps(4);
    assert!(!h.state().spindle_as_vc);
}

/// In a panel at its least width "Clear" is whole, under the field, and does its work.
#[test]
fn clear_is_whole_in_the_narrowest_panel() {
    for width in [206.0, 300.0] {
        let mut h = tool_group("2D Contour", "MILL", width, |_| {});
        h.state_mut().op_ui.spindle_rpm = Some(4800.0);
        h.run_steps(4);
        let field = h.get_by_role_and_label(Role::SpinButton, "Spindle speed").rect();
        let clear = h.get_by_role_and_label(Role::Button, "Clear");
        assert!(clear.rect().right() <= width - 8.0 && (clear.rect().top() > field.center().y) == (width < 250.0), "{width}: {field:?} {:?}", clear.rect());
        clear.click();
        h.run_steps(3);
        assert_eq!(h.state().op_ui.spindle_rpm, None, "{width}");
    }
}

/// The line of the tool has the number that the program posts, and none where the post refuses it.
#[test]
fn the_line_of_the_tool_has_the_number_of_the_program_or_none() {
    let line = |change: fn(&mut State)| {
        let h = tool_group("2D Contour", "MILL", 300.0, change);
        let words = h.query_all_by_label_contains("flat end mill").map(|n| text(&n)).collect::<Vec<_>>();
        assert_eq!(words.len(), 1, "{words:?}");
        words[0].clone()
    };
    assert_eq!(line(|st| mcp(st, "set_tool_number", json!({ "tool": "MILL", "number": 37 }))), "= T37 \u{b7} flat end mill \u{d8}10.000");
    assert_eq!(
        line(|st| {
            mcp(st, "set_tool_number", json!({ "tool": "MILL", "number": 37 }));
            let small = camcraft_app::machine::Machine { model: "Small".into(), kind: Some("mill".into()), max_tool_number: Some(20), ..Default::default() };
            st.history.execute(&st.world, camcraft_app::commands::LoadMachine::new(&st.world, "small.mch".into(), Some(small)).expect("machine"));
        }),
        "= flat end mill \u{d8}10.000"
    );
}

/// Two setups with a machine each can have one number two times, also where the two machines came from one file: the
/// line shows it, because the program posts it.
#[test]
fn a_number_that_another_machine_has_too_is_shown() {
    let h = tool_group("2D Contour", "MILL", 300.0, |st| {
        mcp(st, "add_tool", json!({ "catalog": "EM-1000-4FL", "name": "OTHER" }));
        for (setup, op, model) in [("ONE", "Op", "A"), ("TWO", "Second", "B")] {
            mcp(st, "add_setup", json!({ "name": setup }));
            let m = camcraft_app::machine::Machine { model: model.into(), kind: Some("mill".into()), ..Default::default() };
            st.history.execute(&st.world, camcraft_app::commands::SetSetupMachine::new(&st.world, setup, Some(("m.mch".into(), Some(m)))).expect("machine"));
            if op == "Second" {
                if let Ok(c) = camcraft_app::commands::ActivateSetup::new(&st.world, Some(setup)) {
                    st.history.execute(&st.world, c);
                }
                mcp(st, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
                mcp(st, "add_operation", json!({ "kind": "2D Contour", "tool": "OTHER", "source": "stock", "name": op }));
            }
            st.run(CommandKind::SetOperationSetup { name: op.into(), setup: Some(setup.into()) });
        }
        for name in ["P", "Q"] {
            st.run(CommandKind::SetOperationSetup { name: name.into(), setup: Some("ONE".into()) });
        }
        for tool in ["MILL", "OTHER"] {
            mcp(st, "set_tool_number", json!({ "tool": tool, "number": 37 }));
        }
    });
    assert!(h.query_by_label("= T37 \u{b7} flat end mill \u{d8}10.000").is_some());
}

/// "Apply suggestion" of a Drill edits the tool, so it waits for a draft in the tool library as the other buttons do.
#[test]
fn apply_suggestion_waits_for_a_draft_in_the_library() {
    for draft in [false, true] {
        let h = tool_group("Drill", "DR-0600", 300.0, |st| {
            mcp(st, "edit_tool", json!({ "name": "DR-0600", "patch": { "tool_material": "hss" } }));
            if draft {
                st.open_tool_in_library("DR-0600");
                st.with_library_draft(|st, _| st.tool_ui.feed = 333.0);
            }
        });
        let button = h.query_all_by_role_and_label(Role::Button, "Apply suggestion").next().expect("the button");
        assert_eq!(button.accesskit_node().is_disabled(), draft);
    }
}

/// A tap has no field: the speed of its tool, and the door to it. A speed that the operation had before goes away
/// with one click, and the page says it where the machine is too slow.
#[test]
fn a_tap_shows_the_speed_of_its_tool() {
    let mut h = tool_group("Drill", "TAP-M6", 300.0, |st| {
        let slow = camcraft_app::machine::Machine { model: "Slow".into(), kind: Some("mill".into()), spindle_max: Some(200.0), ..Default::default() };
        st.history.execute(&st.world, camcraft_app::commands::LoadMachine::new(&st.world, "slow.mch".into(), Some(slow)).expect("machine"));
    });
    assert!(h.query_by_role_and_label(Role::SpinButton, "Spindle speed").is_none());
    assert!(h.query_by_label_contains("rpm, above the machine's maximum 200").is_some(), "the limit is in view");
    assert!(h.query_by_role_and_label(Role::Button, "Clear").is_none());
    h.state_mut().op_ui.spindle_rpm = Some(900.0);
    h.run_steps(3);
    assert!(h.query_by_label("a tap takes no speed of its own: this operation has 900 rpm").is_some());
    h.get_by_role_and_label(Role::Button, "Clear").click();
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, None);
    h.get_by_role_and_label(Role::Button, "Open the tool").click();
    h.run_steps(3);
    assert_eq!(h.state().tool_library.as_ref().and_then(|v| v.open_tool()), Some("TAP-M6"));
}

/// A Drill says its feed per revolution at the speed of the page.
#[test]
fn a_drill_says_its_feed_per_revolution() {
    let mut h = tool_group("Drill", "DR-0600", 300.0, |_| {});
    let page = h.state();
    let feed = camcraft_app::cutting_hole::hole_feed(&page.op_ui.params).expect("a feed");
    h.state_mut().op_ui.spindle_rpm = Some(5000.0);
    h.run_steps(3);
    assert!(h.query_by_label(&format!("= {:.3} mm/rev", feed / 5000.0)).is_some());
}

/// A typed speed changes this operation alone, and no feed of it.
#[test]
fn a_typed_speed_leaves_the_tool_the_feed_and_the_other_operations() {
    let mut h = tool_group("2D Contour", "MILL", 300.0, |_| {});
    let tool = |st: &State| camcraft_app::model::find_by_name(&st.world, "MILL").and_then(|e| camcraft_app::model::tool_of(&st.world, &e)).expect("tool");
    let (before, params) = (tool(h.state()), h.state().op_ui.params.clone());
    let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
    f.focus();
    f.type_text("2345");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!((h.state().op_ui.spindle_rpm, &h.state().op_ui.params), (Some(2345.0), &params));
    let applied = h.state_mut().apply_open_page("");
    h.state_mut().drain_actions();
    h.run_steps(3);
    assert!(applied, "{}", *h.state().status);
    let st = h.state();
    let rpm = |name: &str| camcraft_app::model::find_by_name(&st.world, name).and_then(|e| camcraft_app::model::operation_of(&st.world, &e)).expect(name).spindle_rpm;
    assert_eq!((rpm("Op"), rpm("P"), rpm("Q"), tool(st)), (Some(2345.0), None, None, before));
}

/// Each label of the block says on a hover what it is.
#[test]
fn each_label_of_the_tool_block_explains_itself() {
    let mut h = tool_group("2D Contour", "MILL", 300.0, |_| {});
    for (label, words) in [
        ("Tool", "The tool that cuts this operation"),
        ("Spindle speed", "is for this operation only"),
        ("Surface speed", "How fast the cutting edge moves"),
        ("Coolant", "the cutting fluid"),
        ("Feed", "How fast the tool moves along its cut"),
    ] {
        h.query_all_by_role_and_label(Role::Label, label).last().expect(label).hover();
        h.run_steps(60);
        assert!(h.query_by_label_contains(words).is_some(), "{label} has no help");
        h.event(egui::Event::PointerGone);
        h.run_steps(3);
    }
}
