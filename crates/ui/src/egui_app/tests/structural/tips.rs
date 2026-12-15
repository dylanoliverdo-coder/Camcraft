//! Help tips (#3030), through the real shell's accessible controls.
//! Gate map: covers ui::egui_app::tips, ui::egui_app::home, ui::state_prefs.
//! Provenance: our own structural tests over egui_kittest.

use super::*;
use egui::accesskit::Role;

fn screen_os_name(os: egui::os::OperatingSystem) -> &'static str {
    if os.is_mac() { "macos" } else { "linux" }
}

#[test]
fn tips_use_the_screens_os_for_shortcuts() {
    for os in [
        egui::os::OperatingSystem::Mac,
        egui::os::OperatingSystem::Windows,
        egui::os::OperatingSystem::Nix,
    ] {
        let mut h = shell_harness();
        h.ctx.set_os(os);
        h.state_mut().state.tips_open = true;
        h.run_steps(3);
        let tip = camcraft_app::mcp::tips::all().unwrap()[1].for_os(screen_os_name(os));
        assert!(
            h.query_by_label(&tip.text).is_some(),
            "{os:?} uses its own shortcut"
        );
    }
}

#[test]
fn show_me_opens_the_shared_guide_in_a_browser_tab() {
    let mut h = shell_harness();
    h.state_mut().state.browser_build = true;
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    let tip = &camcraft_app::mcp::tips::all().unwrap()[0];
    let before = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, &format!("Show me: {}", tip.title))
        .click();
    h.step();
    let urls: Vec<_> = h
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::OpenUrl(url) => Some(url),
            _ => None,
        })
        .collect();
    assert_eq!(urls.len(), 1);
    assert_eq!(Some(&urls[0].url), tip.guide_link.as_ref());
    assert!(urls[0].new_tab);
    assert_eq!(h.state().state.history.done_len(), before);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_guide_launcher_refusal_is_named_and_a_success_clears_it() {
    let mut h = shell_harness();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    let id = egui::Id::unique(("tip-guide", "mcp-setup"));
    let before = h.state().state.doc_version;
    crate::egui_app::browser_open::record_result(&h.ctx, id, Err("test launcher failure".into()));
    h.run_steps(2);
    assert!(h.query_by_label("Guide not opened - see Issues").is_some(), "the window says the word");
    assert!(h.query_by_label_contains("test launcher failure").is_none(), "the reason is on no page");
    let kept = h.state().state.issues_view.reasons.get("Tips").unwrap_or_default().to_owned();
    assert!(kept.contains("test launcher failure"), "the reason is a row of the card: {kept}");
    crate::egui_app::browser_open::record_result(&h.ctx, id, Ok(()));
    h.run_steps(2);
    assert!(h.query_by_label("Guide not opened - see Issues").is_none());
    assert!(h.state().state.issues_view.reasons.get("Tips").is_none(), "a good launch removes the row");
    assert_eq!(h.state().state.doc_version, before);
}

/// The tip is a line of the kit page's hint (#5961), painted text.
fn tip_shown(h: &Harness<'static, ShellUi>) -> bool {
    super::painted(h).iter().any(|(t, _)| t.contains("Tip of the day"))
}

#[test]
fn start_tip_is_nonblocking_and_opt_out_survives_restart() {
    let mut h = shell_harness();
    let dir = std::env::temp_dir().join(format!("camcraft-tip-prefs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = dir.join("prefs.json");
    let _ = std::fs::remove_file(&store);
    h.state_mut().state.load_prefs_from(store.clone());
    super::super::super::home::at_start(&mut h.state_mut().state, &[]);
    h.run_steps(3);
    assert!(tip_shown(&h));
    assert!(
        h.query_by_role_and_label(Role::Button, "New project")
            .is_some()
    );
    assert!(h.query_by_role_and_label(Role::Window, "Tips").is_none());
    let version = h.state().state.doc_version;
    let history = h.state().state.history.done_len();
    // The kit's page has no slot for the opt-out: it lives in Help > Tips.
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    let boxes: Vec<_> = h.query_all_by_role_and_label(Role::CheckBox, "Don't show again").map(|n| n.rect()).collect();
    assert_eq!(boxes.len(), 1, "one opt-out checkbox: {boxes:?}");
    // The window scrolls: bring the checkbox into view before the click.
    h.get_by_role_and_label(Role::CheckBox, "Don't show again").scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::CheckBox, "Don't show again").click();
    h.run_steps(3);
    assert!(!h.state().state.show_start_tip, "the checkbox is the opt-out (box was at {boxes:?})");
    h.state_mut().state.tips_open = false;
    h.run_steps(3);
    assert!(!tip_shown(&h));
    assert_eq!(h.state().state.doc_version, version);
    assert_eq!(h.state().state.history.done_len(), history);
    let mut next = shell_harness();
    next.state_mut().state.load_prefs_from(store.clone());
    super::super::super::home::at_start(&mut next.state_mut().state, &[]);
    next.run_steps(3);
    assert!(!tip_shown(&next));
    // The manual door still works after opting out.
    next.get_by_role_and_label(Role::Button, "Help").click();
    next.run_steps(2);
    next.get_by_role_and_label(Role::Button, "Tips").click();
    next.run_steps(3);
    assert!(next.query_by_role_and_label(Role::Window, "Tips").is_some());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn start_tip_is_hidden_during_generation_and_returns_afterwards() {
    let mut h = shell_harness();
    super::super::super::home::at_start(&mut h.state_mut().state, &[]);
    h.run_steps(3);
    assert!(tip_shown(&h));
    let (tx, rx) = std::sync::mpsc::channel();
    // #4480: a refusal of an operation in the document is recorded on it,
    // a document change that closes the start page (as a success does).
    // A job whose operation is gone records nothing, so the page returns.
    h.state_mut().state.gen_jobs.run_with("Gone1", rx);
    h.run_steps(3);
    assert!(!tip_shown(&h));
    assert!(
        h.query_by_role_and_label(Role::Button, "New project")
            .is_some()
    );
    tx.send(Err(camcraft_app::commands::CommandError::Machining(
        "test refusal".into(),
    )))
    .unwrap();
    h.run_steps(3);
    assert!(tip_shown(&h));
}

#[test]
fn a_refusal_of_an_existing_operation_closes_the_start_page() {
    let mut h = shell_harness();
    super::super::super::home::at_start(&mut h.state_mut().state, &[]);
    h.run_steps(3);
    assert!(tip_shown(&h));
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(3);
    assert!(!tip_shown(&h), "hidden while it generates");
    tx.send(Err(camcraft_app::commands::CommandError::Machining(
        "test refusal".into(),
    )))
    .unwrap();
    h.run_steps(3);
    // #4480: the refusal is recorded on the operation, a document change,
    // so the start page stays closed (as it does after a success).
    assert!(!tip_shown(&h));
    let w = &h.state().state.world;
    let e = camcraft_app::model::find_by_name(w, "Contour1").expect("the shell's operation");
    assert!(camcraft_app::operation::failure_of(w, &e).is_some(), "the refusal is recorded");
}

fn assert_tips_window_contents(h: &Harness<'static, ShellUi>) {
    // egui_kittest defaults HarnessBuilder::os to OperatingSystem::Nix on every host (#5307).
    let os = screen_os_name(h.ctx.os());
    for tip in camcraft_app::mcp::tips::all().unwrap() {
        let tip = tip.for_os(os);
        assert!(
            h.query_by_label(&tip.title).is_some(),
            "missing title {}",
            tip.id
        );
        assert!(
            h.query_by_label(&tip.text).is_some(),
            "missing shared text {}",
            tip.id
        );
        assert!(
            h.query_by_role_and_label(Role::Button, &format!("Show me: {}", tip.title))
                .is_some(),
            "missing guide action {}",
            tip.id
        );
    }
}

#[test]
fn help_opens_the_tips_window_without_changing_the_document() {
    let mut h = shell_harness();
    h.run();
    let version = h.state().state.doc_version;
    let history = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, "Help").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Tips").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Window, "Tips").is_some());
    assert_tips_window_contents(&h);
    assert_eq!(h.state().state.doc_version, version);
    assert_eq!(h.state().state.history.done_len(), history);
}

#[test]
fn help_tips_window_matches_the_screens_os() {
    for os in [
        egui::os::OperatingSystem::Mac,
        egui::os::OperatingSystem::Windows,
        egui::os::OperatingSystem::Nix,
    ] {
        let mut h = shell_harness();
        h.ctx.set_os(os);
        h.run();
        h.get_by_role_and_label(Role::Button, "Help").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, "Tips").click();
        h.run_steps(3);
        assert!(
            h.query_by_role_and_label(Role::Window, "Tips").is_some(),
            "{os:?} opens Tips window"
        );
        assert_tips_window_contents(&h);
        let undo = &camcraft_app::mcp::tips::all().unwrap()[1];
        let other = if os.is_mac() { "linux" } else { "macos" };
        assert!(
            h.query_by_label(&undo.for_os(other).text).is_none(),
            "{os:?} must not render the other platform's undo shortcut"
        );
    }
}

/// #6300 slice D: a guide that did not open is a word in the window and a
/// row of the Issues card; the reason is on no page.
#[test]
fn a_guide_that_did_not_open_is_a_word_and_a_row_of_the_card() {
    const WHY: &str = "no browser found (6300)";
    let mut h = shell_harness();
    h.state_mut().state.tips_open = true;
    h.run_steps(3);
    let tips = camcraft_app::mcp::tips::all().unwrap();
    let tip = tips.iter().find(|t| t.guide_link.is_some()).expect("a tip with a guide");
    let id = egui::Id::unique(("tip-guide", &tip.id));
    h.ctx.data_mut(|d| d.insert_temp(id, Some(Err::<(), String>(WHY.into()))));
    h.run_steps(3);
    assert!(h.query_all_by_label("Guide not opened - see Issues").count() >= 1, "the window says the word");
    assert!(h.query_by_label_contains(WHY).is_none(), "the reason is on no page");
    let st = &h.state().state;
    assert!(st.issues_view.reasons.get("Tips").is_some_and(|r| r.contains(WHY)), "the reason is in the Issues store");
    assert!(!st.status.contains(WHY), "{}", *st.status);
}
