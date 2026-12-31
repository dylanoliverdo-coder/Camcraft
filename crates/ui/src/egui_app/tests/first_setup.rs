//! #322's frame test: a new document has its first setup (flow slice 5),
//! reaches the Setups page from the browser and from the ribbon, and
//! "New setup" makes a second one that undo takes away again.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;

impl ShellUi {
    /// A new document as the window opens it (`Shell::new`): its first setup
    /// (flow slice 5), no seed.
    pub(in crate::egui_app) fn fresh() -> Self {
        let mut sh = Self::blank();
        sh.state.setup_groups = Default::default();
        sh.state.start_with_setup();
        sh
    }
}

mod default_machine;

/// The window on a new document.
fn fresh_harness() -> Harness<'static, ShellUi> {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::fresh())
}

/// A window on a document that names no setup.
fn unnamed_harness() -> Harness<'static, ShellUi> {
    Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank())
}

#[test]
fn a_fresh_document_has_a_setup_and_reaches_its_page() {
    let mut harness = fresh_harness();
    harness.run();
    let names = |h: &Harness<'static, ShellUi>| camcraft_app::setup::names(&h.state().state.world);
    assert_eq!(names(&harness), ["Setup1"], "a new document starts with a setup");
    assert!(!harness.state().state.history.can_undo(), "and with nothing to undo");

    let (_, leaves) = panes::browser_rows(&harness.state().state);
    assert_eq!(leaves.first(), Some(&panes::Leaf::Setup("Setup1".into())), "the tree starts with it");

    // The ribbon: a real click on Setup adds the next setup and opens its page (#7698).
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Setup").click();
    harness.run_steps(2);
    assert_eq!(camcraft_app::setup::names(&harness.state().state.world).len(), 2, "the click made the next setup");
    assert_eq!(harness.state().state.ui_target, UiTarget::SetupNode("Setup2".into(), crate::state::SetupPage::Settings));
    // The Browser: the row of the first setup opens its page.
    crate::actions::target(&mut harness.state_mut().state, UiTarget::None);
    harness.get_by_label("Browser: Setup1").click();
    harness.run_steps(2);
    assert_eq!(harness.state().state.ui_target, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    assert!(harness.query_by_label("Create first setup").is_none());

    // The page's menu makes one more setup through the queue.
    harness.get_by_label(crate::egui_app::setup_home::MENU_NAME).click();
    harness.run_steps(3);
    harness.get_by_label("New setup").click();
    harness.run_steps(2);
    assert_eq!(names(&harness), ["Setup1", "Setup2", "Setup3"]);
    crate::actions::undo(&mut harness.state_mut().state);
    harness.run_steps(2);
    assert_eq!(names(&harness), ["Setup1", "Setup2"], "undo takes the third setup and keeps the others");
}
