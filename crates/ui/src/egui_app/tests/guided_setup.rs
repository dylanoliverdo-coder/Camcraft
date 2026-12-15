//! Structural and layout checks for the New setup guide (#4568).
//! Provenance: our own setup workflow, tested through the shell's AccessKit tree.
//! Gate map: covers ui::egui_app::guided_setup, ui::egui_app::layout::guide, ui::state_guided_setup.

use super::*;
use crate::egui_app::guided_setup::{CONFIRM, ENTRY, TITLE};
use crate::state::guided_setup::GuidedSetup;
use camcraft_app::project::save_text;
use camcraft_app::stock::StockShape;
use camcraft_app::{setup, setup_mount};
use egui::accesskit::{Action, ActionData, ActionRequest, Role, Toggled};
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn blank() -> H {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank())
}

fn click(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    h.run_steps(3);
}

fn check(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::CheckBox, label).click();
    h.run_steps(3);
}

fn disabled(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

fn open(h: &mut H, normal: &str) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Setups);
    h.run_steps(3);
    assert!(
        !disabled(h, normal),
        "the ordinary creation action stays available"
    );
    click(h, ENTRY);
    assert!(h.get_by_label("Step 1 of 4: Machine").is_focused());
}

fn draft(h: &mut H) -> &mut GuidedSetup {
    h.state_mut()
        .state
        .setups_ui
        .guide
        .as_mut()
        .expect("guide open")
}

fn document(h: &H) -> String {
    save_text(&h.state().state.world).expect("project text")
}

#[test]
fn guided_setup_keeps_fields_on_back_and_cancel_preserves_history() {
    let mut h = blank();
    {
        let st = &mut h.state_mut().state;
        st.run(CommandKind::CreateSetup {
            name: None,
            datum_from: None,
        });
        assert!(st.history.undo(&st.world));
    }
    let before = document(&h);
    let history = h.state().state.history.done_entry_ids();
    open(&mut h, "Create first setup");
    assert!(disabled(&h, "Back"));
    click(&mut h, "Next");
    assert!(h.get_by_label("Step 2 of 4: Stock").is_focused());
    check(&mut h, "Replace stock with a block");
    h.get_by_role_and_label(Role::SpinButton, "X size");
    draft(&mut h).block_size[0] = 0.0;
    h.run_steps(3);
    assert!(disabled(&h, "Next"));
    h.get_by_label_contains("stock parameters must be finite and positive");
    let checks = draft(&mut h).validation_checks;
    h.run_steps(3);
    assert_eq!(
        draft(&mut h).validation_checks,
        checks,
        "a still frame reuses validation"
    );
    click(&mut h, "Back");
    click(&mut h, "Next");
    assert_eq!(draft(&mut h).block_size[0], 0.0);
    assert!(disabled(&h, "Next"));
    click(&mut h, "Cancel");
    assert!(h.state().state.setups_ui.guide.is_none());
    assert_eq!(document(&h), before);
    assert_eq!(h.state().state.history.done_entry_ids(), history);
    assert!(h.state().state.history.can_redo());
}

#[test]
fn guided_setup_finishes_on_a_later_setup_and_undoes_as_one_step() {
    let mut h = blank();
    h.state_mut().state.run(CommandKind::CreateSetup {
        name: None,
        datum_from: None,
    });
    let before = document(&h);
    let depth = h.state().state.history.done_len();
    let document_machine = setup_mount::document_machine(&h.state().state.world);
    open(&mut h, "New setup");
    h.get_by_role_and_label(Role::ComboBox, "Machine").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "VMC 3-axis").click();
    h.run_steps(3);
    click(&mut h, "Next");
    check(&mut h, "Define a block");
    click(&mut h, "Next");
    assert!(h.get_by_label("Step 3 of 4: Work origin").is_focused());
    check(&mut h, "Place the origin at XYZ");
    h.get_by_role_and_label(Role::SpinButton, "Origin Z")
        .click();
    h.run();
    h.input_mut().events.push(egui::Event::Text("30".into()));
    h.run_steps(2);
    // Numeric text commits on Enter or focus loss (#4658).
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(draft(&mut h).origin.z, 30.0);
    click(&mut h, "Next");
    assert!(h.get_by_label("Step 4 of 4: Review").is_focused());
    assert!(h.query_by_label(CONFIRM).is_none());
    assert_eq!(document(&h), before, "no changes before Finish");
    click(&mut h, "Finish");

    let state = &h.state().state;
    assert!(state.setups_ui.guide.is_none());
    assert_eq!(state.history.done_len(), depth + 1);
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup2"));
    assert!(setup_mount::own_machine(&state.world, Some("Setup2")).is_some());
    assert!(setup_mount::own_machine(&state.world, Some("Setup1")).is_none());
    assert_eq!(
        setup_mount::document_machine(&state.world),
        document_machine
    );
    assert!(setup::stock_entity(&state.world, Some("Setup1")).is_none());
    let stock = setup::stock_entity(&state.world, Some("Setup2")).expect("private stock");
    assert_eq!(
        model::stock_def_of(&state.world, &stock),
        Some(StockShape::Box {
            dx: 60.0,
            dy: 60.0,
            dz: 30.0
        })
    );
    let wcs = setup::wcs_entity(&state.world, Some("Setup2")).expect("private work origin");
    assert_eq!(
        model::location_of(&state.world, &wcs).expect("pose").z,
        30.0
    );

    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(document(&h), before);
    assert_eq!(h.state().state.history.done_len(), depth);
}

#[test]
fn guided_first_setup_warns_before_edits_to_legacy_operations() {
    let mut h = shell_harness();
    let state = &h.state().state;
    assert!(setup::names(&state.world).is_empty());
    let stock = setup::stock_entity(&state.world, None).expect("legacy stock");
    let wcs = setup::wcs_entity(&state.world, None).expect("legacy G54");
    let pose = model::transform_of(&state.world, &wcs).expect("legacy pose");
    let before = document(&h);
    let depth = state.history.done_len();
    open(&mut h, "Create first setup");
    click(&mut h, "Next");
    check(&mut h, "Replace stock with a block");
    assert_eq!(
        h.get_by_role_and_label(Role::CheckBox, "Replace stock with a block")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True),
        "the pointer click enables the stock fields"
    );
    // Send the spinner's numeric action. A pointer click followed by text
    // depends on the centered modal's layout and on entering text edit mode.
    let size = h.get_by_role_and_label(Role::SpinButton, "Z size");
    assert_eq!(size.accesskit_node().numeric_value(), Some(34.0));
    let (target_node, target_tree) = size.accesskit_node().locate();
    h.event(egui::Event::AccessKitActionRequest(ActionRequest {
        target_node,
        target_tree,
        action: Action::SetValue,
        data: Some(ActionData::NumericValue(40.0)),
    }));
    h.run_steps(3);
    assert_eq!(
        h.get_by_role_and_label(Role::SpinButton, "Z size")
            .accesskit_node()
            .numeric_value(),
        Some(40.0),
        "the stock field reports the edited value before Review"
    );
    assert_eq!(draft(&mut h).block_size[2], 40.0);
    click(&mut h, "Next");
    click(&mut h, "Next");
    h.get_by_label_contains("Existing unassigned operations use the first setup");
    h.get_by_label_contains("Confirm these changes before finishing.");
    assert!(disabled(&h, "Finish"));
    assert_eq!(document(&h), before);
    assert_eq!(h.state().state.history.done_len(), depth);

    // Activate the checkbox itself, independent of the position of its
    // row in the scroll area of the centered modal.
    let confirm = h.get_by_role_and_label(Role::CheckBox, CONFIRM);
    assert_eq!(confirm.accesskit_node().toggled(), Some(Toggled::False));
    confirm.click_accesskit();
    h.run_steps(3);
    assert_eq!(
        h.get_by_role_and_label(Role::CheckBox, CONFIRM)
            .accesskit_node()
            .toggled(),
        Some(Toggled::True),
        "the UI action must activate the confirmation checkbox"
    );
    assert!(
        draft(&mut h).confirm,
        "confirmation reaches the guide draft"
    );
    assert!(!disabled(&h, "Finish"));
    assert_eq!(document(&h), before);
    assert_eq!(h.state().state.history.done_len(), depth);

    click(&mut h, "Finish");
    let state = &h.state().state;
    assert!(state.setups_ui.guide.is_none());
    assert_eq!(state.history.done_len(), depth + 1);
    assert_eq!(
        setup::stock_entity(&state.world, Some("Setup1")),
        Some(stock)
    );
    assert!(matches!(
        model::stock_def_of(&state.world, &stock),
        Some(StockShape::Box { dz, .. }) if dz == 40.0
    ));
    assert_eq!(setup::wcs_entity(&state.world, Some("Setup1")), Some(wcs));
    assert_eq!(model::transform_of(&state.world, &wcs), Some(pose));
    let op = model::find_by_name(&state.world, "Contour1").expect("legacy operation");
    assert!(
        model::operation_of(&state.world, &op)
            .expect("operation")
            .setup
            .is_none()
    );
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(document(&h), before);
    assert_eq!(h.state().state.history.done_len(), depth);
}

#[test]
fn layout_window_guided_setup() {
    let mut h = blank();
    open(&mut h, "Create first setup");
    let layouts = [
        ("Step 1 of 4: Machine", Role::ComboBox, "Machine", "Next"),
        (
            "Step 2 of 4: Stock",
            Role::CheckBox,
            "Replace stock with a block",
            "Next",
        ),
        (
            "Step 3 of 4: Work origin",
            Role::CheckBox,
            "Place the origin at XYZ",
            "Next",
        ),
        ("Step 4 of 4: Review", Role::Label, "New setup", "Finish"),
    ];
    for (heading, role, field, forward) in layouts {
        let top = h.get_by_label(TITLE).rect();
        let heading = h.get_by_label(heading).rect();
        let field = h.get_by_role_and_label(role, field).rect();
        let back = h.get_by_role_and_label(Role::Button, "Back").rect();
        let next = h.get_by_role_and_label(Role::Button, forward).rect();
        let cancel = h.get_by_role_and_label(Role::Button, "Cancel").rect();
        assert!(top.bottom() <= heading.top() && heading.bottom() <= field.top());
        assert!(
            field.bottom() <= back.top(),
            "navigation stays below the content"
        );
        assert!(back.right() <= next.left() && next.right() <= cancel.left());
        assert!(cancel.bottom() < 720.0 && cancel.right() < 1280.0);
        if forward == "Next" {
            click(&mut h, forward);
        }
    }
}

/// Every painted shape of the last frame, flattened.
fn painted<S>(h: &Harness<'_, S>) -> Vec<egui::Shape> {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            s => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// The ink of the painted text that contains `text`.
pub(super) fn text_ink<S>(h: &Harness<'_, S>, text: &str) -> Option<egui::Color32> {
    painted(h).into_iter().find_map(|s| match s {
        egui::Shape::Text(t) if t.galley.text().contains(text) => t.galley.job.sections.first().map(|s| s.format.color),
        _ => None,
    })
}

/// Whether a rectangle filled with `fill` lies under the centre of `r`.
pub(super) fn filled_under<S>(h: &Harness<'_, S>, r: egui::Rect, fill: egui::Color32) -> bool {
    painted(h).into_iter().any(|s| matches!(s, egui::Shape::Rect(x) if x.fill == fill && x.rect.contains(r.center())))
}

/// #4835: the "not yet" reason is a plain label (a hint, not an alert)
/// beside the shared navigation, and Next turns disabled while it shows.
/// Its paint (dim ink, the accent on Next) is pinned by
/// `layout_window_guided_setup_hint`.
#[test]
fn the_not_yet_reason_is_a_hint_and_next_is_the_primary_action() {
    let mut h = blank();
    open(&mut h, "Create first setup");
    assert!(!disabled(&h, "Next"), "Next is the action of a complete step");
    click(&mut h, "Next");
    check(&mut h, "Replace stock with a block");
    draft(&mut h).block_size[0] = 0.0;
    h.run_steps(3);
    assert!(disabled(&h, "Next"));
    let why = "stock parameters must be finite and positive";
    let hint = h.get_by_label_contains(why);
    assert_eq!(hint.accesskit_node().role(), Role::Label, "a hint label, not an alert");
    for nav in ["Back", "Next", "Cancel"] {
        assert_eq!(h.get_by_role_and_label(Role::Button, nav).accesskit_node().role(), Role::Button);
    }
}

/// #4835: the paint of the shared navigation. Next / Finish wears the
/// accent fill (the action bar's primary) and Back does not; the "not yet"
/// reason is in the theme's dim text, not the error ink, and sits above
/// the navigation row.
#[test]
fn layout_window_guided_setup_hint() {
    let mut h = blank();
    open(&mut h, "Create first setup");
    let t = crate::egui_app::theme::current();
    let next = h.get_by_role_and_label(Role::Button, "Next").rect();
    assert!(filled_under(&h, next, t.accent), "Next wears the accent fill");
    let back = h.get_by_role_and_label(Role::Button, "Back").rect();
    assert!(!filled_under(&h, back, t.accent), "Back stays a plain button");
    click(&mut h, "Next");
    check(&mut h, "Replace stock with a block");
    draft(&mut h).block_size[0] = 0.0;
    h.run_steps(3);
    let why = "stock parameters must be finite and positive";
    let ink = text_ink(&h, why).expect("the reason shows");
    assert_ne!(ink, h.ctx.global_style().visuals.error_fg_color, "a hint, not an error");
    assert_eq!(ink, t.text_dim, "the theme's dim text");
    let hint = h.get_by_label_contains(why).rect();
    let back = h.get_by_role_and_label(Role::Button, "Back").rect();
    assert!(hint.bottom() <= back.top(), "the reason sits above the navigation row");
}
