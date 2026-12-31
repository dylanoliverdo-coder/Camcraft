//! #10060: an import over a body that is a fixture already gives it another shape and the tag
//! of another setup in one step. The strike check of the first setup does not read the body
//! from then on. So the import asks each operation that cuts the casting with the new shape
//! in it, also one with its places on the part.
//! Provenance: the two jobs of the pre-read of #10132, over the job of `turn_fixture_casting`.
use super::import_into_casting::{JAW, jaw, source, typed_heights};
use super::turn_fixture_casting::{casting, program};
use super::version_into_casting::{at, end_and_middle, insert_plate_in, insert_vise_in, wrong_after};
use super::version_places::own_notes;
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::ImportFixture;
use camcraft_app::commands::turn_places::{LOOSE, VERSION};

const KINDS: [OpType; 4] = [OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour];

/// What a row expects of the import.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Then {
    /// The operation asks, and the post is held by the note.
    Asks,
    /// Nothing asks, and the program posts.
    Posts,
    /// Nothing asks, and a check of the own setup holds the post.
    Refused,
}

fn import_for(world: &World, h: &mut History, body: &str, setup: &str, shape: Vec<Triangle>) {
    let import = ImportModel::from_mesh(body, Mesh::from_facets(shape));
    h.execute(world, ImportFixture::new(world, import, Some(setup)).expect("the import over the fixture"));
}

/// The import over `body`, then the path and the post. A row that is wrong gives its text. A
/// fixture of Setup1 far from the casting holds the post before the import, so the answer of
/// the post after it is not compared with the one before.
fn wrong_import(world: &World, h: &mut History, (body, setup): (&str, &str), shape: Vec<Triangle>, then: Then, note: &str) -> Option<String> {
    if then == Then::Asks {
        return wrong_after(world, h, |w, h| import_for(w, h, body, setup, shape), true, &[note]);
    }
    import_for(world, h, body, setup, shape);
    let said = own_notes(world, "Slot");
    let end = program(world, h);
    let right = match &end {
        Ok(_) => then == Then::Posts,
        Err(why) => then == Then::Refused && ![LOOSE, VERSION].iter().any(|note| why.contains(note)),
    };
    (!said.is_empty() || !right).then(|| format!("{said:?}, {}", end.err().unwrap_or_else(|| "it posts".into())))
}

/// The operation of `casting` as another kind, with its places on the part.
fn on_the_part(world: &World, kind: OpType) {
    typed_heights(world, kind);
    source(world, "part");
    if kind == OpType::Contour {
        // The part ends at Z5.
        let e = model::find_by_name(world, "Slot").expect("the operation");
        let mut op = model::operation_of(world, &e).expect("params");
        let OpParams::Contour { top_z, bottom_z, .. } = &mut op.params else { panic!("expected Contour") };
        (*top_z, *bottom_z) = (Height::fixed(5.0), Height::fixed(-2.0));
        e.entity_view(world).set(op);
    }
}

/// The jaw is a fixture of the first setup of the row. The new shape is 10 mm wide, so it is
/// another shape in each row. The strike check of Setup1 holds the job with the jaw at X-30 before the import.
#[test]
fn an_import_of_another_shape_over_a_fixture_asks_an_operation_on_the_part() {
    let mut bad = Vec::new();
    for kind in KINDS {
        for (from, to, was, setup, then) in [
            (-80.0, -30.0, "Setup1", "Setup2", Then::Asks),
            (-30.0, -30.0, "Setup1", "Setup2", Then::Asks),
            (-80.0, -30.0, "Setup2", "Setup2", Then::Asks),
            (-80.0, -85.0, "Setup1", "Setup2", Then::Posts),
            (-80.0, -30.0, "Setup1", "Setup1", Then::Refused),
        ] {
            let (world, mut h) = casting();
            on_the_part(&world, kind);
            import_for(&world, &mut h, JAW, was, jaw(from));
            let shape = at(to, 0.0, block(10.0, 8.0, 14.0));
            if let Some(why) = wrong_import(&world, &mut h, (JAW, setup), shape, then, VERSION) {
                bad.push(format!("{kind:?}, X{from} of {was} to X{to} for {setup}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A vise or a plate that CamCraft made for Setup1.
fn built_in(world: &World, h: &mut History, plate: bool, pos: Point3) -> String {
    if plate { insert_plate_in(world, h, "Setup1", pos) } else { insert_vise_in(world, h, "Setup1", pos) }
}

/// The vise or the plate stands far from the casting. The jaw that an import puts in its place
/// is steel of the user.
#[test]
fn an_import_of_a_jaw_over_a_vise_of_the_first_setup_asks_an_operation_on_the_part() {
    let far = Point3::new(400.0, 400.0, 0.0);
    let mut bad = Vec::new();
    for (plate, kind) in [false, true].into_iter().flat_map(|plate| KINDS.map(|kind| (plate, kind))) {
        for (x, setup, then) in [(-30.0, "Setup2", Then::Asks), (-80.0, "Setup2", Then::Posts), (-30.0, "Setup1", Then::Refused)] {
            let (world, mut h) = casting();
            on_the_part(&world, kind);
            let body = built_in(&world, &mut h, plate, far);
            // The shape is in the frame of the old body.
            let shape = at(x - far.x, -far.y, block(8.0, 8.0, 14.0));
            if let Some(why) = wrong_import(&world, &mut h, (&body, setup), shape, then, VERSION) {
                bad.push(format!("plate={plate}, {kind:?}, X{x} for {setup}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// An import of the very shape of the vise makes it steel of the user too, so it can be the
/// part from then on. It stands in the casting up to X-25, or ends 5 mm beside it.
#[test]
fn an_import_of_the_same_shape_over_a_vise_asks_for_another_setup() {
    let shape_of = |w: &World, body: &str| model::facets_of(w, &model::find_by_name(w, body).expect("the body")).expect("its shape").to_vec();
    let mut bad = Vec::new();
    for (plate, part) in [(false, true), (false, false), (true, true), (true, false)] {
        for (end, setup, then) in [(-25.0, "Setup2", Then::Asks), (-55.0, "Setup2", Then::Posts), (-25.0, "Setup1", Then::Refused)] {
            let (world, mut h) = casting();
            let body = built_in(&world, &mut h, plate, Point3::ZERO);
            let shape = shape_of(&world, &body);
            let (reach, middle) = end_and_middle(&shape);
            let (world, mut h) = casting();
            typed_heights(&world, OpType::Slot);
            if part {
                source(&world, "part");
            }
            let body = built_in(&world, &mut h, plate, Point3::new(end - reach, -middle, 0.0));
            if let Some(why) = wrong_import(&world, &mut h, (&body, setup), shape, then, LOOSE) {
                bad.push(format!("plate={plate}, on the part={part}, end X{end} for {setup}: {why}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
