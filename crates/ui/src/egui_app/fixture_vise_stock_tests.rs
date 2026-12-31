//! #1105 in the vise dialog, structurally: with no stock body the dialog
//! says so before Place (the stock is the block the part is cut from, not
//! the imported model), greys "Fit to the stock" with its reason, offers a
//! button to the Stock page and shows the position rows; with a stock it
//! says where the vise lands and how far the jaws open, and a stock wider
//! than the vise opens is named up front. The browser's Stock row reads
//! "not set" while the setup has no stock body. No pixels.
//! Provenance: our own tests over our own shell.

use egui::Vec2;
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::SetStock;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;

use crate::state::{CommandKind, FixtureLibDialog, State, UiTarget};

use super::fixture_library_dialog::window;

const FIT: &str = "Fit to the stock (jaws open to it)";

fn stocked(dy: f64) -> State {
    let mut state = State::new();
    let cmd = SetStock::new(&state.world, StockShape::Box { dx: 60.0, dy, dz: 20.0 }, Location::default());
    state.history.execute(&state.world, cmd.expect("stock"));
    state.doc_version += 1;
    state
}

fn dialog(mut state: State) -> Harness<'static, State> {
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    );
    h.run();
    h.run();
    h
}

#[test]
fn without_a_stock_the_dialog_explains_greys_fit_and_offers_the_stock_page() {
    let mut h = dialog(State::new());
    assert!(h.query_by_label_contains("This setup has no stock yet").is_some(), "the notice");
    assert!(h.query_by_label_contains("not the imported model").is_some(), "the stock, not the model");
    assert!(h.query_by_label_contains("Set the stock on the Stock page").is_some());
    assert!(h.get_by_label(FIT).accesskit_node().is_disabled(), "Fit is greyed");
    assert!(h.query_by_label("Fixed jaw X").is_some(), "the position rows show");
    // Place by position works with no stock.
    h.get_by_label("Place").click();
    h.run();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "placed by position: {:?}", h.state().fixture_lib);
    assert!(camcraft_app::model::find_by_name(&h.state().world, "Vise 150 mm").is_some());
}

#[test]
fn the_stock_page_button_takes_the_browsers_stock_path() {
    let mut h = dialog(State::new());
    h.get_by_label("Open the Stock page").click();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "the dialog closes");
    assert!(matches!(h.state().ui_target, UiTarget::Stock), "{:?}", h.state().ui_target);
}

#[test]
fn with_a_stock_the_dialog_says_where_the_vise_lands() {
    let h = dialog(stocked(40.0));
    assert!(h.query_by_label_contains("no stock yet").is_none());
    assert!(!h.get_by_label(FIT).accesskit_node().is_disabled());
    assert!(h.query_by_label_contains("not the imported model").is_some());
    assert!(h.query_by_label_contains("Opens to 40.000 mm on the stock's Y width").is_some());
    assert!(h.query_by_label("Fixed jaw X").is_none(), "Fit hides the position rows");
    assert!(h.query_by_label("Open the Stock page").is_none());
}

#[test]
fn a_stock_wider_than_the_vise_is_named_before_place() {
    let h = dialog(stocked(400.0));
    assert!(h.query_by_label_contains("cannot be fitted to the stock").is_some());
    assert!(h.query_by_label_contains("opens").is_some());
}

#[test]
fn a_refused_fit_from_the_queue_is_named_in_the_dialog_in_plain_english() {
    let mut h = dialog(State::new());
    let params = match &h.state().fixture_lib {
        Some(FixtureLibDialog::Vise(d)) => d.params.clone(),
        _ => panic!("vise dialog open"),
    };
    h.state_mut().pending.push_back(CommandKind::InsertBuiltinVise {
        setup: None,
        params,
        fit_stock: true,
        pos: [0.0; 3],
        yaw_deg: 0.0,
    });
    h.run();
    h.run();
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("stays open") };
    let e = d.error.as_deref().unwrap_or_default();
    assert!(e.contains("has no stock yet") && e.contains("Stock page") && !e.contains("invalid parameters"), "{e}");
}

#[test]
fn the_tip_of_the_setup_reads_not_set_until_the_stock_has_a_body() {
    let row = |state: &State| {
        let (rows, _) = super::panes::browser_rows(state);
        rows.iter().flat_map(|r| r.suffix.lines()).find_map(|l| l.strip_prefix("Stock: ").map(str::to_owned))
    };
    assert_eq!(row(&State::new()).as_deref(), Some("not set"));
    // #7018: a stock with a body shows its size (X x Y x Z) in the document units.
    assert_eq!(row(&stocked(40.0)).as_deref(), Some("60 × 40 × 20 mm"));
}

#[test]
fn fit_shows_turn_about_z_updates_preview_and_places_turned_vise() {
    let mut h = dialog(stocked(400.0));
    assert!(h.query_by_label("Turn about Z (yaw)").is_some(), "Turn about Z stays visible while Fit is on");
    // 400 across the jaws: the dialog says all three widths and offers to turn the part.
    assert!(h.query_by_label_contains("turned 90° it is 60.0 mm").is_some(), "the refusal names the other way");
    assert!(h.query_by_label("Turn the part 90° and place").is_none(), "a document that names no setup turns it in the Stock group");

    if let Some(FixtureLibDialog::Vise(d)) = h.state_mut().fixture_lib.as_mut() {
        d.yaw_deg = 90.0;
    }
    h.run();
    h.run();
    assert!(h.query_by_label_contains("Opens to 60.000 mm on the stock's X width").is_some());
    assert!(h.query_by_label_contains("stock's -X side").is_some());

    if let Some(FixtureLibDialog::Vise(d)) = h.state_mut().fixture_lib.as_mut() {
        d.yaw_deg = 270.0;
    }
    h.run();
    h.run();
    assert!(h.query_by_label_contains("stock's +X side").is_some());

    if let Some(FixtureLibDialog::Vise(d)) = h.state_mut().fixture_lib.as_mut() {
        d.yaw_deg = 45.0;
    }
    h.run();
    h.run();
    assert!(h.query_by_label_contains("0, 90, 180 or 270").is_some(), "non-quarter angle refused in preview");

    if let Some(FixtureLibDialog::Vise(d)) = h.state_mut().fixture_lib.as_mut() {
        d.yaw_deg = 90.0;
    }
    h.run();
    h.run();
    h.get_by_label("Place").click();
    h.run();
    h.run();
    assert!(h.state().fixture_lib.is_none(), "placed turned vise: {:?}", h.state().fixture_lib);
    let e = camcraft_app::model::find_by_name(&h.state().world, "Vise 150 mm").expect("placed");
    let opening = camcraft_app::fixture::def_of(&h.state().world, &e).and_then(|d| d.vise).map(|v| v.opening);
    assert_eq!(opening, Some(60.0));
    let pose = camcraft_app::model::transform_of(&h.state().world, &e).expect("pose");
    assert!((pose.pos.x - -30.0).abs() < 1e-9 && pose.pos.y.abs() < 1e-9, "{pose:?}");
    let s = std::f64::consts::FRAC_1_SQRT_2;
    assert!((pose.rot[2] - s).abs() < 1e-9 && (pose.rot[3] - s).abs() < 1e-9, "90 deg Z rotation: {:?}", pose.rot);
}

/// #7910: a stock that the vise holds only turned. One click turns the part and places
/// the vise, one undo step takes both back; a stock that it holds neither way names a
/// listed vise that does.
#[test]
fn a_stock_that_fits_only_turned_offers_to_turn_the_part_and_place() {
    use camcraft_app::commands::{CreateSetup, ImportModel, SetStock};
    use camcraft_app::geometry::{Point3, cube};
    let job = |dx: f64, dy: f64| {
        let mut st = State::new();
        let w = &st.world;
        st.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-0.5 * dx, -0.5 * dy, 0.0), Point3::new(0.5 * dx, 0.5 * dy, 30.0))));
        st.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
        st.history.execute(w, SetStock::new(w, camcraft_app::stock::StockShape::Box { dx, dy, dz: 30.0 }, camcraft_app::schema::Location::default()).expect("stock"));
        st.doc_version += 1;
        // The harness opens the dialog with no setup: open it for Setup1 after that.
        let mut h = dialog(st);
        let st = h.state_mut();
        st.open_vise_dialog("Setup1".into());
        let size = camcraft_app::vise::presets().position(|s| s.label == "125 mm").expect("a size");
        let Some(FixtureLibDialog::Vise(d)) = st.fixture_lib.as_mut() else { panic!("open") };
        d.pick(size);
        h.run();
        h
    };
    let mut h = job(100.0, 180.0);
    h.run();
    let top = h.state().history.top_id();
    h.get_by_label("Turn the part 90° and place").click();
    h.run();
    h.run();
    let st = h.state_mut();
    let placed = camcraft_app::fixture::tagged(&st.world, Some("Setup1"));
    assert_eq!(placed.len(), 1, "{}", *st.status);
    let open = camcraft_app::fixture::def_of(&st.world, &placed[0].1).and_then(|d| d.vise).map(|v| v.opening);
    assert!(open.is_some_and(|o| (o - 100.0).abs() < 1e-6) && st.fixture_lib.is_none(), "{open:?}");
    assert!(st.history.undo(&st.world) && st.history.top_id() == top, "one undo step");

    let mut h = job(240.0, 250.0);
    h.run();
    assert!(h.query_by_label("Turn the part 90° and place").is_none());
    h.get_by_label("Choose 200 mm").click();
    h.run();
    h.run();
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("stays open") };
    assert_eq!(d.params.size, "200 mm");
}
