//! #9767: between the copy of an operation on a DXF profile and its paste, the setup can
//! take a second stock, or its own box can change. That must not hide a jaw that came
//! into the box, or a part that is not in it any more.
//! Provenance: the job of the review of the pull request, over the plate of the parent
//! suite.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_profile_casting::on_the_line;
use super::version_into_casting::insert_vise_in;
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportFixture, MoveFixture, SetSetupStockSource};
use camcraft_app::setup_stock::StockSource;

const TOOL: &str = "EM-0400-2FL";

/// The plate in a box of its size in Setup1, and in a larger box of its own in Setup2.
/// The Slot is in Setup2 and stops above the plate. A jaw of Setup3 stands away.
fn job(profile: bool) -> (World, History) {
    let (world, mut h) = document(Case::Baked, TOOL);
    for _ in 0..2 {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    own_box(&world, &mut h, 100.0, 0.0);
    let mut p = retype_params(&contour_params(), OpType::Slot as usize);
    let OpParams::Slot { a, b, width, top_z, .. } = &mut p else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width, *top_z) = ((-34.0, 0.0), (-26.0, 0.0), 6.0, Height::fixed(10.0));
    h.execute(&world, CreateOperation::new(&world, "Slot", TOOL, SrcRef::Stock, p).expect("slot"));
    if profile {
        on_the_line(&world, &mut h);
    }
    floor(&world, 6.0);
    let jaw = ImportModel::from_mesh("jaw", Mesh::from_facets(block(8.0, 8.0, 20.0)));
    h.execute(&world, ImportFixture::new(&world, jaw, Some("Setup3")).expect("the jaw"));
    jaw_to(&world, &mut h, 200.0);
    reviewed(&world, &mut h);
    (world, h)
}

fn own_box(world: &World, h: &mut History, dx: f64, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, -10.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx, dy: 60.0, dz: 20.0 }, at).expect("the box of Setup2"));
}

fn jaw_to(world: &World, h: &mut History, x: f64) {
    let at = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    h.execute(world, MoveFixture::new(world, "jaw", at).expect("move the jaw"));
}

fn quarter(world: &World, h: &mut History) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup2", [0.0, 0.0, 90.0]).expect("turn Setup2"));
}

fn takes_over(world: &World, h: &mut History) {
    h.execute(world, SetSetupStockSource::new(world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
}

/// The notes of the paste, and the end of the post with the copy in the place of the Slot.
fn pasted(profile: bool, change: Step) -> (Vec<String>, Result<String, String>) {
    pasted_after(profile, |_, _| (), change)
}

/// [`pasted`], with a step before the copy.
fn pasted_after(profile: bool, before: Step, change: Step) -> (Vec<String>, Result<String, String>) {
    let (world, mut h) = job(profile);
    before(&world, &mut h);
    paste_over(&world, &mut h, change)
}

/// [`pasted`], in a job that stands.
fn paste_over(world: &World, h: &mut History, change: Step) -> (Vec<String>, Result<String, String>) {
    reviewed(world, h);
    let slot = model::find_by_name(world, "Slot").expect("the slot");
    let mut copy = model::operation_of(world, &slot).expect("params");
    let (places, mut notes) = (Places::copy(world, &copy), Vec::new());
    change(world, h);
    places.place(world, "Pasted", &mut copy, &mut notes).expect("the paste is not refused");
    reviewed(world, h);
    let mut meta = model::operation_meta_of(world, &slot);
    meta.needs_review.clone_from(&notes);
    slot.entity_view(world).set(copy).set(meta);
    assert_eq!(own_notes(world, "Slot"), notes);
    (notes, program(world, h))
}

/// The jaw of Setup2 in the job of `casting`, `long` mm along X with its middle at `x`.
fn cast_jaw(x: f64, long: f64) -> Vec<Triangle> {
    moved(block(long, 8.0, 14.0), Point3::new(x, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0])
}

/// #9842, #9881: the same in a casting, which names no part in it. The jaw can be a vise
/// that an import replaced before the copy. The side of the casting is at X-50.
#[test]
fn a_paste_reads_a_new_version_of_a_jaw_in_a_casting() {
    let rows: [(&str, f64, Step, bool); 6] = [
        ("comes into the slot", -80.0, |w, h| update(w, h, "jaw", cast_jaw(-30.0, 8.0)), true),
        ("grows into the slot", -80.0, |w, h| update(w, h, "jaw", cast_jaw(-55.0, 70.0)), true),
        ("goes out", -30.0, |w, h| update(w, h, "jaw", cast_jaw(-80.0, 8.0)), true),
        ("another shape in the slot", -30.0, |w, h| update(w, h, "jaw", cast_jaw(-30.0, 12.0)), true),
        ("another shape beside it", -80.0, |w, h| update(w, h, "jaw", cast_jaw(-80.0, 12.0)), false),
        ("the same shape again", -30.0, |w, h| update(w, h, "jaw", cast_jaw(-30.0, 8.0)), false),
    ];
    let mut bad = Vec::new();
    for ((what, x, change, asks), (line, was_vise)) in rows.into_iter().flat_map(|r| [(false, false), (true, false), (false, true)].map(|k| (r, k))) {
        let (world, mut h) = casting();
        if line {
            on_the_line(&world, &mut h);
        }
        floor(&world, 6.0);
        let jaw = ImportModel::from_mesh("jaw", Mesh::from_facets(cast_jaw(x, 8.0)));
        h.execute(&world, ImportFixture::new(&world, jaw, Some("Setup2")).expect("the jaw of Setup2"));
        if was_vise {
            // What `UpdateModel` over a vise leaves: the sizes on the steel of the user.
            let e = model::find_by_name(&world, "jaw").expect("the jaw");
            let mut def = camcraft_app::fixture::def_of(&world, &e).expect("a fixture");
            def.vise = Some(camcraft_app::vise::size("6 in").expect("a vise of the list").half_open());
            e.entity_view(&world).set(def);
        }
        let (notes, end) = paste_over(&world, &mut h, change);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        if notes.iter().any(|n| n == LOOSE) != asks || held != asks || end.is_ok() == asks {
            bad.push(format!("{what}, line={line}, was a vise={was_vise}: {notes:?}, {}", end.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

type Step = fn(&World, &mut History);

/// The jaw comes into the box of Setup2, at the slot. No other check reads it there.
#[test]
fn a_paste_reads_a_jaw_in_the_box_also_when_the_setup_takes_a_second_stock() {
    let rows: [(&str, bool, bool, Step); 7] = [
        ("the turn, then the jaw", true, true, |w, h| { quarter(w, h); jaw_to(w, h, -30.0); }),
        ("the jaw, then the turn", true, true, |w, h| { jaw_to(w, h, -30.0); quarter(w, h); }),
        ("a second stock, a longer box, the jaw", true, true, |w, h| { takes_over(w, h); own_box(w, h, 110.0, 0.0); jaw_to(w, h, -30.0); }),
        ("the same, on the stock", false, true, |w, h| { takes_over(w, h); own_box(w, h, 110.0, 0.0); jaw_to(w, h, -30.0); }),
        ("the jaw", true, true, |w, h| jaw_to(w, h, -30.0)),
        ("no change", true, false, |_, _| ()),
        ("a move of the jaw beside the box", true, false, |w, h| jaw_to(w, h, 250.0)),
    ];
    let mut bad = Vec::new();
    for (what, profile, asks, change) in rows {
        let (notes, end) = pasted(profile, change);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        if notes.iter().any(|n| n == LOOSE) != asks || held != asks || end.is_ok() == asks {
            bad.push(format!("{what}: {notes:?}, {}", end.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The box of Setup2 goes away from the plate. The plate is still in the stock of Setup1,
/// which Setup2 takes now.
#[test]
fn a_paste_asks_when_the_part_left_the_box_and_is_in_the_second_stock() {
    let (notes, _) = pasted(true, |w, h| { takes_over(w, h); own_box(w, h, 100.0, 300.0); });
    assert!(notes.iter().any(|n| n == LOOSE), "{notes:?}");
}

/// A new version of the jaw, which stays at its place. A jaw at X200 that is 480 mm long
/// goes from X-40 to X440, through the Slot.
fn version(world: &World, h: &mut History, long: f64) {
    update(world, h, "jaw", block(long, 8.0, 20.0));
}

fn vise_away(world: &World, h: &mut History) {
    insert_vise_in(world, h, "Setup3", Point3::new(400.0, 0.0, 0.0));
}

/// An import over the vise, which stands at X400: a jaw `x` mm from there.
fn jaw_for_the_vise(world: &World, h: &mut History, x: f64) {
    let is_vise = |e: &_| camcraft_app::fixture::def_of(world, e).is_some_and(|d| d.vise.is_some());
    let (vise, _) = model::model_entities(world).into_iter().find(|(_, e)| is_vise(e)).expect("the vise");
    update(world, h, &vise, moved(block(8.0, 8.0, 20.0), Point3::new(x, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]));
}

/// #9842: only the place of a body was compared at the paste. So a jaw that got a new
/// version since the copy asked nothing when it came into the box or went out of it, and
/// the job posted.
#[test]
fn a_paste_reads_a_new_version_of_a_jaw_that_comes_into_the_box_or_leaves_it() {
    let none: Step = |_, _| ();
    let in_the_box: Step = |w, h| jaw_to(w, h, -30.0);
    let away: Step = |w, h| update(w, h, "jaw", moved(block(8.0, 8.0, 20.0), Point3::new(300.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]));
    let rows: [(&str, Step, Step, bool); 11] = [
        ("grows into the box", none, |w, h| version(w, h, 480.0), true),
        ("grows, then a second stock", none, |w, h| { version(w, h, 480.0); takes_over(w, h); }, true),
        ("a second stock, then it grows", none, |w, h| { takes_over(w, h); version(w, h, 480.0); }, true),
        ("a turn, then it grows", none, |w, h| { quarter(w, h); version(w, h, 480.0); }, true),
        ("the setup takes the stock over before the copy", takes_over, |w, h| version(w, h, 480.0), true),
        ("goes out of the box", in_the_box, away, true),
        ("another shape in the box", in_the_box, |w, h| version(w, h, 12.0), true),
        ("a jaw for a vise, in the box", vise_away, |w, h| jaw_for_the_vise(w, h, -430.0), true),
        ("a jaw for a vise, beside the box", vise_away, |w, h| jaw_for_the_vise(w, h, 0.0), false),
        ("grows beside the box", none, |w, h| version(w, h, 100.0), false),
        ("the same shape again", in_the_box, |w, h| version(w, h, 8.0), false),
    ];
    let mut bad = Vec::new();
    for (profile, (what, before, change, asks)) in [true, false].into_iter().flat_map(|p| rows.map(|r| (p, r))) {
        let (notes, end) = pasted_after(profile, before, change);
        let held = end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        if notes.iter().any(|n| n == LOOSE) != asks || held != asks || end.is_ok() == asks {
            bad.push(format!("{what}, profile={profile}: {notes:?}, {}", end.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
