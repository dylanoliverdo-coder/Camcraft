//! The vise dialog says that a vise holds, that a jaw touches and on what the stock sits only
//! where the seat check has it so, and it offers a vise that then takes the stock.
//! Provenance: our own tests.

use super::*;

/// "Choose" is offered for a vise that then takes the stock as it stands, with no turn
/// that the button does not make.
#[test]
fn the_vise_to_choose_takes_the_stock_as_it_stands() {
    let mut offered = 0;
    for size in ["100 mm", "3 in", "52 mm self-centering"] {
        for sides in [(120.0, 300.0), (300.0, 120.0), (240.0, 250.0), (250.0, 240.0), (170.0, 400.0), (300.0, 300.0)] {
            for yaw in [0.0, 90.0] {
                let mut h = dialog(job(true, sides), "Setup1", size, yaw);
                let Some(label) = vise::presets().map(|s| format!("Choose {}", s.label)).find(|l| h.query_by_label(l).is_some()) else {
                    assert!(h.query_by_label_contains("and holds it").is_none(), "{size} {sides:?} {yaw}");
                    continue;
                };
                offered += 1;
                h.get_by_label(&label).click();
                h.run();
                h.run();
                let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("open") };
                assert!(matches!(d.fit, Some(camcraft_app::vise_fit::VisePreview::Fits { .. })), "{size} {sides:?} {yaw}, {label}: {:?}", d.fit);
                h.get_by_label("Place").click();
                h.run();
                h.run();
                let facts = camcraft_app::seat_check::facts::vise_facts(&h.state().world, Some("Setup1"));
                assert!(facts.len() == 1 && facts[0].sound().is_some(), "{size} {sides:?} {yaw}, {label}: {facts:?}");
            }
        }
    }
    assert!(offered > 0, "some stock has a vise to choose");
}

/// Of a stock that is a model the check has no good word: the dialog says where the vise
/// goes, and not that it holds or on what the stock sits.
#[test]
fn the_dialog_says_no_hold_that_the_check_does_not_say() {
    let words = |sides: (f64, f64), model: bool, word: &str, instead: &str| {
        let mut st = job(true, sides);
        if model {
            st.history.execute(&st.world, SetStock::new(&st.world, StockShape::FromModel { source: "part".into() }, Location::default()).expect("a stock"));
            st.doc_version += 1;
        }
        let h = dialog(st, "Setup1", "125 mm", 0.0);
        assert_eq!(h.query_by_label_contains(word).is_some(), !model, "{sides:?} model {model}: {word}");
        assert!(h.query_by_label_contains(instead).is_some(), "{sides:?} model {model}: {instead}");
    };
    for model in [false, true] {
        words((100.0, 60.0), model, "the stock sits on the jaw floor", "60.000 mm");
        words((80.0, 180.0), model, "the vise then holds it", "Turn the part 90\u{b0} about Z: the vise then");
        words((240.0, 250.0), model, "and holds it as it stands", "vise opens to 260.0 mm");
    }
}

/// A stock with a flange 80 wide over a foot 60 wide: the jaws are lower than the flange, and
/// the fixed jaw stands 10 mm off the foot. The dialog does not say that a jaw touches.
#[test]
fn the_dialog_puts_no_jaw_against_a_foot_under_a_flange() {
    let mut st = job(true, (100.0, 60.0));
    let mut tee = cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 50.0)).facets.to_vec();
    tee.extend(cube(Point3::new(-50.0, -40.0, 50.0), Point3::new(50.0, 40.0, 60.0)).facets.iter().copied());
    st.history.execute(&st.world, ImportModel::from_mesh("tee", camcraft_app::geometry::Mesh::from_facets(tee)));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::FromModel { source: "tee".into() }, Location::default()).expect("a stock"));
    st.doc_version += 1;
    let h = dialog(st, "Setup1", "125 mm", 0.0);
    assert!(h.query_by_label_contains("80.000 mm").is_some(), "it says where the vise goes");
    for word in ["against", "sits on", "close on its", "grips the stock"] {
        assert!(h.query_by_label_contains(word).is_none(), "{word}");
    }
}

/// 240 x 250 is too much for each self-centering vise. The standard one of 200 mm takes it.
#[test]
fn a_vise_of_the_other_kind_is_named_too() {
    let mut h = dialog(job(true, (240.0, 250.0)), "Setup1", "125 mm self-centering", 0.0);
    assert!(h.query_by_label_contains("No listed vise").is_none());
    h.get_by_label("Choose 200 mm").click();
    h.run();
    h.run();
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("open") };
    assert!(d.params.size == "200 mm" && matches!(d.fit, Some(camcraft_app::vise_fit::VisePreview::Fits { .. })), "{:?}", d.fit);
}

/// A large job: the dialog says where the vise goes at once, and reads the hold when the
/// user asks. Another figure asks again.
#[test]
fn a_large_job_reads_the_hold_when_the_user_asks() {
    use crate::egui_app::fixture_vise_dialog::CHECK_HOLD;
    let small = dialog(job(true, (100.0, 60.0)), "Setup1", "125 mm", 0.0);
    assert!(small.query_by_label(CHECK_HOLD).is_none() && small.query_by_label_contains("the stock sits on").is_some());
    let mut st = job(true, (100.0, 60.0));
    // The box as a mesh of 45 000 facets, for a stock that says it is a box.
    let e = camcraft_app::setup::stock_entity(&st.world, Some("Setup1")).expect("the stock");
    let one = model::facets_of(&st.world, &e).expect("its mesh").to_vec();
    let many: Vec<_> = one.iter().copied().cycle().take(45_000).collect();
    model::set_facets(&st.world, &e, many.into());
    st.doc_version += 1;
    let mut h = dialog(st, "Setup1", "125 mm", 0.0);
    assert!(h.query_by_label(CHECK_HOLD).is_some() && h.query_by_label_contains("Goes to the stock at").is_some());
    let Some(FixtureLibDialog::Vise(d)) = &h.state().fixture_lib else { panic!("open") };
    assert!(d.advice.is_none() && !d.holds, "nothing was judged");
    h.get_by_label(CHECK_HOLD).click();
    h.run();
    h.run();
    assert!(h.query_by_label(CHECK_HOLD).is_none() && h.query_by_label_contains("the stock sits on").is_some(), "read");
    let Some(FixtureLibDialog::Vise(d)) = h.state_mut().fixture_lib.as_mut() else { panic!("open") };
    d.params.base_height += 1.0;
    h.run();
    h.run();
    assert!(h.query_by_label(CHECK_HOLD).is_some(), "another vise");
}

/// Where the check has no good word the dialog says why: a stock that is a model, and a place
/// where another fixture stands.
#[test]
fn the_dialog_says_why_there_is_no_word() {
    let mut st = job(true, (100.0, 60.0));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::FromModel { source: "part".into() }, Location::default()).expect("a stock"));
    st.doc_version += 1;
    let h = dialog(st, "Setup1", "125 mm", 0.0);
    assert!(h.query_by_label_contains("finds nothing against it. How it holds is not judged: the stock is not a plain box").is_some());
    let mut st = job(true, (100.0, 60.0));
    let first = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let h = dialog(st, "Setup1", "125 mm", 0.0);
    let why = format!("It would not stand right there: '{first} (2)' would stand in the space of '{first}'");
    assert!(h.query_by_label_contains(&why).is_some());
}
