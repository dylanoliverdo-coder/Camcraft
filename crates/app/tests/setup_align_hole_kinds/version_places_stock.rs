//! #8811: an operation on the stock stores places too, and they come from the
//! part in that stock. The stock can be a casting (a copy of another model), the
//! part can have the tag of a fixture (a soft jaw), and a later setup can take
//! the stock over. Each of them asks for a review when the part gets a new shape.
//! Provenance: the pre-reads of the pull request, over the plate of the parent suite.
use super::version_places::{own_notes, turned, update};
use super::*;
use camcraft_app::commands::turn_places::VERSION as NOTE;
use camcraft_app::commands::{ActivateSetup, CreateSetup, DeleteEntity, SetSetupStockSource, TagFixture};
use camcraft_app::{setup, setup_stock::StockSource};

const TOOL: &str = "EM-0400-2FL";
const FAR: Point3 = Point3 { x: 200.0, y: 0.0, z: 0.0 };

/// A closed block about the origin: the casting of the plate.
pub(super) fn block(dx: f64, dy: f64, dz: f64) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x * dx / 2.0, y * dy / 2.0, z * dz / 2.0);
    let mut t = Vec::new();
    for s in [-1.0, 1.0] {
        quad(&mut t, [p(s, -1.0, -1.0), p(s, 1.0, -1.0), p(s, 1.0, 1.0), p(s, -1.0, 1.0)], [s, 0.0, 0.0]);
        quad(&mut t, [p(-1.0, s, -1.0), p(1.0, s, -1.0), p(1.0, s, 1.0), p(-1.0, s, 1.0)], [0.0, s, 0.0]);
        quad(&mut t, [p(-1.0, -1.0, s), p(1.0, -1.0, s), p(1.0, 1.0, s), p(-1.0, 1.0, s)], [0.0, 0.0, s]);
    }
    t
}

fn slot_on_stock(world: &World, h: &mut History) {
    let slot = retype_params(&contour_params(), OpType::Slot as usize);
    h.execute(world, CreateOperation::new(world, "Slot", TOOL, SrcRef::Stock, slot).expect("slot"));
    assert!(own_notes(world, "Slot").is_empty(), "no note before the new version");
}

pub(super) fn stock_from(world: &World, h: &mut History, source: &str) {
    let made = StockShape::FromModel { source: source.into() };
    h.execute(world, SetStock::new(world, made, Location::default()).expect("a stock made from the model"));
}

/// The stock is a copy of the casting. The places of the slot come from the
/// finished part in it. A body beside the casting gave no place.
#[test]
fn a_new_version_of_the_part_in_a_casting_holds_an_operation_on_the_stock() {
    let (world, mut h) = document(Case::Baked, TOOL);
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(block(100.0, 60.0, 20.0))));
    let far = |tris| moved(tris, FAR, [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(far(target()))));
    stock_from(&world, &mut h, "blank");
    slot_on_stock(&world, &mut h);
    update(&world, &mut h, "other", far(turned(180.0)));
    assert!(own_notes(&world, "Slot").is_empty(), "a body beside the casting");
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Slot"), [NOTE], "the part in the casting");
    assert!(h.undo(&world), "the version");
    assert!(own_notes(&world, "Slot").is_empty(), "undo");
    update(&world, &mut h, "blank", block(100.0, 60.0, 22.0));
    assert_eq!(own_notes(&world, "Slot"), [NOTE], "the casting itself");
}

/// A soft jaw has the tag of a fixture, and an operation cuts it.
#[test]
fn a_new_version_of_a_tagged_part_in_the_block_holds_an_operation_on_the_stock() {
    let (world, mut h) = document(Case::Baked, TOOL);
    slot_on_stock(&world, &mut h);
    h.execute(&world, TagFixture::new(&world, "part", None).expect("a jaw now"));
    let before = own_notes(&world, "Slot");
    update(&world, &mut h, "part", turned(180.0));
    let after = own_notes(&world, "Slot");
    assert!(!before.iter().any(|n| n == NOTE) && after.iter().any(|n| n == NOTE), "{before:?} -> {after:?}");
}

/// Setup2 has no stock of its own: it cuts what Setup1 leaves of the copy.
#[test]
fn a_new_version_holds_an_operation_on_the_stock_that_a_later_setup_takes_over() {
    let (world, mut h) = document(Case::Baked, TOOL);
    stock_from(&world, &mut h, "part");
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("what is left"));
    assert!(setup::stock_entity(&world, Some("Setup2")).is_none(), "no stock of its own");
    slot_on_stock(&world, &mut h);
    let op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
    assert_eq!(op.setup.as_deref(), Some("Setup2"));
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Slot"), [NOTE]);
}

/// The stock copy holds the old plate, and the model of that name is already
/// the turned one (#7475). The version is the model again, but the copy turns.
#[test]
fn a_stock_copy_with_another_shape_than_its_model_holds_its_operation() {
    let (world, mut h) = document(Case::Baked, TOOL);
    stock_from(&world, &mut h, "part");
    slot_on_stock(&world, &mut h);
    h.execute(&world, DeleteEntity::new(&world, "part").expect("delete the part"));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(turned(180.0))));
    assert!(own_notes(&world, "Slot").is_empty(), "the copy has not changed yet");
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Slot"), [NOTE], "the copy changes");
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Slot"), [NOTE], "one note");
}
