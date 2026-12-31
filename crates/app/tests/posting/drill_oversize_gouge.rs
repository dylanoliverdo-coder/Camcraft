//! #7192: a drill over a through hole is refused by the post gate with
//! its overcut, not the height of the plate. Moved out of `posting.rs`
//! to keep that file from growing. Provenance: our own gate contract
//! (`stock_sim::overcut`); nothing from vendor binaries or output.

use super::*;

/// A 40x40x10 plate (centred on the origin) with a 5.8 x 5.8 square through
/// opening: one wall quad per side, caps wound outward.
fn holed_plate() -> camcraft_app::geometry::Mesh {
    use camcraft_app::geometry::Triangle;
    let tau = std::f64::consts::TAU;
    let at = |i: usize, half: f64, z: f64| {
        let a = tau * (i % 4) as f64 / 4.0 + tau / 8.0;
        let (x, y) = (a.cos(), a.sin());
        let s = x.abs().max(y.abs());
        Point3::new(x * half / s, y * half / s, z)
    };
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let mut f = Vec::new();
    for i in 0..4 {
        let j = i + 1;
        quad(at(j, 2.9, 10.0), at(i, 2.9, 10.0), at(i, 20.0, 10.0), at(j, 20.0, 10.0), &mut f);
        quad(at(i, 2.9, 0.0), at(j, 2.9, 0.0), at(j, 20.0, 0.0), at(i, 20.0, 0.0), &mut f);
        quad(at(i, 2.9, 10.0), at(j, 2.9, 10.0), at(j, 2.9, 0.0), at(i, 2.9, 0.0), &mut f);
        quad(at(j, 20.0, 10.0), at(i, 20.0, 10.0), at(i, 20.0, 0.0), at(j, 20.0, 0.0), &mut f);
    }
    camcraft_app::geometry::Mesh::from_facets(f)
}

/// The number after `worst ` in a gate line, mm.
fn worst(line: &str) -> f64 {
    line.split("worst ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(f64::NAN)
}

#[test]
fn an_oversize_drill_states_its_overcut_not_the_plate_height() {
    // A 6.2 mm drill through the 5.8 mm opening: it cuts 0.2 mm into
    // each wall at its midpoint, where the 0.4 mm lattice has a column
    // centre 0.1 mm inside the wall (x and y 3.0). The column verdict still convicts (the gate
    // refuses), but the worst it states is that reach into the part,
    // with the 10 mm column said beside it - not "worst 10 mm" alone.
    let world = new_world();
    let mut history = History::default();
    box_stock(&world, &mut history, 40.0, 40.0, 10.0);
    let mut drill = catalog_tool("DR-0600");
    drill.diameter = 6.2;
    history.execute(&world, AddTool::new(&world, "DR-0620", drill).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("plate", holed_plate()));
    let cmd = CreateOperation::new(
        &world,
        "Drill1",
        "DR-0620",
        SrcRef::Stock,
        drill_params(hole(0.0, 0.0, 2.9, 10.0, 0.0, true), 10.0, 14.0),
    );
    history.execute(&world, cmd.expect("create drill"));
    history.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generate drill"));

    let lines = posting::verification_gate(&world);
    let line = lines.iter().find(|l| l.contains("gouge:")).unwrap_or_else(|| panic!("the gate convicts: {lines:?}"));
    eprintln!("gate line: {line}");
    assert!(line.contains("below the model") && line.contains("into the part"), "{line}");
    let w = worst(line);
    assert!(w > 0.0 && w < 0.5, "the worst is the 0.2 mm reach, not the plate: {line}");
    assert!(line.contains("a column cut"), "the column's own height is said beside it: {line}");
    assert!(line.contains("Drill1"), "the op that reaches the worst cell is named: {line}");
}
