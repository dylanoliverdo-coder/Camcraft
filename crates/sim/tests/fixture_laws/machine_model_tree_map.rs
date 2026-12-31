//! The map from a machine-file part tree to the input of the generated
//! machine model (#6868, moved from `camcraft-sim check`, #2586): a
//! linear part drives the letter of its name, else of its id; a part on
//! the table side runs against its program axis and a part on the tool
//! side with it, so that the spindle stands from the table by the axis
//! values; a head carries its spindle and tool-station numbers; a linear
//! part with no letter is refused by its id.
//!
//! Gate map (M4.4): covers camcraft_sim::machine_model.

use camcraft_sim::machine_model::{
    generate, spec_of_tree, BodyKind, JointKind, SpindleSpec, ToolStationSpec, TreeKind, TreeRow, TreeSide, TreeSpec,
};

fn row<'a>(id: &'a str, name: &'a str, kind: TreeKind, parent: Option<usize>) -> TreeRow<'a> {
    TreeRow {
        id,
        name,
        kind,
        parent,
        travel: None,
        axis: None,
        pivot: None,
        offset: None,
        side: None,
        sign: 1.0,
        spindle: None,
        tool_station: None,
    }
}

/// A bed, X and Y under the table, Z over it with the head.
fn mill() -> Vec<TreeRow<'static>> {
    let slide = |id, name, parent, travel, side| TreeRow { travel: Some(travel), side: Some(side), ..row(id, name, TreeKind::Linear, Some(parent)) };
    vec![
        row("base", "table", TreeKind::Table, None),
        slide("crl", "X", 0, (-300.0, 300.0), TreeSide::Table),
        slide("y", "saddle", 1, (-200.0, 200.0), TreeSide::Table),
        TreeRow { sign: -1.0, ..slide("col", "Z", 0, (-100.0, 400.0), TreeSide::Tool) },
        TreeRow {
            spindle: Some(SpindleSpec { diameter: Some(100.0), length: Some(150.0) }),
            tool_station: Some(ToolStationSpec { max_tool_length: Some(120.0), max_tool_diameter: Some(40.0) }),
            ..row("head", "head", TreeKind::Head, Some(3))
        },
    ]
}

#[test]
fn each_part_gets_its_joint_its_letter_and_its_side() {
    let TreeSpec { spec, drives, head_side } = spec_of_tree(&mill()).expect("the tree maps");
    let joints: Vec<JointKind> = spec.parts.iter().map(|p| p.joint).collect();
    assert_eq!(joints, [JointKind::Fixed, JointKind::Linear, JointKind::Linear, JointKind::Linear, JointKind::Fixed]);
    // The letter is the name's, else the id's ("y" of the part named "saddle").
    assert_eq!(drives, [None, Some((0, 1.0)), Some((1, 1.0)), Some((2, -1.0)), None], "letter and sign of each linear part");
    assert_eq!(head_side, [false, false, false, true, true], "the Z column and the head are on the spindle side");
    // A table-side part runs against its program axis; a tool-side part with it.
    assert_eq!(spec.parts[1].axis, Some([-1.0, 0.0, 0.0]), "X moves the table");
    assert_eq!(spec.parts[2].axis, Some([0.0, -1.0, 0.0]), "Y moves the table");
    assert_eq!(spec.parts[3].axis, Some([0.0, 0.0, 1.0]), "Z moves the tool");
    assert_eq!(spec.parts[4].spindle, Some(SpindleSpec { diameter: Some(100.0), length: Some(150.0) }));
    assert_eq!(spec.parts[4].tool_station, Some(ToolStationSpec { max_tool_length: Some(120.0), max_tool_diameter: Some(40.0) }));
    assert_eq!(spec.parts[0].spindle, None, "a table is no head");
}

#[test]
fn the_spindle_stands_from_the_table_by_the_axis_values() {
    let TreeSpec { spec, .. } = spec_of_tree(&mill()).expect("the tree maps");
    let model = generate(&spec).expect("the model builds");
    let corner = |bodies: &[camcraft_sim::machine_model::Body], id: &str, kind: BodyKind| {
        let b = bodies.iter().find(|b| b.part_id == id && b.kind == kind).expect("the body");
        [b.triangles[0].a.x, b.triangles[0].a.y, b.triangles[0].a.z]
    };
    let zero = model.pose(&[("crl", 0.0), ("y", 0.0), ("col", 0.0)]).expect("the zero pose");
    let at = model.pose(&[("crl", 30.0), ("y", -20.0), ("col", 70.0)]).expect("a pose");
    let moved = |id: &str, kind: BodyKind| {
        let (p, q) = (corner(&zero, id, kind), corner(&at, id, kind));
        [q[0] - p[0], q[1] - p[1], q[2] - p[2]]
    };
    let spindle = moved("head", BodyKind::Spindle);
    // The slide that carries the work (the last part of the table side).
    let work = moved("y", BodyKind::Block);
    assert_eq!(work, [-30.0, 20.0, 0.0], "the table goes against X and Y");
    assert_eq!(spindle, [0.0, 0.0, 70.0], "the spindle goes with Z");
    let from_table = [spindle[0] - work[0], spindle[1] - work[1], spindle[2] - work[2]];
    assert_eq!(from_table, [30.0, -20.0, 70.0], "the spindle from the table is the axis values");
}

#[test]
fn a_head_with_no_stated_number_is_still_a_head_and_a_stated_axis_is_kept() {
    let mut rows = mill();
    rows[4].spindle = None;
    rows[4].tool_station = None;
    rows[1].axis = Some([0.6, 0.8, 0.0]);
    rows[3].axis = Some([0.0, 0.6, 0.8]);
    let TreeSpec { spec, .. } = spec_of_tree(&rows).expect("the tree maps");
    assert_eq!(spec.parts[4].spindle, Some(SpindleSpec::default()), "the generator names the missing size");
    assert_eq!(spec.parts[4].tool_station, None);
    assert_eq!(spec.parts[1].axis, Some([-0.6, -0.8, 0.0]), "a stated axis on the table side is reversed");
    assert_eq!(spec.parts[3].axis, Some([0.0, 0.6, 0.8]), "a stated axis on the tool side is kept");
}

#[test]
fn a_linear_part_with_no_letter_is_refused_by_its_id() {
    let mut rows = mill();
    rows[2] = TreeRow { travel: Some((-1.0, 1.0)), ..row("q", "saddle", TreeKind::Linear, Some(1)) };
    assert_eq!(spec_of_tree(&rows).err().as_deref(), Some("linear part q names no X, Y or Z"));
}

#[test]
fn a_rotary_part_is_a_rotary_joint_and_drives_no_letter() {
    let mut rows = mill();
    rows.push(TreeRow { side: Some(TreeSide::Table), pivot: Some([1.0, 2.0, 3.0]), offset: Some([4.0, 5.0, 6.0]), ..row("a", "A", TreeKind::Rotary, Some(2)) });
    let TreeSpec { spec, drives, head_side } = spec_of_tree(&rows).expect("the tree maps");
    assert_eq!(spec.parts[5].joint, JointKind::Rotary);
    assert_eq!(spec.parts[5].axis, None, "a rotary axis is not reversed here");
    assert_eq!((spec.parts[5].pivot, spec.parts[5].offset), (Some([1.0, 2.0, 3.0]), [4.0, 5.0, 6.0]));
    assert_eq!((drives[5], head_side[5]), (None, false));
}
