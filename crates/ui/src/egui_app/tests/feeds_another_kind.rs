//! #9636: a face to size that the user changes to another kind, with its page, the operation graph
//! and an agent. Each chain runs beside a twin whose feeds are given, 1200 and 300: that one is the
//! operation of before, and the two store the same after each step. Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::DeleteTool;
use camcraft_app::open_feeds::{self, OpenFeeds};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::schema::Operation;
use serde_json::{Value, json};

use super::feeds_typed_again::{Page, feeds_group, type_in};
use super::*;
use crate::state::State;

pub(super) fn mcp(st: &mut State, name: &str, arguments: Value) {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments.clone() } });
    let options = camcraft_app::mcp::LiveOptions { gate: camcraft_app::mcp::LiveGate::allow_once(name, arguments), ..Default::default() };
    let answer = camcraft_app::mcp::answer_live_with(&st.world, &mut st.history, None, &request.to_string(), &options);
    let reply: Value = serde_json::from_str(&answer.reply.expect("MCP reply")).expect("JSON");
    assert_eq!(reply["result"]["isError"], false, "{name}: {reply}");
    st.doc_version += 1;
}

fn settle(h: &mut Page) {
    h.state_mut().drain_actions();
    h.state_mut().sync_ops_ui();
    h.run_steps(3);
}

/// An agent works in the document while the page is open.
fn agent(h: &mut Page, name: &str, arguments: Value) {
    mcp(h.state_mut(), name, arguments);
    settle(h);
}

fn to_kind(h: &mut Page, want: fn(&OpParams) -> bool) {
    let kind = (0..KindInfo::ALL.len()).find(|i| want(&seed_params(*i))).expect("the kind");
    h.state_mut().pending.push_back(CommandKind::ChangeOperationKind { name: "F".into(), kind });
    settle(h);
    assert!(want(&stored(h).params), "{}", *h.state().status);
}

fn apply(h: &mut Page) {
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(h);
    assert!(!h.state().has_page_edits());
}

fn stored(h: &Page) -> Operation {
    let w = &h.state().world;
    model::stored_operation_of(w, &model::find_by_name(w, "F").expect("F")).expect("F")
}

/// The cutting and the plunge feed that run.
fn runs(h: &Page) -> (f64, f64) {
    let w = &h.state().world;
    match model::operation_of(w, &model::find_by_name(w, "F").expect("F")).expect("F").params {
        OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Drill { feed, plunge_feed, .. } | OpParams::Chamfer2D { feed, plunge_feed, .. } => (feed, plunge_feed),
        other => panic!("{other:?}"),
    }
}

/// The page of a face to size on T of F400, with C, a chamfer mill of F400, beside it: without
/// the feeds that `given` does not state, and the twin.
fn pages(given: Value) -> [Page; 2] {
    [false, true].map(|twin| {
        let mut st = State::new();
        for (name, catalog) in [("T", "EM-1000-4FL"), ("C", "CM-1000-90")] {
            mcp(&mut st, "add_tool", json!({ "catalog": catalog, "name": name }));
            mcp(&mut st, "edit_tool", json!({ "name": name, "patch": { "rpm": 2000.0, "feed": 400.0 } }));
        }
        let mut job = json!({ "name": "F", "tool": "T", "stock": { "dx": 80.0, "dy": 60.0, "dz": 20.0 }, "top_z": 0.0, "final_z": -1.0, "stepdown": 0.5, "stepover": 6.0 });
        let job_of = job.as_object_mut().expect("an object");
        if twin {
            job_of.extend([("feed".to_owned(), json!(1200.0)), ("plunge_feed".to_owned(), json!(300.0))]);
        }
        job_of.extend(given.as_object().expect("feeds").clone());
        mcp(&mut st, "face_to_size", job);
        st.pending.push_back(CommandKind::Select(Some("F".into())));
        st.ui_target = UiTarget::Operation("F".into());
        st.drain_actions();
        st.sync_ops_ui();
        assert_eq!(st.op_ui.name, "F");
        feeds_group(st)
    })
}

/// One step in the two documents: one operation then, without a mark, that runs `want`.
fn both(pages: &mut [Page; 2], what: &str, want: Option<(f64, f64)>, step: impl Fn(&mut Page)) {
    with_marks(pages, what, want, OpenFeeds::default(), step);
    let w = &pages[0].state().world;
    assert_eq!(model::operation_of(w, &model::find_by_name(w, "F").expect("F")), Some(stored(&pages[0])), "{what}");
}

/// [`both`] in a kind that keeps the marks (#9884): one operation is stored, and ours has `open`.
fn with_marks(pages: &mut [Page; 2], what: &str, want: Option<(f64, f64)>, open: OpenFeeds, step: impl Fn(&mut Page)) {
    pages.iter_mut().for_each(&step);
    let [ours, twin] = &*pages;
    assert_eq!(stored(ours), stored(twin), "{what}");
    let w = &ours.state().world;
    assert_eq!(open_feeds::of(w, &model::find_by_name(w, "F").expect("F")), open, "{what}");
    if let Some(want) = want {
        assert_eq!(runs(ours), want, "{what}");
    }
}

fn posted(h: &mut Page) -> String {
    let st = h.state_mut();
    // There is no model: the heights of a pocket are from the stock.
    let from_stock = |offset: f64| json!({ "reference": "top_of_stock", "offset": offset });
    mcp(st, "edit_operation", json!({ "name": "F", "params": { "top_z": from_stock(0.0), "bottom_z": from_stock(-1.0) } }));
    // The laser machine brought its own post.
    if let Ok(fanuc) = camcraft_app::commands::SelectPost::new(&st.world, camcraft_app::schema::PostRef::Named("Fanuc".into())) {
        st.history.execute(&st.world, fanuc);
    }
    st.generate_operation("F");
    st.settle();
    camcraft_app::posting::post_setup_unwritten(&st.world).unwrap_or_else(|e| panic!("{e}")).program
}

fn same_program(pages: &mut [Page; 2], feeds: [&str; 2]) {
    let [ours, twin] = pages.each_mut().map(posted);
    assert_eq!(ours, twin);
    assert!(feeds.iter().all(|f| ours.contains(f)), "{ours}");
}

/// A stepdown waits on the page while the operation graph gives the feed: it is not lost.
#[test]
fn a_feed_of_the_graph_stays_under_an_open_page() {
    let mut p = pages(json!({ "plunge_feed": 90.0 }));
    let feed = OpenFeeds { feed: true, plunge_feed: false };
    with_marks(&mut p, "pocket", Some((400.0, 90.0)), feed, |h| to_kind(h, |p| matches!(p, OpParams::Pocket { .. })));
    both(&mut p, "graph", Some((600.0, 90.0)), |h| {
        let OpParams::Pocket { stepdown, .. } = &mut h.state_mut().op_ui.params else { panic!("a pocket") };
        *stepdown = 0.4;
        // The command of the graph (`op_graph_edit`).
        let mut params = stored(h).params;
        let OpParams::Pocket { feed, .. } = &mut params else { panic!("a pocket") };
        *feed = 600.0;
        h.state_mut().pending.push_back(CommandKind::EditOperationParams { name: "F".into(), params });
        settle(h);
        assert!(h.state().has_page_edits(), "the stepdown waits");
    });
    both(&mut p, "apply", Some((600.0, 90.0)), apply);
    assert!(matches!(stored(&p[0]).params, OpParams::Pocket { stepdown: 0.4, .. }));
    same_program(&mut p, ["F600", "F90"]);
}

/// The one feed of the Drill page is given for the two, also in the kind after it.
#[test]
fn a_feed_of_the_drill_page_stays_in_the_next_kind() {
    let mut p = pages(json!({}));
    with_marks(&mut p, "engrave", None, OpenFeeds::BOTH, |h| to_kind(h, |p| matches!(p, OpParams::Engrave { .. })));
    with_marks(&mut p, "tool", None, OpenFeeds::BOTH, |h| agent(h, "set_tool", json!({ "operation": "F", "tool": "C" })));
    both(&mut p, "drill", None, |h| to_kind(h, |p| matches!(p, OpParams::Drill { .. })));
    both(&mut p, "typed", Some((80.0, 80.0)), |h| {
        type_in(h, "Feed", "80");
        apply(h);
    });
    both(&mut p, "chamfer", Some((80.0, 80.0)), |h| to_kind(h, |p| matches!(p, OpParams::Chamfer2D { .. })));
    both(&mut p, "row", Some((80.0, 80.0)), |h| agent(h, "edit_tool", json!({ "name": "C", "patch": { "feed": 60.0 } })));
}

/// A laser cut has one feed; a pocket that is made of it takes that one for the two.
#[test]
fn a_feed_of_a_laser_cut_stays_in_the_pocket_after_it() {
    let laser = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/grbl-laser.mch").display().to_string();
    let delete = |h: &mut Page| {
        let st = h.state_mut();
        let delete = DeleteTool::new(&st.world, "T").expect("delete");
        st.history.execute(&st.world, delete);
        st.doc_version += 1;
        settle(h);
    };
    for by_agent in [false, true] {
        let mut p = pages(json!({}));
        for h in &mut p {
            delete(h);
            agent(h, "load_machine", json!({ "path": laser }));
            agent(h, "add_tool", json!({ "catalog": "LZ-KERF-020", "name": "T" }));
        }
        both(&mut p, "laser", None, |h| to_kind(h, |p| matches!(p, OpParams::LaserProfile(_))));
        both(&mut p, "given", None, |h| {
            if by_agent {
                agent(h, "edit_operation", json!({ "name": "F", "params": { "feed": 80.0 } }));
            } else {
                type_in(h, "Cut feed", "80");
                apply(h);
            }
        });
        both(&mut p, "mill", None, |h| {
            delete(h);
            agent(h, "load_machine", json!({ "clear": true }));
            agent(h, "add_tool", json!({ "catalog": "EM-1000-4FL", "name": "T" }));
        });
        both(&mut p, "pocket", Some((80.0, 80.0)), |h| to_kind(h, |p| matches!(p, OpParams::Pocket { .. })));
        both(&mut p, "row", Some((80.0, 80.0)), |h| agent(h, "edit_tool", json!({ "name": "T", "patch": { "feed": 60.0 } })));
        same_program(&mut p, ["F80", "F80"]);
    }
}
