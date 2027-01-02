//! #9696, #9884: a new milling operation in the window. Its page shows the feed that runs, and an edit
//! of another field keeps the feed one that nobody gave. Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::AddTool;
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::KindInfo;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::feeds_another_kind::mcp;
use super::feeds_typed_again::{Page, type_in};
use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, adv};
use crate::state::State;

#[path = "feeds_page_words.rs"]
mod feeds_page_words;

/// Two pockets made by the window on a mill of S4000 F400 with a row for brass, S2000 F150. The stock
/// is mild steel.
pub(super) fn document() -> State {
    let mut st = State::new();
    let mill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let cutting = vec![CuttingRow::plain(Some(WorkMaterial::Brass), 2000.0, 150.0)];
    let mill = Tool { rpm: 4000.0, feed: 400.0, flutes: Some(4), tool_material: Some(ToolMaterial::Carbide), cutting, ..mill };
    st.history.execute(&st.world, AddTool::new(&st.world, "MILL", mill).expect("tool"));
    mcp(&mut st, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    mcp(&mut st, "set_stock_material", json!({ "material": "mild_steel" }));
    let kind = KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind");
    for name in ["P", "Q"] {
        let params = crate::operations::retype(&camcraft_app::operation::seed_params(kind), kind);
        st.pending.push_back(CommandKind::CreateOperation { name: name.into(), tool: "MILL".into(), src: SrcRef::Stock, params });
    }
    st.drain_actions();
    st
}

pub(super) fn page(st: State) -> Page {
    drawn(st, true)
}

/// The page of `P`; `all` draws the rows behind "Advanced" too, also while the fold is closed.
fn drawn(mut st: State, all: bool) -> Page {
    st.pending.push_back(CommandKind::Select(Some("P".into())));
    st.ui_target = UiTarget::Operation("P".into());
    st.drain_actions();
    st.sync_ops_ui();
    let mut h = Harness::builder().with_size(egui::Vec2::new(700.0, 2400.0)).build_ui_state(
        move |ui, st: &mut State| {
            crate::egui_app::params_page::params_fields(ui, st, SEC_FEEDS);
            if all {
                crate::egui_app::params_page::params_fields(ui, st, adv(SEC_FEEDS));
            }
            crate::egui_app::feeds_page::cutting_group(ui, st, "P");
            crate::egui_app::feeds_page::take_typed_feed(ui, st);
        },
        st,
    );
    h.run_steps(3);
    h
}

/// The stored feeds, those that run, and the marks.
pub(super) fn feeds(st: &State, name: &str) -> ((f64, f64), (f64, f64), OpenFeeds) {
    let e = model::find_by_name(&st.world, name).expect(name);
    let of = |op: Option<camcraft_app::schema::Operation>| pair(&op.expect(name).params).expect("feeds");
    (of(model::stored_operation_of(&st.world, &e)), of(model::operation_of(&st.world, &e)), open_feeds::of(&st.world, &e))
}

pub(super) fn settle(h: &mut Page) {
    h.state_mut().drain_actions();
    h.state_mut().sync_ops_ui();
    h.run_steps(3);
}

pub(super) const NEW: ((f64, f64), (f64, f64), OpenFeeds) = ((1200.0, 300.0), (400.0, 100.0), OpenFeeds::BOTH);

#[test]
fn a_new_pocket_shows_and_runs_the_feed_of_its_tool() {
    let st = document();
    assert_eq!(feeds(&st, "P"), NEW);
    let mut h = page(st);
    assert_eq!((pair(&h.state().op_ui.params), h.state().has_page_edits()), (Some((400.0, 100.0)), false));
    // Another field of the page, then the feed.
    type_in(&mut h, "Plunge feed", "90");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    assert_eq!(feeds(h.state(), "P"), ((1200.0, 90.0), (400.0, 90.0), OpenFeeds { feed: true, plunge_feed: false }));
    type_in(&mut h, "Feed", "400");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    assert_eq!(feeds(h.state(), "P").2, OpenFeeds::default(), "the shown number, typed, is given");
}

/// The port that the user edits in the operation graph is the one feed that is given, also with the
/// number that stood there. Another tool is faster then: a given feed stays.
#[test]
fn the_graph_gives_the_port_that_was_edited() {
    let fast = |st: &mut State| {
        let tool = model::find_by_name(&st.world, "MILL").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
        st.run(CommandKind::AddTool { name: "FAST".into(), tool: Tool { feed: 800.0, ..tool } });
        mcp(st, "set_tool", json!({ "operation": "P", "tool": "FAST" }));
        feeds(st, "P").1
    };
    for (label, text, want, then) in [
        ("Feed", "400", ((400.0, 300.0), (400.0, 100.0), OpenFeeds { feed: false, plunge_feed: true }), (400.0, 100.0)),
        ("Plunge feed", "100", ((1200.0, 100.0), (400.0, 100.0), OpenFeeds { feed: true, plunge_feed: false }), (800.0, 100.0)),
        ("Stepdown", "0.4", NEW, (800.0, 200.0)),
    ] {
        let mut st = document();
        st.pending.push_back(CommandKind::Select(Some("P".into())));
        st.drain_actions();
        let mut h = super::op_graph_edit::graph(st);
        // A wire of the graph lies over the middle of the plunge feed field and takes a click there.
        super::op_graph_edit::type_at(&mut h, label, text, 0.85);
        h.state_mut().drain_actions();
        assert_eq!(feeds(h.state(), "P"), want, "{label}: {}", *h.state().status);
        assert_eq!(fast(h.state_mut()), then, "{label}, then a faster tool");
    }
}

/// The page of each milling kind shows the feeds that run, not the numbers that the operation stores.
#[test]
fn the_page_of_each_kind_shows_the_feed_that_runs() {
    let mut seen = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, _)| open_feeds::takes(&camcraft_app::operation::seed_params(*i))) {
        let mut st = document();
        st.pending.push_back(CommandKind::DeleteOperation("P".into()));
        st.drain_actions();
        let params = crate::operations::retype(&camcraft_app::operation::seed_params(i), i);
        st.pending.push_back(CommandKind::CreateOperation { name: "P".into(), tool: "MILL".into(), src: SrcRef::Stock, params });
        st.drain_actions();
        if model::find_by_name(&st.world, "P").is_none() {
            continue; // Not with this tool and source.
        }
        assert_eq!(feeds(&st, "P"), NEW, "{}", info.label);
        let h = page(st);
        assert_eq!((pair(&h.state().op_ui.params), h.state().has_page_edits()), (Some((400.0, 100.0)), false), "{}", info.label);
        let values: Vec<String> = h.query_all_by_role(Role::SpinButton).filter_map(|n| n.accesskit_node().value()).collect();
        let shows = |feed: &str| values.iter().any(|v| v.starts_with(feed) && v.contains("mm/min"));
        assert!(shows("400") && shows("100") && !shows("1200") && !shows("300"), "{}: {values:?}", info.label);
        seen.push(info.label);
    }
    assert!(seen.len() >= 12, "{seen:?}");
}

/// The page of each kind that waits for a feed shows a field for each feed that the line names.
#[test]
fn the_page_of_each_kind_takes_the_two_feeds_of_a_slow_tool() {
    let mut seen = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate().filter(|(i, k)| k.label != "Face" && open_feeds::takes(&camcraft_app::operation::seed_params(*i))) {
        let mut st = document();
        st.pending.push_back(CommandKind::DeleteOperation("P".into()));
        st.drain_actions();
        mcp(&mut st, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 5.0 } }));
        let params = crate::operations::retype(&camcraft_app::operation::seed_params(i), i);
        st.pending.push_back(CommandKind::CreateOperation { name: "P".into(), tool: "MILL".into(), src: SrcRef::Stock, params });
        st.drain_actions();
        if model::find_by_name(&st.world, "P").is_none() {
            continue; // Not with this tool and source.
        }
        let waits = |st: &State| camcraft_app::chip_pair::problems(&st.world).iter().any(|p| p.starts_with("P: the tool MILL states F5"));
        assert!(waits(&st), "{}", info.label);
        let mut h = drawn(st, false);
        assert!(h.query_by_label_contains("type the feed and the plunge feed of the operation. Suggested: ").is_some(), "{}", info.label);
        let feed = ["Feed", "Cutting feed"].into_iter().find(|l| h.query_by_role_and_label(Role::SpinButton, l).is_some()).expect(info.label);
        super::feeds_typed_again::type_in(&mut h, feed, "5");
        super::feeds_typed_again::type_in(&mut h, "Plunge feed", "2");
        assert!(h.state_mut().apply_open_page(""), "{}: {}", info.label, *h.state().status);
        settle(&mut h);
        assert_eq!((feeds(h.state(), "P").1, waits(h.state())), ((5.0, 2.0), false), "{}", info.label);
        seen.push(info.label);
    }
    assert!(seen.len() >= 11, "{seen:?}");
}

/// The plunge feed of a pocket stands behind "Advanced". While the post waits for it the fold is open, and it
/// stays open when the feed is typed.
#[test]
fn a_plunge_feed_that_the_post_waits_for_is_not_hidden() {
    for (feed, shown) in [(400.0, false), (5.0, true)] {
        let mut st = document();
        mcp(&mut st, "edit_tool", json!({ "name": "MILL", "patch": { "feed": feed } }));
        let mut h = drawn(st, false);
        let has = |h: &Page| h.query_by_role_and_label(Role::SpinButton, "Plunge feed").is_some();
        assert_eq!(has(&h), shown, "a tool of F{feed}");
        if shown {
            super::feeds_typed_again::type_in(&mut h, "Plunge feed", "2");
            assert!(has(&h) && !h.state().op_ui.to_store().1.plunge_feed);
        }
    }
}

/// A suggestion has no plunge feed and would write over the typed feed: the page does not offer it where the plunge
/// feed alone is missing. A row of the tool frees the operation still.
#[test]
fn no_suggestion_where_the_plunge_feed_alone_is_missing() {
    let mut st = document();
    mcp(&mut st, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 5.0 } }));
    mcp(&mut st, "edit_operation", json!({ "name": "P", "params": { "feed": 7.0 } }));
    let h = page(st);
    assert!(h.query_by_label_contains("type the plunge feed of the operation").is_some());
    assert!(h.query_by_role_and_label(Role::Button, "Use suggestion").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Save in the tool").is_some());
}

/// A frame of the page and of Issues looks up the tool of each open feed one time after a change, however many
/// operations are on it, and not at all while nothing changes.
#[test]
fn a_frame_looks_up_each_tool_one_time() {
    let looks = |more: usize| {
        let mut st = document();
        for i in 0..more {
            mcp(&mut st, "add_operation", json!({ "kind": "2D Contour", "tool": "MILL", "source": "stock", "name": format!("More{i}") }));
        }
        let mut h = page(st);
        let frame = |h: &mut Page| {
            // The rows are drawn without `operation_page` here, so this holds the frame in its place.
            let (start, _frame) = (camcraft_app::looked_up::looks(), camcraft_app::looked_up::frame());
            h.run_steps(1);
            crate::egui_app::issues_card::rows::collect(h.state());
            camcraft_app::looked_up::looks() - start
        };
        frame(&mut h);
        let still = frame(&mut h);
        mcp(h.state_mut(), "edit_tool", json!({ "name": "MILL", "patch": { "feed": 333.0 } }));
        (still, frame(&mut h), feeds(h.state(), "P").1)
    };
    let (few, many) = (looks(0), looks(30));
    assert_eq!((few.0, many.0), (0, 0), "nothing changed");
    assert_eq!((few.1, few.2), (many.1, many.2), "30 more operations take no more looks");
    assert!(few.1 > 0 && few.2 == (333.0, 83.0), "{few:?}");
}

/// Issues says of an operation with its path that the post waits for a feed, because the tool is so slow.
#[test]
fn the_window_says_that_the_tool_is_too_slow() {
    let mut st = document();
    let says = |st: &mut State| {
        mcp(st, "edit_operation", json!({ "name": "P", "params": { "top_z": { "reference": "top_of_stock", "offset": 0.0 }, "bottom_z": { "reference": "top_of_stock", "offset": -2.0 } } }));
        mcp(st, "generate", json!({ "name": "P" }));
        let rows = crate::egui_app::issues_card::rows::collect(st);
        rows.iter().filter(|r| r.cause.contains("The tool MILL states F5, under F10, so CamCraft does not choose the feed by itself")).count()
    };
    assert_eq!(says(&mut st), 0);
    mcp(&mut st, "edit_tool", json!({ "name": "MILL", "patch": { "feed": 5.0 } }));
    assert_eq!(feeds(&st, "P").1, (1200.0, 300.0));
    assert_eq!(says(&mut st), 1);
}
