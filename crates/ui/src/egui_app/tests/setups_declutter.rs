//! #1104: a setup's alignment, work offset, workholding and tool list live on
//! its own page, each in its group. Flow slice 9: the list of setups is the
//! Browser, and the "Setups" page went.
//! #1197: the workholding is in the Workholding group in every state.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::egui_app::setup_home.

use super::*;
use crate::state::SetupPage;
use egui_kittest::kittest::NodeT;

// #771: the orientation section's dropdowns (Axes expanded by default)
// stand in for the old separate alignment / plane rows.
const MOVED: [&str; 3] = ["Plane orientation", "Part axes", "Work offset"];

fn cube_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl")
}

/// Whether any painted label on a page contains `text` (the page may repeat one;
/// the browser tree always shows its own `Browser: ...` rows, #1989).
fn shows(h: &Harness<'static, ShellUi>, text: &str) -> bool {
    h.query_all_by_label_contains(text)
        .any(|n| n.accesskit_node().label().is_none_or(|l| !l.starts_with("Browser: ")))
}

fn open(h: &mut Harness<'static, ShellUi>, t: UiTarget) {
    crate::actions::target(&mut h.state_mut().state, t);
    h.run_steps(3);
}

fn two_setups_and_a_plate() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        for _ in 0..2 {
            st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
            st.drain_actions();
        }
        st.pending.push_back(CommandKind::ImportFile(cube_path()));
        st.settle();
        st.pending.push_back(CommandKind::TagFixture { name: "cube".into(), setup: Some("Setup1".into()) });
        st.drain_actions();
    }
    h
}

#[test]
fn each_setup_page_keeps_its_settings() {
    let mut h = two_setups_and_a_plate();
    for name in ["Setup1", "Setup2"] {
        h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(name.into())));
        h.state_mut().state.drain_actions();
        open(&mut h, UiTarget::SetupNode(name.into(), SetupPage::Settings));
        open(&mut h, UiTarget::Wcs);
        for text in MOVED {
            assert!(shows(&h, text), "{name} page shows {text:?}");
        }
        open(&mut h, UiTarget::SetupNode(name.into(), SetupPage::Fixtures));
        assert!(shows(&h, "orkholding"), "{name} fixtures page shows Workholding");
        open(&mut h, UiTarget::SetupNode(name.into(), SetupPage::Tools));
        assert!(shows(&h, "Time and travel"), "{name} tools group shows the tool list");
    }
}

/// #1197: a document that names no setup has its workholding in the same group.
#[test]
fn a_document_without_setups_has_its_workholding_in_the_group() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank());
    open(&mut h, UiTarget::SetupNode(String::new(), SetupPage::Settings));
    for text in ["Time and travel", "Add workholding"] {
        assert!(!shows(&h, text), "{text:?} is folded");
    }
    open(&mut h, UiTarget::SetupNode(String::new(), SetupPage::Fixtures));
    assert!(shows(&h, "Add workholding"));
    open(&mut h, UiTarget::SetupNode(String::new(), SetupPage::Tools));
    assert!(shows(&h, "Time and travel"), "the tool list is in the Tools group");
}

/// #1197: with one setup the workholding is one click away.
#[test]
fn one_setup_keeps_workholding_in_its_group() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1400.0))
        .build_ui_state(frame, ShellUi::fresh());
    open(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    assert!(!shows(&h, "Add workholding"), "folded");
    h.get_by_label("Workholding group").click();
    h.run_steps(3);
    assert!(shows(&h, "Add workholding"), "one click away");
}
