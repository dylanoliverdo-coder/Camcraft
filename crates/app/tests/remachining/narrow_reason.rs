//! #4738: a 3D Pocket behind another operation keeps the generator's own
//! reason when the tool does not fit the open area. The "operations ahead"
//! text is for an area that the program ahead already machined.
//!
//! Provenance: our own regression of the #4738 report on made-up box
//! geometry; no vendor material consulted.

use super::*;

/// A 40x40x[0,20] plate with a blind slot 6 mm wide (X) and 20 mm long
/// (Y), sunk from the top to z=10. A 4 mm tool enters it; an 8 mm tool
/// does not, at any level.
fn plate_with_slot() -> Mesh {
    let mut facets = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0));
    facets.extend(outer.facets[0..2].iter().cloned());
    facets.extend(outer.facets[4..12].iter().cloned());
    let inner = cube(Point3::new(-3.0, -10.0, 10.0), Point3::new(3.0, 10.0, 20.0));
    facets.extend(inner.facets[0..2].iter().cloned());
    facets.extend(inner.facets[4..12].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-3.0, -10.0), (3.0, -10.0), (3.0, 10.0), (-3.0, 10.0)];
    let top = |(x, y): (f64, f64)| Point3::new(x, y, 20.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (a, b, c, d) = (top(o[k]), top(o[n]), top(i[n]), top(i[k]));
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    }
    Mesh::from_facets(facets)
}

fn slot_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    add_tool(&world, &mut history, "EM-0400-2FL");
    add_tool(&world, &mut history, "EM-0800-4FL");
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("box stock"));
    history.execute(&world, ImportModel::from_mesh("plate", plate_with_slot()));
    (world, history)
}

fn create_with(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) {
    let cmd = CreateOperation::new(world, name, tool, SrcRef::Entity("plate".into()), params);
    history.execute(world, cmd.expect("create pocket"));
}

fn refusal(world: &World, name: &str) -> String {
    let op = model::operation_of(world, &model::find_by_name(world, name).expect("entity")).expect("operation");
    match operation::generate(world, &op, name) {
        Err(GenError::Empty(m)) => m,
        other => panic!("expected a nothing-to-machine refusal, got {:?}", other.map(|(p, _)| p.moves.len())),
    }
}

#[test]
fn a_masked_pocket_too_narrow_for_its_tool_says_so() {
    let (world, mut history) = slot_world();
    let mut small = pocket(12.0);
    let OpParams::Pocket3D { stepover, .. } = &mut small else { unreachable!() };
    *stepover = 2.0;
    create_with(&world, &mut history, "A", "EM-0400-2FL", small);
    create_with(&world, &mut history, "B", "EM-0800-4FL", pocket(10.0));
    // Nothing ahead has cut: the generator's own reason, as always.
    let bare = refusal(&world, "B");
    assert!(bare.contains("too narrow for the 8 mm tool"), "{bare}");
    // A cuts the slot with the 4 mm tool: B now generates against a mask.
    generate(&world, &mut history, "A");
    assert_eq!(status(&world, "A"), OpStatus::Ok);
    let masked = refusal(&world, "B");
    assert_eq!(masked, bare, "the mask must not replace the true cause");
    assert!(!masked.contains("already machined"), "{masked}");
}
