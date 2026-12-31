//! #1440: the Workholding group keeps what the Fixtures page showed: the empty
//! message, each fixture's row and verbs, the machine table (in the Machine
//! group), the adds and the conditional Mark (in the menu of one button), and
//! every input's accessible name (#1119 / #1432). Provenance: our own page law.

use super::*;
use crate::state::SetupPage;

// #5960: the fixture profile vertices on the kit Grid.
#[path = "fixture_points_grid.rs"]
mod fixture_points_grid;

use crate::egui_app::fixture_menu_util::{add, item_menu};
use crate::egui_app::fixtures_page::{ADDS, NONE_YET as EMPTY};

/// Tall enough that the place draft (three angles and the quarter-turn
/// buttons, #2174) and the plate place form both draw unscrolled.
fn blank() -> Harness<'static, ShellUi> {
    Harness::builder().with_size(Vec2::new(1280.0, 1600.0)).build_ui_state(frame, ShellUi::blank())
}

/// A blank window with one setup, its Fixtures page not yet open.
fn blank_with_setup() -> Harness<'static, ShellUi> {
    let mut h = blank();
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.drain_actions();
    h
}

fn open(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    h.run_steps(3);
}

/// One setup, a cube marked as its fixture, a built-in vise and a plate
/// with a dowel grid.
fn furnished() -> Harness<'static, ShellUi> {
    let mut h = blank_with_setup();
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::ImportFile(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl"),
        ));
        st.settle();
        st.pending.push_back(CommandKind::TagFixture { name: "cube".into(), setup: Some("Setup1".into()) });
        let mut p = camcraft_app::plate::preset("12 x 12 in").map(camcraft_app::plate::PlatePreset::params).expect("preset");
        // A dowel grid, so the place form can offer its dowel pair.
        p.dowels = Some(camcraft_app::plate::Dowels {
            pitch_x: 50.0,
            pitch_y: 50.0,
            offset_x: 25.0,
            offset_y: 25.0,
            diameter: 10.0,
        });
        st.pending.push_back(CommandKind::InsertFixturePlate {
            setup: Some("Setup1".into()),
            params: p,
            on_table: false,
            pos: [0.0; 3],
            yaw_deg: 0.0,
        });
        let six = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).expect("6 in");
        st.pending.push_back(CommandKind::InsertBuiltinVise {
            setup: Some("Setup1".into()),
            params: six,
            fit_stock: false,
            pos: [0.0, 0.0, 300.0],
            yaw_deg: 0.0,
        });
        st.drain_actions();
    }
    open(&mut h);
    h
}

fn rect(h: &Harness<'static, ShellUi>, l: &str) -> egui::Rect {
    h.get_by_label(l).rect()
}

#[test]
fn the_group_has_an_item_for_each_fixture_and_one_button_under_them() {
    let mut h = furnished();
    let (hold, under) = (rect(&h, "Workholding group"), rect(&h, "Add workholding"));
    assert!(h.query_by_label(EMPTY).is_none(), "the empty line is not shown with fixtures");
    let pane = h.state().dock.body_of(&Tab::Properties).expect("the properties leaf");
    let names: Vec<String> = camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names.len(), 3, "{names:?}");
    for n in &names {
        let menu = rect(&h, &crate::egui_app::fixture_rows::menu_name(n));
        assert!(pane.contains(menu.center()) && menu.top() > hold.top() && menu.bottom() < under.top(), "{n}: {menu:?}");
    }
    assert!(h.query_by_label_contains("Built-in vise 6 in").is_some(), "the vise says what it is");
    // Every verb of the row is in its menu.
    h.get_by_label(&crate::egui_app::fixture_rows::menu_name("cube")).click();
    h.run_steps(3);
    for verb in ["Place…", "Locate part…", "Unmark"] {
        assert!(h.query_by_label(verb).is_some(), "the menu has {verb}");
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    item_menu(&mut h, "cube", "Unmark");
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 2, "{}", h.state().state.status);
    // The way most jobs are held stands first.
    assert_eq!(ADDS[0], "Add built-in vise…");
    h.get_by_label("Add workholding").click();
    h.run_steps(3);
    let tops: Vec<f32> = ADDS.iter().map(|l| rect(&h, l).top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
}

/// A machine that states its travel gives the Machine group its table, and the empty
/// line of the workholding says that the checks see it.
#[test]
fn the_machine_group_has_the_table_and_the_empty_line_names_it() {
    let mut h = blank_with_setup();
    let mch = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tormach-770mx.mch");
    h.state_mut().state.pending.push_back(CommandKind::LoadMachineFile(mch));
    h.run_steps(3);
    open(&mut h);
    assert!(h.query_by_label(crate::egui_app::fixtures_page::TABLE_ONLY).is_some());
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Settings);
    h.state_mut().state.machines_pane.window = None;
    h.state_mut().state.setup_groups.set_open(crate::setup_groups::HomeGroup::Machine, true);
    h.run_steps(3);
    assert!(h.query_by_label("Table").is_some() && h.query_by_label("Table top").is_some());
}

#[test]
fn a_setup_with_no_fixture_says_so_and_offers_the_adds() {
    let mut h = blank_with_setup();
    open(&mut h);
    let (hold, under) = (rect(&h, "Workholding group"), rect(&h, "Add workholding"));
    let msg = rect(&h, EMPTY);
    assert!(msg.top() > hold.top() && msg.bottom() < under.top(), "the message sits in the group");
    h.get_by_label("Add workholding").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Mark ").is_none(), "no Mark with nothing selected");
}

/// Each add still opens its own dialog, for this setup, from its new
/// button. (Import fixture opens a native file dialog, so it is pinned by
/// its place in the layout only.)
#[test]
fn the_fixtures_page_adds_open_their_dialogs() {
    use crate::state::FixtureLibDialog as D;
    let mut h = blank_with_setup();
    open(&mut h);
    let on = |lib: &Option<D>, kind: &str| matches!(lib, Some(D::Accessory(d)) if d.params.kind() == kind && d.setup == "Setup1");
    for label in ["Add built-in vise…", "Add parallels…", "Add clamp…", "Add accessory…", "Add fixture plate…"] {
        add(&mut h, label);
        let lib = h.state().state.fixture_lib.clone();
        let ok = match label {
            "Add built-in vise…" => matches!(lib, Some(D::Vise(_))),
            "Add parallels…" => on(&lib, "parallels"),
            "Add clamp…" => on(&lib, "strap_clamp"),
            "Add accessory…" => matches!(lib, Some(D::Accessory(_))),
            _ => matches!(lib, Some(D::Plate(_))),
        };
        assert!(ok, "{label} opens its dialog, got {lib:?}");
        h.state_mut().state.fixture_lib = None;
    }
}

/// A model selected and not yet a fixture offers one Mark button, on its
/// own row below the adds; it tags the model into this setup.
#[test]
fn the_fixtures_page_offers_mark_for_exactly_one_selected_model() {
    let mut h = blank_with_setup();
    open(&mut h);
    {
        let st = &mut h.state_mut().state;
        st.history.execute(
            &st.world,
            camcraft_app::commands::ImportModel::from_mesh(
                "block",
                camcraft_app::geometry::cube(
                    camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
                    camcraft_app::geometry::Point3::new(4.0, 4.0, 4.0),
                ),
            ),
        );
        st.pending.push_back(CommandKind::Select(Some("block".into())));
        st.drain_actions();
    }
    h.run_steps(2);
    add(&mut h, "Mark block as fixture");
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, Some("Setup1")).len(), 1, "{}", h.state().state.status);
    assert!(h.query_by_label(EMPTY).is_none(), "block now stands in Workholding");
}

/// #1119 / #1432: every input on the page keeps its accessible name once
/// the rows open their forms.
#[test]
fn the_fixtures_page_keeps_every_input_named() {
    let mut h = furnished();
    item_menu(&mut h, "cube", "Place…");
    h.query_all_by_label("Place on plate…").next().expect("a Place on plate… verb").click();
    h.run_steps(3);
    // The dowel inputs draw only for a dowel pair: turn it on so they are
    // checked too.
    h.get_by_label("Dowel pair").click();
    h.run_steps(3);
    assert!(h.query_all_by_label("Dowels").count() >= 2, "the dowel fields did not draw");
    let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
    assert!(seen >= 6, "only {seen} inputs found: the forms did not open");
    assert!(bad.is_empty(), "unnamed inputs {bad:?}");
}
