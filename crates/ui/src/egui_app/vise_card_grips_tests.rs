//! The lines of the grip above the buttons: one for each built-in vise with a sound hold, with
//! the name of the vise when the setup has more than one. A vise that the user moved has none.
//! Provenance: our own tests.

use egui::Vec2;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::VisePlacement;
use camcraft_app::geometry::{Point3, quat_from_axis_angle};
use camcraft_app::schema::Location;
use crate::egui_app::test_harness::Harness;
use crate::state::State;

use super::{at, job, listed, place, put};

/// Two vises that CamCraft fitted to the stock; the second one is slid by `slide` when it is
/// given (a move by the user ends the word of the page on its hold).
fn two_vises(inches: bool, slide: Option<(f64, f64)>) -> (Harness<'static, State>, [String; 2]) {
    let mut st = job(true, (100.0, 60.0));
    if inches {
        let cmd = camcraft_app::commands::SetUnits::new(&st.world, camcraft_app::units::Unit::Inches).expect("units");
        st.history.execute(&st.world, cmd);
    }
    let a = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let b = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    if let Some((x, y)) = slide {
        put(&mut st, &b, at(x, y, 0.0));
    }
    // Two cards are taller than the usual test page: a widget below the window is not read.
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 3000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            let page = ui.max_rect();
            crate::egui_app::layout::card(ui, |ui| crate::egui_app::fixtures_page::fixtures_section(ui, st, Some("Setup1")));
            super::super::settle(ui, st, page);
        },
        st,
    );
    h.run_steps(3);
    (h, [a, b])
}

/// How many lines of the grip start with the name of `vise`, and say its grip.
fn grip_lines_of(h: &Harness<'_, State>, vise: &str) -> usize {
    let u = h.state().units();
    let fact = crate::egui_app::vise_facts::of(h.state(), vise, Some("Setup1")).expect("a vise");
    let grip = fact.seat.map_or(0.0, |s| s.grip);
    let words = format!("{vise}: grips {} {} of stock", camcraft_app::units::len(grip, u, 3), u.suffix());
    h.query_all_by_label_contains(&words).count()
}

/// Each vise with a sound hold has its own line of the grip, with its name; one that the user
/// moved has none (a move ends the record of what CamCraft placed). In mm and in inch.
#[test]
fn each_sound_vise_has_a_line_of_its_grip_with_its_name() {
    for inches in [false, true] {
        let (h, [a, b]) = two_vises(inches, None);
        for v in [&a, &b] {
            let fact = crate::egui_app::vise_facts::of(h.state(), v, Some("Setup1")).expect("a vise");
            assert!(fact.sound().is_some(), "the input state: {v} holds the stock soundly");
            assert_eq!(grip_lines_of(&h, v), 1, "inches {inches}: one line for {v}");
        }
        let (h, [a, b]) = two_vises(inches, Some((0.0, 500.0)));
        let fact = |v: &str| crate::egui_app::vise_facts::of(h.state(), v, Some("Setup1")).expect("a vise");
        assert!(fact(&a).sound().is_some() && fact(&b).sound().is_none(), "the input state: only the first holds soundly");
        assert_eq!(grip_lines_of(&h, &a), 1, "inches {inches}: the vise with a sound hold has its line");
        assert_eq!(h.query_all_by_label_contains(&format!("{b}: grips")).count(), 0, "inches {inches}: the vise that was moved has none");
    }
}

/// A block of the user beside the stock reaches into the fixed jaw, where a vise is placed:
/// the page has no good word on that hold, and the seat check says why in its own word - the
/// refusal that names the vise and the way out (#9721, point 5) - while the dialog that
/// places the vise says the clash before. On the vise floor and clear of the jaws the block
/// takes no word away and gives no refusal.
#[test]
fn a_block_in_a_jaw_takes_the_good_words_away() {
    use camcraft_app::accessory::Accessory;
    use camcraft_app::commands::{AccessoryPlacement, InsertAccessory};
    for (y, width, good) in [(45.0, 40.0, false), (0.0, 10.0, true)] {
        let made = || {
            let mut st = job(true, (100.0, 60.0));
            let block = Accessory::Block { length: 10.0, width, height: 10.0 };
            let cmd = InsertAccessory::new(&st.world, &block, Some("Setup1"), AccessoryPlacement::At(at(65.0, y, 0.0))).expect("a block");
            let name = cmd.name().to_owned();
            st.history.execute(&st.world, cmd);
            st.doc_version += 1;
            (st, name)
        };
        let (mut st, name) = made();
        let h = super::dialog(made().0, "Setup1", "125 mm", 0.0);
        let clash = format!("would stand in the space of '{name}'");
        assert_eq!(h.query_by_label_contains(&clash).is_none(), good, "{y}");
        let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
        assert_eq!(super::super::seated_words(&st, &v, Some("Setup1")) == "seated on the stock", good, "{y}");
        let h = super::page_of(st, Some("Setup1"));
        assert_eq!(!super::good(&h).is_empty(), good, "{y}: {:?}", super::good(&h));
        // #9721, point 5: a block that stands in a jaw steel refuses the seat, and the
        // seat check's word is on the page. The card's not-judged line stands where the
        // seat check has none of its own, so it is gone for the block in the jaw and was
        // never there for the clear one.
        let refusal = h.query_by_label_contains("stand the block between the jaws").is_some();
        assert_eq!(refusal, !good, "{y}: the block in a jaw steel refuses the seat");
        let why = format!("The hold is not judged: {name} stands in a jaw or in the bed of the vise.");
        assert!(h.query_by_label(&why).is_none(), "{y}: the seat check has its own word now");
    }
}

/// A block sunk in the bed of the vise, clear of the jaws: the page has no good word, and the
/// seat check says why in its own words, as for a block in a jaw (#9674, #9721). The card's
/// not-judged line stands only where the seat check has none.
#[test]
fn a_block_in_the_bed_has_the_words_of_the_seat_check() {
    use camcraft_app::accessory::Accessory;
    use camcraft_app::commands::{AccessoryPlacement, InsertAccessory};
    let mut st = job(true, (100.0, 60.0));
    let block = Accessory::Block { length: 10.0, width: 10.0, height: 10.0 };
    let cmd = InsertAccessory::new(&st.world, &block, Some("Setup1"), AccessoryPlacement::At(at(65.0, 0.0, -5.0))).expect("a block");
    let name = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    assert_eq!(super::super::seated_words(&st, &v, Some("Setup1")), "moved to the stock");
    let h = super::page_of(st, Some("Setup1"));
    assert!(super::good(&h).is_empty(), "{:?}", super::good(&h));
    let words = format!("the block '{name}' stands 5.000 mm in the bed of the vise");
    assert!(h.query_by_label_contains(&words).is_some(), "{words}");
    let why = format!("The hold is not judged: {name} stands in a jaw or in the bed of the vise.");
    assert!(h.query_by_label(&why).is_none(), "the seat check has its own words");
}

/// Steel of a file in the bed of the vise: the seat check reads its shape (#10164), so the page
/// has the same words as for a block, and not the card's own line.
#[test]
fn steel_of_a_file_in_the_bed_has_the_words_of_the_seat_check() {
    use camcraft_app::commands::{ImportModel, TagFixture};
    use camcraft_app::geometry::cube;
    let mut st = job(true, (100.0, 60.0));
    let stop = cube(Point3::new(60.0, -5.0, -5.0), Point3::new(70.0, 5.0, 5.0));
    st.history.execute(&st.world, ImportModel::from_mesh("Stop", stop));
    let tag = TagFixture::new(&st.world, "Stop", Some("Setup1")).expect("a fixture");
    st.history.execute(&st.world, tag);
    st.doc_version += 1;
    place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let h = super::page_of(st, Some("Setup1"));
    assert!(super::good(&h).is_empty(), "{:?}", super::good(&h));
    let words = "the fixture 'Stop' stands 5.000 mm in the bed of the vise";
    assert!(h.query_by_label_contains(words).is_some(), "{words}");
    let why = "The hold is not judged: Stop stands in a jaw or in the bed of the vise.";
    assert!(h.query_by_label(why).is_none(), "the seat check has its own words");
}

/// A vise at 37 degrees that "Put the part in the vise" closed on two edges of the block: the
/// page has no good word and says why, and the line of that step does not say "seated".
#[test]
fn a_block_held_by_its_edges_has_no_good_word() {
    let mut st = job(true, (100.0, 60.0));
    let a = 37.0_f64.to_radians();
    let to = Location { pos: Point3::new(-60.0 * a.sin(), 60.0 * a.cos(), 0.0), rot: quat_from_axis_angle(2, a) };
    let v = place(&mut st, &listed("125 mm").with_opening(120.0), Some("Setup1"), VisePlacement::At(to));
    st.seat_fixture(&v);
    assert!(st.status.starts_with(&format!("{v} moved to the stock")), "{}", *st.status);
    let h = super::page_of(st, Some("Setup1"));
    assert!(super::good(&h).is_empty(), "{:?}", super::good(&h));
    assert!(h.query_by_label("The hold is not judged: a jaw meets an edge of the stock and no flat face.").is_some());
}
