//! #10015, #10018: the solid of a fixture that an import brings into a casting asks each
//! operation that cuts the casting, as a move of the fixture to that place does. An import
//! can give the tag with the shape, or bring a jaw that was not there. An operation with
//! typed heights stores no place, and the tool goes into the jaw all the same.
//! Provenance: the steps of the two issues, over the job of `turn_fixture_casting`.
use super::turn_casting::{floor, reviewed};
use super::turn_fixture_casting::{casting, program};
use super::turn_into_casting::carried;
use super::version_into_casting::{at, import_over, move_to, wrong_after};
use super::version_places::update;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};
use camcraft_app::commands::{DeleteFixture, ImportFixture, MoveModel, SetStockSourceOnly, TagFixture};

/// The job of `casting` with Setup1 turned, and the middle of the casting as it holds it.
/// The casting is away from the axis of the turn, so no two angles put it at one place.
pub(super) fn turned_casting(angle: f64) -> (World, History, Point3) {
    let (world, mut h) = casting();
    floor(&world, 6.0);
    let away = Location { pos: Point3::new(0.0, 200.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "blank", away).expect("the casting away from the axis"));
    if angle != 0.0 {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, angle]).expect("turn Setup1"));
    }
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    let b = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the casting");
    (world, h, Point3::new(f64::midpoint(b.min.x, b.max.x), f64::midpoint(b.min.y, b.max.y), 0.0))
}

/// #10015: a setup turns a body with no tag, and a fixture stands still. So the new shape was
/// read at the turned place only, and the old program posted. The import asks as one that
/// finds the tag there. Setup1 has the casting, or Setup2 takes it from Setup1.
#[test]
fn an_import_over_a_body_with_no_tag_asks_where_the_fixture_stands() {
    let mut bad = Vec::new();
    for (angle, carries) in [0.0, 90.0, 180.0].into_iter().flat_map(|a| [(a, false), (a, true)]) {
        for (tagged, asks) in [(false, true), (false, false), (true, true), (true, false)] {
            let (world, mut h, middle) = if carries { carried(angle, 6.0) } else { turned_casting(angle) };
            h.execute(&world, ImportModel::from_mesh("Block", Mesh::from_facets(at(-600.0, -500.0, block(8.0, 8.0, 14.0)))));
            if tagged {
                h.execute(&world, TagFixture::new(&world, "Block", Some("Setup2")).expect("the tag first"));
            }
            reviewed(&world, &mut h);
            // The gouge check of Setup2 can hold the job of a carried casting before.
            let before = program(&world, &mut h);
            assert!(carries || before.is_ok(), "Setup1 at {angle}: {before:?}");
            let (x, y) = if asks { (middle.x, middle.y) } else { (-600.0, -480.0) };
            let step = |w: &World, h: &mut History| import_over(w, h, "Block", at(x, y, block(8.0, 8.0, 14.0)));
            if let Some(why) = wrong_after(&world, &mut h, step, asks, &[VERSION]) {
                bad.push(format!("turned by {angle}, carried={carries}, tag first={tagged}, asks={asks}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The operation of `casting` as another kind, from Z10 down to a typed Z6.
pub(super) fn typed_heights(world: &World, kind: OpType) {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    if kind == OpType::Slot {
        return floor(world, 6.0);
    }
    let mut from = contour_params();
    let OpParams::Contour { top_z, bottom_z, .. } = &mut from else { panic!("expected Contour") };
    (*top_z, *bottom_z) = (Height::fixed(10.0), Height::fixed(6.0));
    let mut op = model::operation_of(world, &e).expect("params");
    op.params = retype_params(&from, kind as usize);
    e.entity_view(world).set(op);
    // A Face does not take the depth of the Contour: it stays at the top of the model.
    if kind == OpType::Face {
        face_at(world, 6.0);
    }
}

fn face_at(world: &World, z: f64) {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let mut op = model::operation_of(world, &e).expect("params");
    let OpParams::Face { cut_z, .. } = &mut op.params else { panic!("expected Face") };
    *cut_z = Height::fixed(z);
    e.entity_view(world).set(op);
}

/// The rows say something only when the tool goes below the top of the jaw at Z7.
#[test]
fn each_kind_with_typed_heights_cuts_down_to_z6() {
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour] {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}: {why}"));
        let path = model::toolpath_of(&world, &model::find_by_name(&world, "Slot").expect("the operation")).expect("its path").path;
        let lowest = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!((lowest - 6.0).abs() < 1e-6, "{kind:?} cuts down to Z{lowest}");
    }
}

pub(super) const JAW: &str = "Jaw";

pub(super) fn jaw(x: f64) -> Vec<Triangle> {
    at(x, 0.0, block(8.0, 8.0, 14.0))
}

pub(super) fn jaw_of_setup2(world: &World, h: &mut History, x: f64) {
    let import = ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(x)));
    h.execute(world, ImportFixture::new(world, import, Some("Setup2")).expect("the jaw of Setup2"));
}

fn no_jaw(world: &World, h: &mut History) {
    h.execute(world, DeleteFixture::new(world, JAW).expect("delete the jaw"));
}

type Step = fn(&World, &mut History);

/// #10018: the top of the jaw is at Z7, and the side of the casting at X-50. Only the Slot
/// stores a place, so only the Slot asked at a new version. A jaw that is imported for the
/// first time, or again after it was deleted, asked no operation at all.
fn asks_when_the_solid_of_a_jaw_comes_in(kind: OpType) {
    let away: Step = |w, h| jaw_of_setup2(w, h, -80.0);
    let inside: Step = |w, h| jaw_of_setup2(w, h, -30.0);
    let none: Step = |_, _| ();
    let rows: [(&str, Step, Step, &[&str]); 12] = [
        ("moves in", away, |w, h| move_to(w, h, JAW, 50.0, 0.0), &[LOOSE]),
        ("a new version comes in", away, |w, h| update(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("an import over it comes in", away, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("a new version goes out", inside, |w, h| update(w, h, JAW, jaw(-80.0)), &[VERSION]),
        ("an import over a body with no tag", |w, h| h.execute(w, ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(-80.0)))), |w, h| import_over(w, h, JAW, jaw(-30.0)), &[VERSION]),
        ("the first import", none, inside, &[LOOSE]),
        ("deleted, then imported again", |w, h| { jaw_of_setup2(w, h, -80.0); no_jaw(w, h); }, inside, &[LOOSE]),
        ("a new version beside", away, |w, h| update(w, h, JAW, jaw(-85.0)), &[]),
        ("the same version again, beside", away, |w, h| update(w, h, JAW, jaw(-80.0)), &[]),
        ("the same version again, inside", inside, |w, h| update(w, h, JAW, jaw(-30.0)), &[]),
        ("the same import again, inside", inside, |w, h| import_over(w, h, JAW, jaw(-30.0)), &[]),
        ("the first import, beside", none, away, &[]),
    ];
    let mut bad = Vec::new();
    for (what, before, step, by) in rows {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        before(&world, &mut h);
        reviewed(&world, &mut h);
        program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}, {what}: posts before: {why}"));
        if let Some(why) = wrong_after(&world, &mut h, step, !by.is_empty(), by) {
            bad.push(format!("{kind:?}, {what}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_asks_when_the_solid_of_a_jaw_comes_into_the_casting() {
    asks_when_the_solid_of_a_jaw_comes_in(OpType::Slot);
}

#[test]
fn a_face_asks_when_the_solid_of_a_jaw_comes_into_the_casting() {
    asks_when_the_solid_of_a_jaw_comes_in(OpType::Face);
}

#[test]
fn a_pocket_asks_when_the_solid_of_a_jaw_comes_into_the_casting() {
    asks_when_the_solid_of_a_jaw_comes_in(OpType::Pocket);
}

#[test]
fn a_contour_asks_when_the_solid_of_a_jaw_comes_into_the_casting() {
    asks_when_the_solid_of_a_jaw_comes_in(OpType::Contour);
}

pub(super) fn plain_jaw(world: &World, h: &mut History, x: f64) {
    h.execute(world, ImportModel::from_mesh(JAW, Mesh::from_facets(jaw(x))));
}

pub(super) fn tag_for(world: &World, h: &mut History, setup: &str) {
    h.execute(world, TagFixture::new(world, JAW, Some(setup)).expect("the tag"));
}

/// One step of a row: it gets the X of the jaw.
type TagStep = fn(&World, &mut History, f64);

/// #10060: the jaw stands in the casting already, and gets only the tag. The gouge check of
/// Setup1 does not read a fixture of Setup2, so the refusal went away with no word, or
/// another program posted. A jaw of Setup1 that becomes one of Setup2 leaves the strike
/// check of Setup1 in the same way.
fn asks_at_a_tag_in_the_casting(kind: OpType) {
    // What the jaw is before, the step, and whether the step gives it another tag.
    let rows: [(&str, Option<&str>, TagStep, bool); 7] = [
        ("the tag of Setup2", None, |w, h, _| tag_for(w, h, "Setup2"), true),
        ("the tag of its own setup", None, |w, h, _| tag_for(w, h, "Setup1"), true),
        ("an import of the same shape", None, |w, h, x| import_over(w, h, JAW, jaw(x)), true),
        ("from Setup1 to Setup2", Some("Setup1"), |w, h, _| tag_for(w, h, "Setup2"), true),
        ("from Setup1 to Setup2 by an import", Some("Setup1"), |w, h, x| import_over(w, h, JAW, jaw(x)), true),
        ("the tag that it has", Some("Setup2"), |w, h, _| tag_for(w, h, "Setup2"), false),
        ("the tag that it has, by its implicit name", Some("Setup1"), |w, h, _| h.execute(w, TagFixture::new(w, JAW, None).expect("the tag of the first setup")), false),
    ];
    let mut bad = Vec::new();
    for ((what, tag, step, new), x) in rows.into_iter().flat_map(|row| [(row, -30.0), (row, -80.0)]) {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        plain_jaw(&world, &mut h, x);
        if let Some(setup) = tag {
            tag_for(&world, &mut h, setup);
        }
        let asks = new && x == -30.0;
        if let Some(why) = wrong_after(&world, &mut h, |w, h| step(w, h, x), asks, &[LOOSE]) {
            bad.push(format!("{kind:?}, {what}, X{x}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_slot_asks_at_a_tag_of_a_jaw_in_the_casting() {
    asks_at_a_tag_in_the_casting(OpType::Slot);
}

#[test]
fn a_face_asks_at_a_tag_of_a_jaw_in_the_casting() {
    asks_at_a_tag_in_the_casting(OpType::Face);
}

#[test]
fn a_pocket_asks_at_a_tag_of_a_jaw_in_the_casting() {
    asks_at_a_tag_in_the_casting(OpType::Pocket);
}

#[test]
fn a_contour_asks_at_a_tag_of_a_jaw_in_the_casting() {
    asks_at_a_tag_in_the_casting(OpType::Contour);
}

pub(super) fn source(world: &World, body: &str) {
    let e = model::find_by_name(world, "Slot").expect("the operation");
    let mut op = model::operation_of(world, &e).expect("params");
    op.src = SrcRef::Entity(body.to_owned());
    e.entity_view(world).set(op);
}

/// An operation with its places on the part cuts the casting too. The gouge check refused the
/// Slot and the Pocket, and after the tag of Setup2 they posted. An operation on the jaw itself
/// cuts it on purpose, and its answer stays the same.
#[test]
fn an_operation_on_the_part_asks_at_a_tag_of_a_jaw_in_the_casting() {
    let mut bad = Vec::new();
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket] {
        for (src, x, asks) in [("part", -30.0, true), ("part", -80.0, false)] {
            let (world, mut h) = casting();
            typed_heights(&world, kind);
            plain_jaw(&world, &mut h, x);
            source(&world, src);
            if let Some(why) = wrong_after(&world, &mut h, |w, h| tag_for(w, h, "Setup2"), asks, &[LOOSE]) {
                bad.push(format!("{kind:?} on {src}, X{x}: {why}"));
            }
        }
    }
    for kind in [OpType::Face, OpType::Pocket] {
        let (world, mut h) = casting();
        typed_heights(&world, kind);
        plain_jaw(&world, &mut h, -30.0);
        source(&world, JAW);
        if kind == OpType::Face {
            // The top of the jaw is what this Face cuts.
            face_at(&world, 7.0);
        }
        if let Some(why) = wrong_after(&world, &mut h, |w, h| tag_for(w, h, "Setup2"), false, &[]) {
            bad.push(format!("{kind:?} on the jaw: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The import of a jaw of Setup2 asks an operation on the part as the tag does: a jaw that was
/// not there, and another shape over a body with no tag.
#[test]
fn an_operation_on_the_part_asks_when_an_import_brings_a_jaw_of_the_next_setup() {
    let mut bad = Vec::new();
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket] {
        for (over, note) in [(false, LOOSE), (true, VERSION)] {
            for (x, asks) in [(-30.0, true), (-85.0, false)] {
                let (world, mut h) = casting();
                typed_heights(&world, kind);
                source(&world, "part");
                if over {
                    plain_jaw(&world, &mut h, -80.0);
                }
                reviewed(&world, &mut h);
                program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}: posts before: {why}"));
                if let Some(why) = wrong_after(&world, &mut h, |w, h| jaw_of_setup2(w, h, x), asks, &[note]) {
                    bad.push(format!("{kind:?}, over a body={over}, X{x}: {why}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A setup that holds the part turned turns a body with no tag, and a fixture stands still. So
/// the tag reads the jaw at its place in the document, in the casting as the setup holds it.
#[test]
fn a_tag_in_a_turned_setup_reads_the_jaw_where_the_fixture_stands() {
    let mut bad = Vec::new();
    for angle in [0.0, 90.0, 180.0] {
        for asks in [true, false] {
            let (world, mut h, middle) = turned_casting(angle);
            let (x, y) = if asks { (middle.x, middle.y) } else { (-600.0, -480.0) };
            h.execute(&world, ImportModel::from_mesh(JAW, Mesh::from_facets(at(x, y, block(8.0, 8.0, 14.0)))));
            reviewed(&world, &mut h);
            if let Some(why) = wrong_after(&world, &mut h, |w, h| tag_for(w, h, "Setup2"), asks, &[LOOSE]) {
                bad.push(format!("turned by {angle}, asks={asks}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The only body in a box stock is what the setup cuts, as a soft jaw. Its tag for that setup
/// asks nothing: the strike check reads it from then on. A tag for the next setup takes it
/// away from each check of this one, so it asks. A second body in the box asks at each tag.
#[test]
fn the_only_body_in_a_box_asks_at_the_tag_of_another_setup_only() {
    for (second, setup, asks) in [(false, "Setup1", false), (false, "Setup2", true), (true, "Setup1", true), (true, "Setup2", true)] {
        let (world, mut h) = casting();
        let away = Location { pos: Point3::new(500.0, 0.0, 0.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location { pos: Point3::new(0.0, 0.0, -10.0), ..Default::default() }).expect("the box"));
        for name in ["blank", "next part"].into_iter().chain((!second).then_some("part")) {
            if second && name == "blank" {
                h.execute(&world, MoveModel::new(&world, name, away).expect("away from the box"));
            } else {
                h.execute(&world, camcraft_app::commands::DeleteEntity::new(&world, name).expect("one body less"));
            }
        }
        plain_jaw(&world, &mut h, -30.0);
        reviewed(&world, &mut h);
        tag_for(&world, &mut h, setup);
        let said = super::version_places::own_notes(&world, "Slot");
        assert_eq!(said, vec![LOOSE; usize::from(asks)], "second body={second}, {setup}");
        assert!(h.undo(&world) && super::version_places::own_notes(&world, "Slot").is_empty(), "undo, second body={second}, {setup}");
    }
}

/// A stock that is made from the jaw itself: the operation cuts the jaw, and reads its new
/// shape at the next generation, as a contour of each other part does (#8811). Its solid is
/// that stock, so nothing comes into it.
#[test]
fn a_new_version_of_the_jaw_that_is_the_stock_asks_no_typed_height() {
    let (world, mut h) = casting();
    typed_heights(&world, OpType::Contour);
    h.execute(&world, TagFixture::new(&world, "blank", Some("Setup2")).expect("the casting is a jaw of Setup2"));
    reviewed(&world, &mut h);
    update(&world, &mut h, "blank", block(102.0, 60.0, 20.0));
    assert!(super::version_places::own_notes(&world, "Slot").is_empty(), "a contour reads the new shape");
}
