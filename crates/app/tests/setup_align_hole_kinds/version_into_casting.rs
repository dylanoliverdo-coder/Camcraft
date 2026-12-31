//! #9842: a new version of a body that comes into a stock made from a model (a casting)
//! asks for a review, as a move to that place does (#9754). The world has the old shape
//! when the update is made, so only the old shape was read, and the old program posted.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::turn_profile_casting::on_the_line;
use super::version_places::{own_notes, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{ActivateSetup, ImportFixture, InsertPlate, InsertVise, MoveFixture, PlaceModVisePair, PlatePlacement, RefitModVise, SetPlate, SetVise, VisePlacement};
use camcraft_app::plate::{self, PlateParams};
use camcraft_app::project;
use camcraft_app::vise::{self, ViseParams};

pub(super) fn at(x: f64, y: f64, tris: Vec<Triangle>) -> Vec<Triangle> {
    moved(tris, Point3::new(x, y, 0.0), [0.0, 0.0, 0.0, 1.0])
}

/// The new version comes in, then the path and the post. A version that asks nothing, and
/// the undo, give the first answer of the post again. A row that is wrong gives its text.
fn wrong(world: &World, h: &mut History, body: &str, new: Vec<Triangle>, asks: bool) -> Option<String> {
    wrong_after(world, h, |w, h| update(w, h, body, new), asks, &[VERSION])
}

/// [`wrong`], for each step that gives a body a new shape. Only the notes `by` can hold it.
pub(super) fn wrong_after(world: &World, h: &mut History, step: impl FnOnce(&World, &mut History), asks: bool, by: &[&str]) -> Option<String> {
    reviewed(world, h);
    let first = program(world, h);
    step(world, h);
    let said = own_notes(world, "Slot");
    let end = program(world, h);
    let held = end.as_ref().is_err_and(|why| why.contains("Slot") && by.iter().any(|note| why.contains(note)));
    let right = if asks { !said.is_empty() && said.iter().all(|note| by.contains(&note.as_str())) && held } else { said.is_empty() && end == first };
    // The path, then the version.
    let back = h.undo(world) && h.undo(world) && own_notes(world, "Slot").is_empty() && program(world, h) == first;
    (!right || !back).then(|| format!("{said:?}, {}, undo={back}", end.err().unwrap_or_else(|| "it posts".into())))
}

/// The body stands beside the casting, whose side is at X-50. The slot is from X-34 to
/// X-26. A body with no tag can be the part, so its new version asks too.
#[test]
fn a_new_version_that_comes_into_the_casting_asks() {
    let shapes: [(&str, f64, f64, bool); 4] = [
        ("in the slot", 8.0, -30.0, true),
        ("grows into the slot", 70.0, -55.0, true),
        ("beside the casting", 12.0, -80.0, false),
        ("against the casting", 30.0, -65.0, false),
    ];
    let mut bad = Vec::new();
    for ((what, long, x, asks), (tagged, line)) in shapes.into_iter().flat_map(|s| [(true, false), (true, true), (false, false), (false, true)].map(|k| (s, k))) {
        let (world, mut h) = casting();
        if line {
            on_the_line(&world, &mut h);
        }
        floor(&world, 6.0);
        let import = ImportModel::from_mesh("Jaw", Mesh::from_facets(at(-80.0, 0.0, block(8.0, 8.0, 14.0))));
        if tagged {
            h.execute(&world, ImportFixture::new(&world, import, Some("Setup2")).expect("the jaw of Setup2"));
        } else {
            h.execute(&world, import);
        }
        program(&world, &mut h).expect("posts before");
        if let Some(why) = wrong(&world, &mut h, "Jaw", at(x, 0.0, block(long, 8.0, 14.0)), asks) {
            bad.push(format!("{what}, tagged={tagged}, line={line}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

fn plate_of(label: &str) -> PlateParams {
    plate::preset(label).expect("a plate of the list").params()
}

fn vise_of(label: &str) -> ViseParams {
    vise::size(label).expect("a vise of the list").half_open()
}

fn insert_plate(world: &World, h: &mut History, pos: Point3) -> String {
    insert_plate_in(world, h, "Setup2", pos)
}

pub(super) fn insert_plate_in(world: &World, h: &mut History, setup: &str, pos: Point3) -> String {
    let at = Location { pos, ..Default::default() };
    let cmd = InsertPlate::new(world, &plate_of("300 x 300 mm"), Some(setup), PlatePlacement::At(at)).expect("the plate of the setup");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn insert_vise(world: &World, h: &mut History, pos: Point3) -> String {
    insert_vise_in(world, h, "Setup2", pos)
}

pub(super) fn insert_vise_in(world: &World, h: &mut History, setup: &str, pos: Point3) -> String {
    let at = Location { pos, ..Default::default() };
    let cmd = InsertVise::new(world, &vise_of("6 in"), Some(setup), VisePlacement::At(at)).expect("the vise of the setup");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

pub(super) fn import_over(world: &World, h: &mut History, body: &str, new: Vec<Triangle>) {
    let import = ImportModel::from_mesh(body, Mesh::from_facets(new));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("the import over the fixture"));
}

/// A plate or a vise of CamCraft is no part. The jaw that is imported in its place can be
/// one, so it asks as a jaw that stood there before: the marker of the old body is in the
/// world still when the update is made. The old body stands far from the casting.
#[test]
fn a_jaw_in_the_place_of_a_plate_or_a_vise_asks_in_the_casting() {
    let mut bad = Vec::new();
    for (plate, whole) in [(true, true), (true, false), (false, true), (false, false)] {
        for (x, asks) in [(-30.0, true), (-80.0, false)] {
            let (world, mut h) = casting();
            floor(&world, 6.0);
            let far = Point3::new(400.0, 400.0, 0.0);
            let body = if plate { insert_plate(&world, &mut h, far) } else { insert_vise(&world, &mut h, far) };
            program(&world, &mut h).expect("posts before");
            // The shape is in the frame of the old body.
            let jaw = at(x - far.x, -far.y, block(8.0, 8.0, 14.0));
            let step = |w: &World, h: &mut History| if whole { import_over(w, h, &body, jaw) } else { update(w, h, &body, jaw) };
            if let Some(why) = wrong_after(&world, &mut h, step, asks, &[VERSION]) {
                bad.push(format!("plate={plate}, import={whole}, X{x}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

pub(super) fn move_to(world: &World, h: &mut History, body: &str, x: f64, y: f64) {
    let to = Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
    h.execute(world, MoveFixture::new(world, body, to).expect("the move"));
}

/// The project after a save and a load, with its own undo steps.
fn reopened(world: &World) -> (World, History) {
    let read = new_world();
    project::open(&read, &project::save_text(world).expect("save")).expect("open");
    (read, History::default())
}

/// #9881: a jaw that an import put in the place of a vise or a plate is steel of the user
/// from then on. `UpdateModel` left the sizes of the vise on it, so its next step was read
/// as that of a vise: silent, and the old program posted. A saved project can have such
/// sizes too.
#[test]
fn a_jaw_that_replaced_a_vise_or_a_plate_asks_at_its_next_step() {
    let far = 400.0;
    let mut bad = Vec::new();
    for (plate, whole, saved) in [(false, false, false), (false, true, false), (false, true, true), (true, false, false), (true, true, false)] {
        // The jaw goes into the slot or out of it, by a move or by a new version. The last
        // two rows stay beside the casting.
        for (from, to, version) in [(-80.0, -30.0, false), (-30.0, -80.0, false), (-30.0, -80.0, true), (-80.0, -30.0, true), (-80.0, -85.0, false), (-80.0, -85.0, true)] {
            let (world, mut h) = casting();
            floor(&world, 6.0);
            let pos = Point3::new(far, far, 0.0);
            let body = if plate { insert_plate(&world, &mut h, pos) } else { insert_vise(&world, &mut h, pos) };
            let jaw = |x: f64| at(x - far, -far, block(8.0, 8.0, 14.0));
            if whole { import_over(&world, &mut h, &body, jaw(from)) } else { update(&world, &mut h, &body, jaw(from)) }
            let (world, mut h) = if saved {
                let e = model::find_by_name(&world, &body).expect("the jaw");
                let mut def = camcraft_app::fixture::def_of(&world, &e).expect("a fixture");
                def.vise = Some(vise_of("6 in"));
                e.entity_view(&world).set(def);
                let (world, h) = reopened(&world);
                let e = model::find_by_name(&world, &body).expect("the jaw");
                assert!(camcraft_app::fixture::def_of(&world, &e).is_some_and(|d| d.vise.is_some()), "the file has the sizes");
                (world, h)
            } else {
                (world, h)
            };
            let step = |w: &World, h: &mut History| if version { update(w, h, &body, jaw(to)) } else { move_to(w, h, &body, far + to - from, far) };
            let asks = from.max(to) > -50.0;
            if let Some(why) = wrong_after(&world, &mut h, step, asks, &[if version { VERSION } else { LOOSE }]) {
                bad.push(format!("plate={plate}, import={whole}, saved={saved}, X{from} to X{to}, version={version}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A vise that still has the shape of its sizes is no part, also after a save and a load:
/// its move into the casting asks nothing.
#[test]
fn a_vise_of_camcraft_that_moves_into_the_casting_asks_nothing() {
    for saved in [false, true] {
        let (world, mut h) = casting();
        floor(&world, 6.0);
        let body = insert_vise(&world, &mut h, Point3::new(400.0, 400.0, 0.0));
        let (world, mut h) = if saved { reopened(&world) } else { (world, h) };
        let why = wrong_after(&world, &mut h, |w, h| move_to(w, h, &body, 0.0, 0.0), false, &[]);
        assert_eq!(why, None, "saved={saved}");
    }
}

/// The end of the mesh along X, and its middle along Y.
pub(super) fn end_and_middle(tris: &[Triangle]) -> (f64, f64) {
    let points = || tris.iter().flat_map(|t| [t.a, t.b, t.c]);
    let (lo, hi) = points().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    (points().fold(f64::NEG_INFINITY, |hi, p| hi.max(p.x)), f64::midpoint(lo, hi))
}

/// A larger plate or vise of CamCraft is one still, as after a move into the casting: it
/// asks nothing. The very same shape as an import asks, so the shape is in the casting.
#[test]
fn a_larger_plate_or_vise_of_camcraft_asks_nothing_in_the_casting() {
    let mut bad = Vec::new();
    for (plate, own) in [(true, true), (true, false), (false, true), (false, false)] {
        let (world, mut h) = casting();
        floor(&world, 6.0);
        let (small, large) = if plate {
            (plate_of("300 x 300 mm").mesh(), plate_of("400 x 300 mm").mesh())
        } else {
            (vise_of("6 in").mesh(), vise_of("8 in").mesh())
        };
        // The small one ends 5 mm beside the casting, whose side is at X-50.
        let (end, middle) = end_and_middle(&small.expect("the small mesh"));
        let pos = Point3::new(-55.0 - end, -middle, 12.0);
        let body = if plate { insert_plate(&world, &mut h, pos) } else { insert_vise(&world, &mut h, pos) };
        program(&world, &mut h).expect("posts before");
        let step = |w: &World, h: &mut History| match (own, plate) {
            (true, true) => h.execute(w, SetPlate::new(w, &body, plate_of("400 x 300 mm")).expect("the larger plate")),
            (true, false) => h.execute(w, SetVise::new(w, &body, vise_of("8 in")).expect("the larger vise")),
            _ => import_over(w, h, &body, large.expect("the large mesh")),
        };
        if let Some(why) = wrong_after(&world, &mut h, step, !own, &[VERSION]) {
            bad.push(format!("plate={plate}, own edit={own}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The box of Setup2 between its two jaws, on the -Y side of the casting.
fn deep_box(world: &World, h: &mut History, depth: f64, shift: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate"));
    let at = Location { pos: Point3::new(0.0, depth / 2.0 - 30.0 + shift, 0.0), ..Default::default() };
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: depth, dz: 20.0 }, at).expect("the box"));
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate"));
}

/// The rig of `mod_vise_edit.rs`, moved by `shift` along Y. Then the box gets deeper.
/// The result is the adjustable jaw, which is not fitted again yet.
pub(super) fn pair_at_a_deeper_box(world: &World, h: &mut History, (from, to): (f64, f64), shift: f64) -> String {
    deep_box(world, h, from, shift);
    let row = camcraft_app::modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adjustable) = (row.fixed(), row.adjustable());
    let p = plate_of("770MX table 28 x 15 in");
    let (x, y) = p.grid().locate("C14").expect("hole");
    let at = Location { pos: Point3::new(-fixed.centre_x() - x, -30.0 - fixed.face_offset - y + shift, 0.0), ..Default::default() };
    let cmd = InsertPlate::new(world, &p, Some("Setup2"), PlatePlacement::At(at)).expect("the plate of Setup2");
    let plate = cmd.name().to_owned();
    h.execute(world, cmd);
    let cmd = PlaceModVisePair::new(world, &plate, &fixed, &adjustable, "C14", 0.0).expect("the pair");
    let jaw = cmd.names().1.to_owned();
    h.execute(world, cmd);
    deep_box(world, h, to, shift);
    jaw
}

/// The largest Y of the jaw. The side of the casting is at Y-30.
fn end_of(world: &World, jaw: &str) -> f64 {
    let e = model::find_by_name(world, jaw).expect("the jaw");
    model::world_facets(world, &e).expect("its facets").iter().flat_map(|t| [t.a, t.b, t.c]).fold(f64::NEG_INFINITY, |y, p| y.max(p.y))
}

/// `RefitModVise` gives the jaw another slide (its shape) and another hole (its place) in
/// one step. The update read the new shape at the old place, and the move read the old
/// shape at the new place, so a jaw that got longer came into the casting with no note.
/// The end of the jaw is so many mm behind the side of the casting, or 2 mm clear of it.
#[test]
fn a_jaw_that_is_fitted_again_into_the_casting_asks() {
    let refit = |w: &World, h: &mut History, jaw: &str| h.execute(w, RefitModVise::to_partner(w, jaw).expect("the refit"));
    let mut bad = Vec::new();
    for depths in [(60.0, 70.0), (60.0, 76.0), (60.0, 85.0), (60.0, 100.0), (52.0, 80.0), (52.0, 100.0)] {
        // Where the jaw ends with no shift.
        let (world, mut h) = casting();
        let jaw = pair_at_a_deeper_box(&world, &mut h, depths, 0.0);
        refit(&world, &mut h, &jaw);
        let end = end_of(&world, &jaw);
        for deep in [-2.0, 1.0, 3.0, 6.0, 10.0, 15.0] {
            let (world, mut h) = casting();
            floor(&world, 6.0);
            let jaw = pair_at_a_deeper_box(&world, &mut h, depths, deep - 30.0 - end);
            // A jaw that is in the casting from its insert on asked there (#10163).
            assert_eq!(!own_notes(&world, "Slot").is_empty(), end_of(&world, &jaw) > -30.0 + 1e-6, "box {depths:?}, {deep} mm in: the insert");
            reviewed(&world, &mut h);
            program(&world, &mut h).expect("posts before");
            // The old shape at the new place is in the casting: one question too many.
            let asks = deep > 0.0 || depths == (52.0, 100.0);
            if let Some(why) = wrong_after(&world, &mut h, |w, h| refit(w, h, &jaw), asks, &[VERSION, LOOSE]) {
                bad.push(format!("box {depths:?}, {deep} mm in: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 takes the casting from Setup1 and holds it turned. The jaw of Setup3 stands at
/// X400 Y400, and its new shape comes into the casting as Setup2 holds it. The gouge check
/// of Setup2 reads the casting as a model, so the note must be the reason of the hold.
#[test]
fn a_new_version_that_comes_into_a_carried_casting_asks() {
    let mut bad = Vec::new();
    for (angle, asks) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, true), (a, false)]) {
        let (world, mut h, middle) = carried(angle, 6.0);
        // The shape is in the frame of the jaw.
        let (x, y) = if asks { (middle.x - 400.0, middle.y - 400.0) } else { (20.0, 0.0) };
        if let Some(why) = wrong(&world, &mut h, "part", at(x, y, block(8.0, 8.0, 14.0)), asks) {
            bad.push(format!("Setup2 at {angle}, asks={asks}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
