//! #9761: Library > Cut recipes... with no operation in the document, and with an operation
//! that is not selected. The window opens each time, and where a button has nothing to act on
//! the window says in one sentence what to do first.
//! Gate map: covers ui::egui_app::browser_pane::cut_recipe_dialog, ui::egui_app::panes (library_menu).
//! Provenance: our own tests over our own window; no vendor material.

use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::operation::{OpType, seed_params};

use super::super::structural::painted;
use super::*;
use crate::egui_app::browser_pane::cut_recipe_dialog::{APPLY_TITLE, set_test_library_path};

const EMPTY_LIBRARY: &str = "The recipe library is empty: save a recipe first (right-click an operation in the Browser, then Save as Cut Recipe).";
const NO_PICK: &str = "Apply to Current Pick needs a pick: pick a model or operation geometry and reopen this list.";

/// A shell with a recipe library of its own, holding `recipes`, and Library > Cut recipes opened
/// with two clicks.
fn opened(tag: &str, seeded: bool, recipes: &[&str]) -> H {
    let dir = std::env::temp_dir().join(format!("camcraft-9761-{tag}-{}", std::process::id()));
    let path = cut_recipe::library_path(&dir);
    let _ = std::fs::remove_file(&path);
    let shell = if seeded { ShellUi::seeded() } else { ShellUi::blank() };
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, shell);
    set_test_library_path(&h.ctx, path.clone());
    for name in recipes {
        let recipe = CutRecipe { name: (*name).into(), tool: "T1".into(), material: None, params: seed_params(OpType::Contour.ordinal()), spindle_rpm: None, open_feeds: Default::default() };
        cut_recipe::add(&path, recipe, false).expect("a recipe in the library");
    }
    h.run_steps(3);
    if seeded {
        // Nothing is selected in the Browser: the operation stays in the document.
        h.state_mut().state.pending.push_back(crate::state::CommandKind::Select(None));
        h.run_steps(3);
    }
    h.get_by_role_and_label(Role::Button, panes::library_menu::LIBRARY_MENU).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, panes::library_menu::RECIPES).click();
    h.run_steps(4);
    h
}

fn says(h: &H, text: &str) -> bool {
    painted(h).iter().any(|(t, _)| t == text)
}

fn on(h: &H, button: &str) -> bool {
    !h.get_by_role_and_label(Role::Button, button).accesskit_node().is_disabled()
}

/// No operation, no recipe: the window opens, nothing in it can act, and it says what to do first.
#[test]
fn with_no_operation_and_no_recipe_the_window_says_to_save_a_recipe_first() {
    let h = opened("empty", false, &[]);
    assert!(camcraft_app::setup::operation_order(&h.state().state.world).is_empty(), "the document has no operation");
    assert!(says(&h, APPLY_TITLE), "the window opens");
    assert!(says(&h, EMPTY_LIBRARY), "the window says what to do first");
    assert!(says(&h, NO_PICK), "and why the pick button has nothing to act on");
    for button in ["Apply to Stock", "Apply to Current Pick", "Rename\u{2026}", "Delete\u{2026}"] {
        assert!(!on(&h, button), "{button} is off with no recipe");
    }
}

/// No operation, a recipe: Apply to Stock refuses on the status line (its tool is not in the
/// document) and no operation is made; Apply to Current Pick has no pick: it changes nothing and
/// the window keeps its sentence.
#[test]
fn with_no_operation_the_buttons_refuse_or_change_nothing_and_say_so() {
    let mut h = opened("none", false, &["Alpha"]);
    assert!(!says(&h, EMPTY_LIBRARY), "the library has a recipe");
    h.get_by_label("Alpha").click();
    h.run_steps(3);
    assert!(on(&h, "Apply to Stock") && on(&h, "Rename\u{2026}"), "a recipe is selected");
    h.get_by_role_and_label(Role::Button, "Apply to Current Pick").click();
    h.run_steps(3);
    assert!(says(&h, APPLY_TITLE) && says(&h, NO_PICK), "no pick: the window stays and keeps its sentence");
    assert!(camcraft_app::setup::operation_order(&h.state().state.world).is_empty(), "no operation was made");
    h.get_by_role_and_label(Role::Button, "Apply to Stock").click();
    h.run_steps(4);
    let st = &h.state().state;
    assert!(st.status.contains("its tool 'T1' is not in the document"), "the refusal says why: {:?}", *st.status);
    assert!(camcraft_app::setup::operation_order(&st.world).is_empty(), "a refused recipe makes no operation");
}

/// An operation in the document and nothing selected in the Browser: the window opens, names
/// the pick it would use, and a recipe whose tool is not in the document is refused with the reason.
#[test]
fn with_an_operation_that_is_not_selected_the_window_opens_and_names_its_pick() {
    let h = opened("unsel", true, &[]);
    assert!(says(&h, APPLY_TITLE) && says(&h, EMPTY_LIBRARY), "the window opens and says what to do first");
    let mut h = opened("unsel-one", true, &["Alpha"]);
    assert!(h.state().state.selected_names().is_empty(), "nothing is selected");
    assert!(painted(&h).iter().any(|(t, _)| t.starts_with("Current pick is ")), "the window names its pick");
    h.get_by_label("Alpha").click();
    h.run_steps(3);
    let before = camcraft_app::setup::operation_order(&h.state().state.world).len();
    h.get_by_role_and_label(Role::Button, "Apply to Current Pick").click();
    h.run_steps(4);
    let st = &h.state().state;
    assert!(st.status.contains("its tool 'T1' is not in the document"), "the refusal says why: {:?}", *st.status);
    assert_eq!(camcraft_app::setup::operation_order(&st.world).len(), before, "a refused recipe makes no operation");
}
