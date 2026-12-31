//! #8085: the steel sweep's short-way fact comes from the machine that
//! the op's setup mounts, read the way posting reads it, and the post
//! gate's own law (`fixture_struck::op_hits`) walks by it.
//! Provenance: the shipped microARC file and our own variants of it.

use serde_json::{json, Value};

use super::a_turn_short_of;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::commands::{AddTool, CreateOperation, CreateSetup, History, ImportModel, SetOperationSetup, SetSetupMachine};
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::{Mesh, Point3, Triangle};
use crate::machine::{parse_mch, Machine};
use crate::operation::{Height, OpParams, SrcRef};

fn mch(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const MICROARC: &str = "assets/machines/tormach-770mx-microarc4-right.mch";

/// The microARC (a lone A table along -X); `with` "b_on_a" puts a B
/// table along Y on the A (the `Letters` nest), "b_head" a B head along
/// Y over the spindle and the A turned to +X (an A table under a B head,
/// `AOuter`, no travel).
pub(crate) fn machine(with: Option<&str>) -> Machine {
    let mut v: Value = serde_json::from_str(&mch(MICROARC)).expect("JSON");
    let b = json!({ "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0] });
    match with {
        Some("b_on_a") => {
            v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A")["parts"] = json!([b]);
        }
        Some(_) => {
            let col = v.pointer_mut("/kinematics/default/parts/0/parts/1").expect("the Z column");
            let mut b = b;
            b["parts"] = col["parts"].clone();
            col["parts"] = json!([b]);
            let a = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A");
            a["axis"] = json!([1.0, 0.0, 0.0]);
        }
        None => {}
    }
    parse_mch(&v.to_string()).expect("parses")
}

#[test]
fn the_mounted_machine_states_whether_a_turn_about_x_posts_short() {
    let world = crate::world::new_world();
    assert!(!a_turn_short_of(&world, None), "no machine: the long way");
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    assert!(a_turn_short_of(&world, None), "a lone A along -X");
    // The same A table carrying a B table along Y: the letters are
    // posted as they come, so B -180 then B 180 turns the long way.
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    assert!(!a_turn_short_of(&world, None), "an A table carrying a B table");
    crate::machine::set(&world, "ahead_b.mch", Some(&machine(Some("b_head"))));
    assert!(!a_turn_short_of(&world, None), "an A table under a B head (#8225 B1)");
}

/// #8225 SF1 (O6): the fact is the op's own setup's machine (#388),
/// never the active one or the document's.
#[test]
fn a_setup_that_mounts_its_own_machine_is_read_not_the_document() {
    let world = crate::world::new_world();
    let mut h = History::default();
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let mount = SetSetupMachine::new(&world, "Setup2", Some(("microarc.mch".into(), Some(machine(None)))));
    h.execute(&world, mount.expect("mount"));
    assert!(!a_turn_short_of(&world, Some("Setup1")), "Setup1 follows the document's A/B table");
    assert!(a_turn_short_of(&world, Some("Setup2")), "Setup2 mounts the microARC");
    assert!(!a_turn_short_of(&world, None), "the first setup, Setup1");
}

/// A bar of radius 6 along X through the origin, the op's material.
fn laid_bar() -> Mesh {
    let m = crate::geometry::cylinder(12.0, 32.0, 32);
    let s = |p: Point3| Point3::new(p.z - 16.0, p.x, p.y);
    Mesh::from_facets(m.facets.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect())
}

/// The post gate's law on one seam move under the A line: from a pose
/// that reads B -180 to one 0.1 deg on that reads B 180, the tip 15 mm
/// off the line, as a feed or a rapid (the band law, the rapids law).
/// The table's top stands 20 mm under the line.
/// `meshes`, tagged fixtures riding the A, are read by their meshes
/// (`verify::mesh_refined`).
fn seam_hits(world: &flecs_ecs::prelude::World, seam: Seam, kind: MoveKind, meshes: &[MeshedFixture]) -> Vec<usize> {
    seam_hits_over(world, seam, kind, meshes, -20.0)
}

/// [`seam_hits`] with the table's top at `top`.
fn seam_hits_over(world: &flecs_ecs::prelude::World, (from, to): Seam, kind: MoveKind, meshes: &[MeshedFixture], top: f64) -> Vec<usize> {
    assert_eq!(crate::cl::axis_to_angles(from)[1], -180.0, "the first pose reads B-180");
    assert_eq!(crate::cl::axis_to_angles(to)[1], 180.0, "the second reads B180");
    let e = crate::model::find_by_name(world, "OP").expect("op");
    let op = crate::model::operation_of(world, &e).expect("operation");
    assert!(crate::fixture::rotary_axis_of(world, &op).is_some(), "the op turns about a stated line");
    let at = |a: [f64; 3]| Point3::new(15.0 * a[0], 15.0 * a[1], 15.0 * a[2]);
    let feed = Move::new(MoveKind::Feed, at(from), at(from), Some(500.0)).with_axis(from);
    let seam = Move::new(kind, at(from), at(to), (kind == MoveKind::Feed).then_some(500.0)).with_axis(to);
    let path = Toolpath::new(vec![feed, seam]);
    let table = [FixtureBox { min: Point3::new(-500.0, -200.0, -400.0), max: Point3::new(500.0, 200.0, top) }];
    let turning: Vec<_> = meshes.iter().map(|m| m.aabb).collect();
    let warns = crate::fixture_struck::op_hits(world, &op, &path, &turning, &table, meshes).expect("judged");
    crate::fixture_struck::warned_moves(&warns)
}

/// One seam move's two tool axes.
pub(crate) type Seam = ([f64; 3], [f64; 3]);

/// The bar, a ball and a Rotary Parallel op `OP` about X; the seams
/// under the line at A 12 and at the bottom pole (A -0.05 to A 0.05).
pub(crate) fn seam_world() -> (flecs_ecs::prelude::World, History, [Seam; 2]) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", laid_bar()));
    let params = OpParams::RotaryParallel {
        tolerance: 0.1,
        chord_tolerance: None,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(6.0),
        bottom_z: Height::fixed(1.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        picks: Default::default(),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    let op = CreateOperation::new(&world, "OP", name, SrcRef::Entity("bar".into()), params);
    h.execute(&world, op.expect("create"));
    let under = |deg: f64, x: f64| [x, deg.to_radians().sin(), -deg.to_radians().cos()];
    let seams = [(under(12.0, -0.0), under(12.1, 0.0)), (under(-0.05, -0.0), under(0.05, 0.0))];
    (world, h, seams)
}

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];

/// #8225 SF1 (O4, O5) and B1: one seam path through the post gate's
/// law. The microARC posts the turn short: clear. An A table carrying a
/// B table posts it the long way through B 0: the hit is read. An A table
/// with no travel under a B head is read at the joints that the post
/// writes (#9778): 0.1 deg of A at A 12, a full A turn at the pole. B
/// stays at 0, so the tool stands upright through that turn and its tip
/// goes down to 15 mm under the line: clear of a table 20 mm under it, and
/// in a table 14 mm under it.
#[test]
fn the_post_gate_walks_the_seam_by_the_mounted_machine() {
    let (world, _h, seams) = seam_world();
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, &[]), Vec::<usize>::new(), "{kind:?}: the microARC turns A the short way");
    }
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, &[]), vec![1], "b_on_a {kind:?}: the long way is judged");
    }
    let b_head = machine(Some("b_head"));
    crate::machine::set(&world, "ab.mch", Some(&b_head));
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        let at = Point3::new(0.0, 0.0, 0.0);
        let path = Toolpath::new([seam.0, seam.1].map(|a| Move::new(kind, at, at, None).with_axis(a)).to_vec());
        let a: Vec<f64> = crate::machine::tilt_chain::path_joints(&b_head, &path)
            .into_iter()
            .map(|j| j.expect("leans").expect("solved").joints[0])
            .collect();
        let turn = (a[1] - a[0]).abs();
        let struck = if seam == seams[0] {
            assert!((turn - 0.1).abs() < 2e-3, "the post turns A {turn} deg at A 12");
            vec![]
        } else {
            assert!(turn > 359.0, "the post turns A {turn} deg at the pole");
            vec![1]
        };
        assert_eq!(seam_hits(&world, seam, kind, &[]), Vec::<usize>::new(), "b_head {kind:?}: the tip stays 5 mm over the table");
        assert_eq!(seam_hits_over(&world, seam, kind, &[], -14.0), struck, "b_head {kind:?}: a turn of {turn} deg over a higher table");
    }
}

/// #8225 r4 S1 (M4) and S2 (M1, M7): the post gate and the generator's
/// job read the machine the op's OWN setup mounts. The document mounts
/// the microARC (short); the op moves to Setup2, which mounts the A
/// table carrying a B table (the long way): the hit stands.
#[test]
fn an_op_on_a_setup_mounting_an_ab_table_is_judged_on_it_not_the_document() {
    let (world, mut h, seams) = seam_world();
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let mount = SetSetupMachine::new(&world, "Setup2", Some(("ab.mch".into(), Some(machine(Some("b_on_a"))))));
    h.execute(&world, mount.expect("mount"));
    h.execute(&world, SetOperationSetup::new(&world, "OP", Some("Setup2")).expect("move"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    assert_eq!(op.setup.as_deref(), Some("Setup2"));
    assert!(a_turn_short_of(&world, None), "the first setup follows the document's microARC");
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, &[]), vec![1], "{kind:?}: Setup2's A/B table turns the long way");
    }
    let job = crate::operation::collect_job(&world, &op, "OP").unwrap_or_else(|e| panic!("job: {e:?}"));
    assert!(!job.a_turn_short(), "the generator's warnings and link re-judge read Setup2's machine");
}

/// #8225 r4 S1 (M5): with a tagged meshed fixture riding the A the
/// gate's verdict runs through `mesh_refined`, and the table (a plain
/// box) is judged in its `plain` sub-holding with the machine's fact.
/// The fixture's box is struck too, but its steel, a block in the far
/// corner, is not: the mesh acquits it, and the hit read is the table's.
#[test]
fn a_meshed_fixture_beside_the_table_keeps_the_tables_seam_hit() {
    let (world, _h, seams) = seam_world();
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    let (lo, hi) = (Point3::new(-499.0, -199.0, -399.0), Point3::new(499.0, 199.0, -21.0));
    let block = crate::geometry::cube(Point3::new(480.0, 180.0, -399.0), Point3::new(499.0, 199.0, -380.0));
    let vise = MeshedFixture::new("Vise1", FixtureBox { min: lo, max: hi }, block.facets);
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, std::slice::from_ref(&vise)), vec![1], "{kind:?}: the table's long-way hit");
    }
}

/// #9702: `fixed_rotary_axis_of` only keeps the rotary axis when the
/// mounted machine actually turns the work about that axis; head-tilting
/// machines and mixed machines whose head tilts that axis stand down to
/// `None` so fixed steel is judged directly against the leaning tool.
#[test]
fn fixed_rotary_axis_of_follows_work_turning_kinematics_not_head_tilts() {
    let (world, _h, _) = seam_world();
    let op_e = crate::model::find_by_name(&world, "OP").expect("op");
    let op_x = crate::model::operation_of(&world, &op_e).expect("operation");

    assert!(crate::fixture::rotary_axis_of(&world, &op_x).is_some());
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op_x).is_some(), "no machine mounted keeps axis");

    let tilt = parse_mch(&mch("assets/machines/tilthead.mch")).expect("tilthead");
    crate::machine::set(&world, "tilthead.mch", Some(&tilt));
    assert!(crate::fixture::rotary_axis_of(&world, &op_x).is_some());
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op_x).is_none(), "tilting head does not turn the part");

    let lcnc = parse_mch(&mch("assets/machines/linuxcnc-4axis.mch")).expect("linuxcnc-4axis");
    crate::machine::set(&world, "linuxcnc-4axis.mch", Some(&lcnc));
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op_x).is_some(), "A rotary table turns the part about X");

    // Mixed A-table + B-head: table turns the op's X axis.
    crate::machine::set(&world, "ab_mixed.mch", Some(&machine(Some("b_head"))));
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op_x).is_some(), "A table turns X on mixed A+B_head");

    // Mixed C-table + A-head: work-turning axis is Z, not the op's X axis -> head tilts X.
    let mut c_table_a_head = machine(Some("b_head"));
    for ax in &mut c_table_a_head.axes {
        if ax.rotary && ax.turns_part == Some(true) {
            ax.name = "C".into();
            ax.axis = Some([0.0, 0.0, 1.0]);
        } else if ax.rotary && ax.turns_part == Some(false) {
            ax.name = "A".into();
            ax.axis = Some([1.0, 0.0, 0.0]);
        }
    }
    crate::machine::set(&world, "ca_mixed.mch", Some(&c_table_a_head));
    assert!(crate::fixture::rotary_axis_of(&world, &op_x).is_some());
    assert!(
        crate::fixture::fixed_rotary_axis_of(&world, &op_x).is_none(),
        "C table (Z) + A head (X) tilts the head about X rather than turning the work"
    );
}

/// The hits of one feed move at `axis` (and spindle C `c`) against `fixed` steel, by the post gate's law.
fn fixed_hits(world: &flecs_ecs::prelude::World, (from, to): (Point3, Point3), axis: [f64; 3], c: Option<f64>, fixed: &[FixtureBox]) -> usize {
    let e = crate::model::find_by_name(world, "OP").expect("op");
    let op = crate::model::operation_of(world, &e).expect("operation");
    let mv = Move::new(MoveKind::Feed, from, to, Some(500.0)).with_axis(axis);
    let mv = match c {
        Some(deg) => mv.with_rotary(deg),
        None => mv,
    };
    let warns = crate::fixture_struck::op_hits(world, &op, &Toolpath::new(vec![mv]), &[], fixed, &[]).expect("judged");
    crate::fixture_struck::warned_moves(&warns).len()
}

/// `m` as a job saved before #804 has it: no rotary states what it turns.
fn unstated(m: &Machine) -> Machine {
    let mut m = m.clone();
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        assert!(a.turns_part.take().is_some(), "{}: a parsed file states it", a.name);
    }
    m
}

/// #9702: the machine's own table under a tool that leans 80 deg about X,
/// its holder in the table. Only a rotary that states that it turns the
/// part acquits the table; a head and an unstated rotary do not.
#[test]
fn only_a_stated_work_turning_rotary_acquits_the_machine_table() {
    let (world, _h, _) = seam_world();
    let mut v: Value = serde_json::from_str(&mch("assets/machines/tilthead.mch")).expect("JSON");
    let z = v.pointer_mut("/kinematics/default/parts/0/parts/1").expect("the Z column");
    z["travel"]["min"] = json!(-35.0);
    let head = parse_mch(&v.to_string()).expect("tilthead, its table 35 mm under the bar");
    let lean = 80.0_f64.to_radians();
    let (tip, axis) = ((Point3::new(-2.0, 12.0, -28.0), Point3::new(2.0, 12.0, -28.0)), [0.0, lean.sin(), lean.cos()]);

    crate::machine::set(&world, "tilthead.mch", Some(&head));
    let table = crate::fixture::workholding_for(&world, None).1;
    assert_eq!(table.len(), 1, "the derived Machine/Table is the one fixed box");
    assert_eq!(fixed_hits(&world, tip, axis, None, &table), 1, "a head: the holder is in the table");
    crate::machine::set(&world, "tilthead.mch", Some(&unstated(&head)));
    assert_eq!(fixed_hits(&world, tip, axis, None, &table), 1, "the head unstated: the same");

    // The same steel and move on an A table: the part turns and the tool stands upright.
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    assert_eq!(fixed_hits(&world, tip, axis, None, &table), 0, "a stated A table acquits");
    crate::machine::set(&world, "microarc.mch", Some(&unstated(&machine(None))));
    assert_eq!(fixed_hits(&world, tip, axis, None, &table), 1, "the A table unstated does not");
}

/// #9833: the law of a lone table is for 3+2 only. A rotary operation keeps
/// the reading about its own line: the tip stands at Y29.7 Z7 with the tool
/// upright. A block on the cutter there is struck, and one at the tip in the
/// frame of the part is not.
#[test]
fn a_rotary_operation_on_a_lone_table_keeps_its_own_line() {
    let (world, _h, _) = seam_world();
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    let (s, c) = 80.0_f64.to_radians().sin_cos();
    let (tip, axis) = ((Point3::new(-2.0, 12.0, -28.0), Point3::new(2.0, 12.0, -28.0)), [0.0, s, c]);
    let block = |y: f64, z: f64| [FixtureBox { min: Point3::new(-2.0, y - 2.0, z - 2.0), max: Point3::new(2.0, y + 2.0, z + 2.0) }];
    let (y, z) = (12.0 * c + 28.0 * s, 12.0 * s - 28.0 * c);
    assert_eq!(fixed_hits(&world, tip, axis, None, &block(y, z + 5.0)), 1, "on the cutter at the turned pose");
    assert_eq!(fixed_hits(&world, tip, axis, None, &block(12.0, -28.0)), 0, "at the tip of the part frame");
}

/// #9702: the shipped mill-turn has its head inside the spindle C, so its
/// C states that it does not turn the part. With C at rest the path alone
/// gives no C line; the law takes it from the machine, and with no line it
/// fails closed on each fixed box, the machine's own table included.
#[test]
fn the_shipped_mill_turn_keeps_its_c_line_with_c_at_rest() {
    let world = crate::world::new_world();
    let mut h = History::default();
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    let cyl = crate::geometry::cylinder(12.0, 32.0, 32);
    let s = |p: Point3| Point3::new(p.x, p.y, p.z - 16.0);
    let bar = Mesh::from_facets(cyl.facets.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect());
    h.execute(&world, ImportModel::from_mesh("bar", bar));
    let params = OpParams::RotaryContour {
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(6.0),
        bottom_z: Height::fixed(-6.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        stated_axis: None,
        picks: Default::default(),
    };
    let op = CreateOperation::new(&world, "OP", name, SrcRef::Entity("bar".into()), params);
    h.execute(&world, op.expect("create"));
    let shipped = parse_mch(&mch("assets/machines/millturn.mch")).expect("millturn");
    let c = shipped.axes.iter().find(|a| a.rotary).expect("the C");
    assert_eq!((c.name.as_str(), c.turns_part), ("C", Some(false)), "the head is inside the C");
    crate::machine::set(&world, "millturn.mch", Some(&shipped));

    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let line = crate::fixture::fixed_rotary_axis_of(&world, &op).expect("the C line stays");
    assert!(line.dir[2].abs() > 0.999, "along Z: {:?}", line.dir);

    let down = (Point3::new(10.0, 0.0, 6.0), Point3::new(10.0, 0.0, -6.0));
    let hits = |fixed: &[FixtureBox]| fixed_hits(&world, down, [1.0, 0.0, 0.0], Some(0.0), fixed);
    let block = |x0: f64, x1: f64| [FixtureBox { min: Point3::new(x0, -10.0, -10.0), max: Point3::new(x1, 10.0, 10.0) }];
    assert_eq!(hits(&block(250.0, 270.0)), 0, "a block past the whole tool is clear");
    let table = crate::fixture::workholding_for(&world, None).1;
    assert_eq!(table.len(), 1, "the derived Machine/Table");
    assert_eq!(hits(&table), 0, "the machine's own table is clear");
    assert_eq!(hits(&block(40.0, 60.0)), 1, "a block on the tool is struck");
}


/// #9778: the post gate refuses a clamp that stands still when one rotary of an A/B pair does not
/// state what it turns. The post writes A0 B180 there. With no such clamp the gate judges on.
#[test]
fn a_clamp_under_a_half_stated_pair_is_refused_by_the_post_gate() {
    let (world, _h, _) = seam_world();
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let mut m = machine(Some("b_head"));
    let b = m.axes.iter_mut().find(|a| a.rotary && a.name == "B").expect("the B head");
    assert_eq!(b.turns_part.take(), Some(false));
    crate::machine::set(&world, "half_stated.mch", Some(&m));
    let mv = Move::new(MoveKind::Feed, Point3::new(20.0, 0.0, 10.0), Point3::new(20.0, 1.0, 10.0), Some(500.0)).with_axis([0.0, 0.0, -1.0]);
    let clamp = FixtureBox { min: Point3::new(-25.0, -5.0, -15.0), max: Point3::new(-15.0, 5.0, 20.0) };
    let said = |fixed: &[FixtureBox]| crate::fixture_struck::op_hits(&world, &op, &Toolpath::new(vec![mv]), &[], fixed, &[]);
    let why = said(&[clamp]).expect_err("not judged");
    assert!(why.contains("not for B"), "{why}");
    said(&[]).expect("nothing stands still");
}
