//! #6302 slice H: the fixture dialogs' figure rows are kit rows of the form
//! seam (`prop_row`), not raw `egui::Grid` rows. A row's help rides its
//! label as the description, which only a seam row gives. Driven through the
//! real dialog code in a kittest harness; no pixels.
//! Gate map: covers ui::egui_app::fixture_vise_dialog,
//! ui::egui_app::fixture_plate_dialog, ui::egui_app::fixture_accessory_dialog.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

use crate::egui_app::fixture_library_dialog::window;

fn opened(cmd: CommandKind) -> Harness<'static, State> {
    let mut state = State::new();
    state.pending.push_back(cmd);
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1100.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    );
    h.run();
    h.run_steps(2);
    h
}

/// The help on a row's label. A kit row without help describes its label by
/// its own text, which is no help.
fn description(h: &Harness<'static, State>, label: &str) -> Option<String> {
    h.get_by_role_and_label(Role::Label, label).accesskit_node().description().filter(|d| d != label)
}

/// A self-centering vise's dovetail and grip rows carry their help on the
/// label; a row without help carries none.
#[test]
fn the_self_centering_vise_rows_carry_their_help_on_the_label() {
    let mut h = opened(CommandKind::BuiltinViseDialog(String::new()));
    h.get_by_label("80 mm self-centering").click();
    h.run_steps(3);
    let lip = description(&h, "Dovetail lip height").unwrap_or_default();
    assert!(lip.contains("A dovetail jaw"), "lip help: {lip:?}");
    let grip = description(&h, "Grip step depth").unwrap_or_default();
    assert!(grip.contains("A grip jaw"), "grip help: {grip:?}");
    assert_eq!(description(&h, "Min opening"), None, "a row without help has none");
}

/// The yaw row says why only quarter turns work, while the fit is on, and
/// says nothing otherwise.
#[test]
fn the_vise_yaw_row_names_the_quarter_turn_only_while_the_fit_is_on() {
    let mut state = State::new();
    let cmd = camcraft_app::commands::SetStock::new(
        &state.world,
        camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 },
        camcraft_app::schema::Location::default(),
    );
    state.history.execute(&state.world, cmd.expect("stock"));
    state.doc_version += 1;
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1100.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    );
    h.run_steps(3);
    // With a stock the fit is on at first: the yaw row says why.
    let yaw = description(&h, "Turn about Z (yaw)").unwrap_or_default();
    assert!(yaw.contains("Quarter turn"), "yaw hint: {yaw:?}");
    assert!(h.query_by_label("Jaw opening").is_none(), "a fit hides the typed opening");
    h.get_by_label("Fit to the stock (jaws open to it)").click();
    h.run_steps(3);
    assert_eq!(description(&h, "Turn about Z (yaw)"), None, "no hint while the fit is off");
    assert!(h.query_by_label("Jaw opening").is_some(), "by pose the opening is typed");
}

/// The plate dialog's figure and placement rows are seam rows: each label is
/// a label node and each field takes its name.
#[test]
fn the_plate_dialog_rows_name_their_fields() {
    let h = opened(CommandKind::FixturePlateDialog(String::new()));
    for label in ["Length (X)", "Pitch X", "First hole Y", "Thread diameter", "Corner X", "Corner Y", "Top Z", "Turn about Z (yaw)"] {
        let field = h.get_all_by_role_and_label(Role::SpinButton, label).count();
        assert_eq!(field, 1, "{label}: one field named by its row");
    }
}

/// A step block's Steps row and a jaw chuck's Grip row are seam rows too:
/// the step count is a named field, the grip choices sit in the row.
#[test]
fn the_accessory_steps_and_grip_rows_are_drawn() {
    let mut h = opened(CommandKind::AccessoryDialog(String::new()));
    assert!(h.query_by_role_and_label(Role::SpinButton, "Steps").is_none(), "parallels have no steps");
    h.get_by_label("Step block").click();
    h.run_steps(3);
    assert_eq!(h.get_all_by_role_and_label(Role::SpinButton, "Steps").count(), 1, "the step count is a named field");
    h.get_by_label("3-jaw chuck").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::SpinButton, "Steps").is_none(), "a chuck has no steps");
    for choice in ["Outside", "Inside (in a bore)"] {
        assert!(h.query_by_label(choice).is_some(), "the Grip row offers {choice}");
    }
}

/// Each label is one named field, and the fields stand in this order down
/// the dialog (strictly increasing top edge).
fn assert_rows_in_order(h: &Harness<'static, State>, what: &str, labels: &[&str]) {
    let mut last = f32::NEG_INFINITY;
    for label in labels {
        let fields: Vec<_> = h.query_all_by_role_and_label(Role::SpinButton, label).collect();
        assert_eq!(fields.len(), 1, "{what}: one field named {label:?}");
        let top = fields[0].rect().top();
        assert!(top > last, "{what}: {label:?} stands below the row before it ({top} vs {last})");
        last = top;
    }
}

/// The placement rows of the plate, accessory and profile dialogs and the
/// datum rows of the library insert dialog keep their rows and their order.
#[test]
fn the_pose_rows_of_the_fixture_dialogs_keep_their_order() {
    let h = opened(CommandKind::FixturePlateDialog(String::new()));
    assert_rows_in_order(&h, "plate", &["Corner X", "Corner Y", "Top Z", "Turn about Z (yaw)"]);
    let h = opened(CommandKind::AccessoryDialog(String::new()));
    assert_rows_in_order(&h, "accessory", &["Origin X", "Origin Y", "Origin Z", "Turn about Z (yaw)"]);
    let h = opened(CommandKind::ProfileFixtureDialog(String::new()));
    assert_rows_in_order(&h, "profile", &["Origin X", "Origin Y", "Origin Z", "Turn about Z (yaw)"]);

    let mut state = State::new();
    state.fixture_lib_dir = Some(std::env::temp_dir().join(format!("camcraft-ui-fixrows-{}", std::process::id())));
    state.open_fixture_library_insert(String::new());
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1100.0)).build_ui_state(|ui, st: &mut State| window(ui.ctx(), st), state);
    h.run_steps(3);
    assert_rows_in_order(&h, "library datum", &["X", "Y", "Z", "Tilt about X (roll)", "Tilt about Y (pitch)", "Turn about Z (yaw)"]);
}
