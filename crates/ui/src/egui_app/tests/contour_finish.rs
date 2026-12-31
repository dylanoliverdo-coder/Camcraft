//! #4310: the 2D Contour finish controls - "Finish in this operation" on
//! Passes and "Override finish feed" on Feeds. The controls edit the
//! draft only; Apply writes the world through `EditOperationParams` with
//! one undo entry. Opening a tab changes no value, and the page gives
//! the same parameters as MCP.
//! Provenance: our own shell harness tests over the #4204 finish records.

use camcraft_app::machining2d::{ContourFinish, MAX_CONTOUR_SPRING_PASSES, MAX_FINISH_PASSES};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

use super::*;

const OP: &str = "Contour1";
const FINISH: &str = "Finish in this operation";
const OVERRIDE: &str = "Override finish feed";
const FINISH_FIELDS: [&str; 3] = ["Finish allowance", "Finishing passes", "Spring passes"];
/// The Feed of the seeded Contour1.
const SEED_FEED: f64 = 1200.0;

type Shell = Harness<'static, ShellUi>;

fn records(params: &OpParams) -> (Option<ContourFinish>, Option<f64>) {
    match params {
        OpParams::Contour { finish, finish_feed, .. } => (*finish, *finish_feed),
        _ => panic!("expected Contour parameters"),
    }
}

fn live_of(h: &Shell, name: &str) -> OpParams {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, name).expect("operation by name");
    model::operation_of(&st.world, &entity).expect("operation").params
}

fn live(h: &Shell) -> OpParams {
    live_of(h, OP)
}

fn draft(h: &Shell) -> OpParams {
    h.state().state.op_ui.params.clone()
}

fn open_tab(h: &mut Shell, tab: &str) {
    // #5502: the Contour page folds its sections; show only `tab`'s group.
    let sec = super::super::op_tabs::SECTIONS.iter().position(|s| *s == tab).unwrap_or(0);
    let st = &mut h.state_mut().state;
    let kind = st.op_ui.params.kind();
    st.op_groups.show_only(kind, sec);
    st.op_tab = sec;
    h.run();
}

fn checked(h: &Shell, label: &str) -> bool {
    h.get_by_role_and_label(Role::CheckBox, label).accesskit_node().toggled() == Some(Toggled::True)
}

fn toggle(h: &mut Shell, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::CheckBox, label).click();
    h.run();
}

fn type_into(h: &mut Shell, field: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, field).scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::SpinButton, field).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, field).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    h.run();
}

fn apply(h: &mut Shell) {
    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
}

fn history_len(h: &Shell) -> usize {
    h.state().state.history.done_len()
}

/// Write `params` to Contour1 through the command queue (test setup).
fn seed_params(h: &mut Shell, params: OpParams) {
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: OP.into(), params });
    h.run();
}

fn mcp(h: &mut Shell, tool: &str, arguments: Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    });
    let st = &mut h.state_mut().state;
    let answer = camcraft_app::mcp::answer_live(&st.world, &mut st.history, None, &request.to_string());
    let reply: Value = serde_json::from_str(&answer.reply.expect("MCP reply")).expect("JSON");
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    reply["result"]["structuredContent"].clone()
}

#[test]
fn finish_sequence_defaults_visibility_and_count_limits() {
    let mut h = shell_harness();
    open_tab(&mut h, "Passes");
    assert!(!checked(&h, FINISH), "the finish sequence is off by default");
    for field in FINISH_FIELDS {
        assert!(h.query_by_label(field).is_none(), "{field} is hidden while the sequence is off");
    }
    assert!(h.query_by_label(OVERRIDE).is_none(), "the feed override is on Feeds, not on Passes");

    toggle(&mut h, FINISH);
    assert!(checked(&h, FINISH));
    let on = ContourFinish { allowance: 0.25, passes: 1, spring_passes: 0 };
    assert_eq!(records(&draft(&h)), (Some(on), None), "enable seeds 0.25 mm, one pass, no spring pass");
    assert_eq!(records(&live(&h)), (None, None), "the switch edits the draft only");
    for field in FINISH_FIELDS {
        assert_eq!(h.query_all_by_label(field).count(), 1, "{field} shows while the sequence is on");
        h.get_by_role_and_label(Role::SpinButton, field);
    }

    type_into(&mut h, "Finishing passes", "99");
    assert_eq!(records(&draft(&h)).0.map(|f| f.passes), Some(MAX_FINISH_PASSES), "passes stop at the core limit");
    type_into(&mut h, "Finishing passes", "0");
    assert_eq!(records(&draft(&h)).0.map(|f| f.passes), Some(1), "one finishing pass is the least");
    type_into(&mut h, "Finishing passes", "3");
    type_into(&mut h, "Spring passes", "9");
    assert_eq!(
        records(&draft(&h)).0.map(|f| f.spring_passes),
        Some(MAX_CONTOUR_SPRING_PASSES),
        "spring passes stop at the core limit"
    );
    type_into(&mut h, "Finish allowance", "0.4");
    let edited = ContourFinish { allowance: 0.4, passes: 3, spring_passes: MAX_CONTOUR_SPRING_PASSES };
    assert_eq!(records(&draft(&h)).0, Some(edited));

    toggle(&mut h, FINISH);
    assert_eq!(records(&draft(&h)).0, None, "off holds no finish record");
    for field in FINISH_FIELDS {
        assert!(h.query_by_label(field).is_none(), "{field} hides again");
    }
    toggle(&mut h, FINISH);
    assert_eq!(records(&draft(&h)).0, Some(on), "each enable starts from the defaults");
    assert_eq!(records(&live(&h)), (None, None), "nothing reached the world without Apply");
}

#[test]
fn finish_feed_override_copies_the_feed_and_inherits_when_off() {
    let mut h = shell_harness();
    let history = history_len(&h);
    open_tab(&mut h, "Feeds");
    assert!(!checked(&h, OVERRIDE), "the finish feed is inherited by default");
    assert!(h.query_by_label("Finish feed").is_none(), "no override field while it inherits");
    assert!(h.query_by_label(FINISH).is_none(), "the sequence switch is on Passes, not on Feeds");

    toggle(&mut h, OVERRIDE);
    assert_eq!(records(&draft(&h)), (None, Some(SEED_FEED)), "enable copies the current Feed");
    h.get_by_role_and_label(Role::SpinButton, "Finish feed");

    type_into(&mut h, "Feed", "900");
    assert!(matches!(draft(&h), OpParams::Contour { feed, .. } if feed == 900.0));
    assert_eq!(records(&draft(&h)).1, Some(SEED_FEED), "an active override does not follow a Feed edit");

    toggle(&mut h, OVERRIDE);
    assert_eq!(records(&draft(&h)).1, None, "disable clears the override");
    assert!(h.query_by_label("Finish feed").is_none());
    toggle(&mut h, OVERRIDE);
    assert_eq!(records(&draft(&h)).1, Some(900.0), "enable again copies the new current Feed");

    type_into(&mut h, "Finish feed", "450");
    assert_eq!(records(&draft(&h)).1, Some(450.0));
    assert!(matches!(draft(&h), OpParams::Contour { feed, .. } if feed == 900.0), "the override does not move Feed");
    assert_eq!(records(&live(&h)), (None, None), "the world waits for Apply");
    assert_eq!(history_len(&h), history, "no control wrote the history");
}

#[test]
fn finish_controls_apply_undo_and_redo_as_one_edit() {
    let mut h = shell_harness();
    let before = live(&h);
    let history = history_len(&h);
    open_tab(&mut h, "Passes");
    toggle(&mut h, FINISH);
    type_into(&mut h, "Finishing passes", "2");
    open_tab(&mut h, "Feeds");
    toggle(&mut h, OVERRIDE);
    type_into(&mut h, "Finish feed", "600");
    assert_eq!(live(&h), before, "the draft edits wait for Apply");

    apply(&mut h);
    let finish = ContourFinish { allowance: 0.25, passes: 2, spring_passes: 0 };
    assert_eq!(records(&live(&h)), (Some(finish), Some(600.0)));
    assert_eq!(history_len(&h), history + 1, "Apply is one history entry");
    let applied = live(&h);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(live(&h), before, "undo restores every value");
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run();
    assert_eq!(live(&h), applied, "redo restores the finish records");

    // The sequence goes off; the override stays in the operation.
    open_tab(&mut h, "Passes");
    assert!(checked(&h, FINISH), "the page shows the applied sequence");
    toggle(&mut h, FINISH);
    apply(&mut h);
    assert_eq!(records(&live(&h)), (None, Some(600.0)), "the override outlives a disabled sequence");
    open_tab(&mut h, "Feeds");
    assert!(checked(&h, OVERRIDE));
    open_tab(&mut h, "Passes");
    toggle(&mut h, FINISH);
    apply(&mut h);
    assert_eq!(
        records(&live(&h)),
        (Some(ContourFinish::DEFAULT), Some(600.0)),
        "the kept override works again with the sequence"
    );
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(records(&live(&h)), (None, Some(600.0)));
}

#[test]
fn opening_passes_or_feeds_changes_no_value() {
    let on = ContourFinish { allowance: 0.123_456_789, passes: 7, spring_passes: 2 };
    for (finish, finish_feed) in [(None, None), (Some(on), None), (None, Some(333.333_333)), (Some(on), Some(333.333_333))] {
        let mut h = shell_harness();
        let mut params = live(&h);
        let OpParams::Contour { finish: f, finish_feed: ff, .. } = &mut params else {
            panic!("expected Contour parameters");
        };
        (*f, *ff) = (finish, finish_feed);
        seed_params(&mut h, params.clone());
        assert_eq!(live(&h), params);
        let history = history_len(&h);
        for tab in ["Passes", "Feeds", "Passes", "Geometry", "Feeds"] {
            open_tab(&mut h, tab);
            h.run_steps(3);
            let case = format!("{finish:?} {finish_feed:?} on {tab}");
            assert_eq!(draft(&h), params, "{case}: draft");
            assert_eq!(live(&h), params, "{case}: live");
            assert_eq!(history_len(&h), history, "{case}: history");
            assert!(h.state().state.pending.is_empty(), "{case}: no command is queued");
        }
    }
}

#[test]
fn the_page_and_mcp_give_the_same_settings() {
    let mut h = shell_harness();
    open_tab(&mut h, "Passes");
    toggle(&mut h, FINISH);
    type_into(&mut h, "Finishing passes", "2");
    type_into(&mut h, "Spring passes", "1");
    open_tab(&mut h, "Feeds");
    toggle(&mut h, OVERRIDE);
    apply(&mut h);
    let by_page = live(&h);
    let finish = ContourFinish { allowance: 0.25, passes: 2, spring_passes: 1 };
    assert_eq!(records(&by_page), (Some(finish), Some(SEED_FEED)));

    // The same edit on the same operation, through MCP.
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(records(&live(&h)), (None, None));
    let patch = json!({ "finish": { "passes": 2, "spring_passes": 1 }, "finish_feed": SEED_FEED });
    mcp(&mut h, "edit_operation", json!({ "name": OP, "params": patch.clone() }));
    assert_eq!(live(&h), by_page, "MCP edit and the page give the same parameters");

    // An operation that MCP creates with the same finish settings.
    let tool = "EM-0600-4FL";
    mcp(&mut h, "add_operation", json!({ "kind": "2D Contour", "tool": tool, "name": "ByMcp", "params": patch }));
    assert_eq!(records(&live_of(&h, "ByMcp")), records(&by_page), "an MCP-created operation holds the same records");
}
