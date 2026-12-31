//! #4464: the Stock page queues one command for a quick op or a recipe edit.
//! Provenance: our own Stock page, app commands and egui test harness.

use camcraft_app::commands::{CreateSketchRecipe, RecipePlacement};
use camcraft_app::operation::HeightReference;
use camcraft_app::sketch;
use camcraft_app::sketch_recipe::{PolygonSize, SketchRecipe};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::dxf_profile::apply_box_stock;
use super::*;

mod hole_pattern;

const ADD: &str = "Add quick op";
const APPLY: &str = "Apply recipe";
const TOOL: &str = "EM-0400-2FL";
type H = Harness<'static, ShellUi>;

fn stock_page(mut shell: ShellUi) -> H {
    shell.state.ui_target = UiTarget::Stock;
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1600.0))
        .build_ui_state(frame_undrained, shell);
    h.run_steps(2);
    h
}

fn open_combo(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::ComboBox, label).click();
    h.run_steps(2);
}

fn choose(h: &mut H, option: &str) {
    h.get_by_label(option).click();
    h.run_steps(2);
}

fn type_number(h: &mut H, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).scroll_to_me();
    h.run_steps(4);
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run();
    h.get_by_role_and_label(Role::SpinButton, label).type_text(text);
    h.run_steps(2);
}

#[test]
fn stock_quick_op_shows_each_shape_and_adds_one_contour() {
    let mut shell = ShellUi::blank();
    apply_box_stock(&mut shell.state);
    let mut h = stock_page(shell);
    assert!(h.get_by_role_and_label(Role::Button, ADD).accesskit_node().is_disabled());
    for label in ["Width (X)", "Height (Y)", "Corner radius"] {
        h.get_by_role_and_label(Role::SpinButton, label);
    }

    open_combo(&mut h, "Profile shape");
    for label in ["Rectangle", "Circle", "Obround", "Polygon"] {
        assert!(h.query_by_label(label).is_some(), "the shape menu offers {label}");
    }
    choose(&mut h, "Circle");
    h.get_by_role_and_label(Role::SpinButton, "Diameter");
    assert!(h.query_by_label("Width (X)").is_none());
    open_combo(&mut h, "Profile shape");
    choose(&mut h, "Obround");
    h.get_by_role_and_label(Role::SpinButton, "Length");
    h.get_by_role_and_label(Role::SpinButton, "Width");
    assert!(h.query_by_label("Diameter").is_none());
    open_combo(&mut h, "Profile shape");
    choose(&mut h, "Polygon");
    h.get_by_role_and_label(Role::TextInput, "Sides");
    h.get_by_role_and_label(Role::SpinButton, "Polygon size");
    assert!(h.query_by_label("Length").is_none());
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Measure").value().as_deref(), Some("Across flats"));
    open_combo(&mut h, "Measure");
    choose(&mut h, "Across corners");
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Measure").value().as_deref(), Some("Across corners"));
    assert!(h.state().state.pending.is_empty(), "form choices only update the draft");

    rack(&mut h.state_mut().state, &[TOOL]);
    h.run_steps(2);
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Tool").value().as_deref(), Some(TOOL));
    type_number(&mut h, "Depth", "2.5");
    assert!(h.state().state.pending.is_empty(), "typing only updates the draft");
    let add = h.get_by_role_and_label(Role::Button, ADD);
    assert!(!add.accesskit_node().is_disabled());
    add.click();
    h.run_steps(2);

    let st = &mut h.state_mut().state;
    let recipe = SketchRecipe::Polygon { sides: 6, diameter: 10.0, size: PolygonSize::AcrossCorners };
    assert_eq!(st.pending.len(), 1, "one click queued {:?}", st.pending);
    assert!(matches!(
        st.pending.front(),
        Some(CommandKind::AddQuickOp { recipe: Ok(value), tool, depth })
            if *value == recipe && tool == TOOL && *depth == 2.5
    ));
    let before = st.history.done_len();
    st.drain_actions();
    let profiles = sketch::sketches(&st.world);
    let [(profile, entity)] = profiles.as_slice() else { panic!("one profile: {}", st.status) };
    assert_eq!(sketch::sketch_of(&st.world, entity).unwrap().recipe, Some(recipe));
    let operations: Vec<_> = model::named_entities(&st.world)
        .into_iter()
        .filter_map(|(name, entity)| model::operation_of(&st.world, &entity).map(|op| (name, op)))
        .collect();
    let [(operation, op)] = operations.as_slice() else { panic!("one operation: {}", st.status) };
    let OpParams::Contour { top_z, bottom_z, .. } = &op.params else { panic!("expected a 2D Contour") };
    assert_eq!(*top_z, Height::of(HeightReference::TopOfStock, 0.0));
    assert_eq!(*bottom_z, Height::of(HeightReference::TopOfStock, -2.5));
    assert_eq!(op.src, SrcRef::Entity(profile.clone()));
    assert_eq!(st.history.done_len(), before + 1);
    assert!(st.history.undo(&st.world));
    assert!(sketch::sketches(&st.world).is_empty());
    assert!(model::find_by_name(&st.world, operation).is_none());
}

#[test]
fn stock_profile_row_edits_recipe_with_one_command_and_keeps_placement() {
    let mut shell = ShellUi::blank();
    let st = &mut shell.state;
    apply_box_stock(st);
    let placed = RecipePlacement { x: 12.0, y: 4.0, angle_deg: 30.0, name: Some("Ring".into()) };
    let original = SketchRecipe::Circle { diameter: 10.0 };
    let create = CreateSketchRecipe::new(&st.world, None, original, &placed).expect("circle profile");
    st.history.execute(&st.world, create);
    let placement = |st: &State| {
        sketch::find(&st.world, "Ring")
            .and_then(|(e, _)| model::transform_of(&st.world, &e))
            .and_then(sketch::face_placement)
    };
    let at = placement(st).expect("profile placement");
    let mut h = stock_page(shell);
    for label in ["Place profile", "Hide profile", "Delete profile"] {
        h.get_by_role_and_label(Role::Button, label);
    }
    type_number(&mut h, "Diameter", "18");
    assert!(h.state().state.pending.is_empty(), "typing only updates the draft");
    h.get_by_role_and_label(Role::Button, APPLY).click();
    h.run_steps(2);

    let st = &mut h.state_mut().state;
    let updated = SketchRecipe::Circle { diameter: 18.0 };
    assert_eq!(st.pending.len(), 1, "one click queued {:?}", st.pending);
    assert!(matches!(
        st.pending.front(),
        Some(CommandKind::EditSketchRecipe { name, recipe: Ok(value) }) if name == "Ring" && *value == updated
    ));
    let before = st.history.done_len();
    st.drain_actions();
    let current = |st: &State| sketch::find(&st.world, "Ring").unwrap().1.recipe;
    assert_eq!(current(st), Some(updated));
    assert_eq!(placement(st), Some(at));
    assert_eq!(st.history.done_len(), before + 1);
    assert!(st.history.undo(&st.world));
    assert_eq!(current(st), Some(original));
}

#[test]
fn stock_quick_op_reports_exact_refusals_without_adding_entities() {
    let mut shell = ShellUi::blank();
    rack(&mut shell.state, &[TOOL]);
    let mut h = stock_page(shell);
    h.get_by_role_and_label(Role::Button, ADD).click();
    h.run_steps(2);

    let st = &mut h.state_mut().state;
    let before = st.history.done_len();
    st.drain_actions();
    assert_eq!(st.status, "the document has no stock - make a stock first, then place the rectangle on it");
    assert_eq!(st.history.done_len(), before);
    assert!(sketch::sketches(&st.world).is_empty());

    apply_box_stock(st);
    h.run_steps(2);
    type_number(&mut h, "Depth", "-1");
    h.get_by_role_and_label(Role::Button, ADD).click();
    h.run_steps(2);
    let st = &mut h.state_mut().state;
    let before = st.history.done_len();
    st.drain_actions();
    assert_eq!(st.status, r#""depth" must be a positive number of mm, got -1"#);
    assert_eq!(st.history.done_len(), before);
    assert!(sketch::sketches(&st.world).is_empty());
    assert!(!model::named_entities(&st.world).iter().any(|(_, e)| model::is_operation(&st.world, e)));

    type_number(&mut h, "Depth", "bad");
    h.get_by_role_and_label(Role::Button, ADD).scroll_to_me();
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, ADD).click();
    h.run_steps(2);
    assert!(h.query_by_label("Enter a finite number; previous value kept.").is_some());
    assert!(h.get_by_role_and_label(Role::Button, ADD).accesskit_node().is_disabled());
    assert!(h.state().state.pending.is_empty(), "invalid text queues no command");
}
