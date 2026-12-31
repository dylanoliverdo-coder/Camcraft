//! #9833: steel that stands still on a machine with one rotary only, by the
//! post gate's own law (`fixture_struck::op_hits`).
//! Provenance: the shipped 4-axis machine files and our own variants of them.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::commands::{AddTool, CreateOperation, CreateSetup, History, SetSetupWcsFromPivot, SetStock};
use crate::fixture::FixtureBox;
use crate::machine::parse_mch;
use crate::operation::{Height, SrcRef};

/// The WCS origin from the pivot, off the line in Y and in Z.
const FROM_PIVOT: [f64; 3] = [5.0, 3.0, 10.0];
/// The tip of the one move, in the frame of the part.
const TIP: [f64; 3] = [20.0, -25.0, 4.0];
/// microARC: A along -X. LinuxCNC 4-axis: A along +X.
const TABLES: [&str; 2] = ["tormach-770mx-microarc4-right", "linuxcnc-4axis"];

fn shipped(name: &str) -> Machine {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines").join(format!("{name}.mch"));
    parse_mch(&std::fs::read_to_string(&p).expect("shipped machine")).expect("parses")
}

/// `m` with its one rotary changed.
fn with(mut m: Machine, change: impl Fn(&mut AxisLimits)) -> Machine {
    let mut rotaries: Vec<_> = m.axes.iter_mut().filter(|a| a.rotary).collect();
    assert_eq!(rotaries.len(), 1, "one rotary");
    change(rotaries[0]);
    m
}

/// A face op `OP` on `m`. `from_pivot` None: the setup states no pivot.
fn job(m: &Machine, from_pivot: impl Into<Option<[f64; 3]>>) -> (World, Operation) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let stock = crate::stock::StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").expect("catalog mill");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("setup"));
    if let Some(v) = from_pivot.into() {
        h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some(v)).expect("pivot"));
    }
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "OP", name, SrcRef::Stock, face).expect("op"));
    machine::set(&world, "lone.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    (world, op)
}

/// The tool axis of a table at `a` degrees about +X.
fn lean(a: f64) -> [f64; 3] {
    let a = a.to_radians();
    [0.0, -a.sin(), a.cos()]
}

fn moves(axis: [f64; 3]) -> Toolpath {
    let at = |dx: f64| Point3::new(TIP[0] + dx, TIP[1], TIP[2]);
    Toolpath::new(vec![Move::new(MoveKind::Feed, at(0.0), at(1.0), Some(500.0)).with_axis(axis)])
}

/// A 4 mm block on the cutter, where the table at `a` degrees puts it.
fn block_at(a: f64, from_pivot: [f64; 3]) -> FixtureBox {
    let (s, c) = a.to_radians().sin_cos();
    let (y, z) = (TIP[1] + from_pivot[1], TIP[2] + from_pivot[2]);
    around(TIP[0], y * c + z * s - from_pivot[1], z * c - y * s - from_pivot[2] + 5.0)
}

/// A 4 mm block on the cutter at A90 as the frame of the part has it.
fn block_in_part() -> FixtureBox {
    around(TIP[0], TIP[1] - 5.0, TIP[2])
}

fn around(x: f64, y: f64, z: f64) -> FixtureBox {
    FixtureBox { min: Point3::new(x - 2.0, y - 2.0, z - 2.0), max: Point3::new(x + 2.0, y + 2.0, z + 2.0) }
}

fn far() -> FixtureBox {
    around(TIP[0] + 400.0, 0.0, 0.0)
}

type Said = Result<usize, String>;

fn said((world, op): &(World, Operation), axis: [f64; 3], turning: &[FixtureBox], fixed: &[FixtureBox]) -> Said {
    crate::fixture_struck::op_hits(world, op, &moves(axis), turning, fixed, &[]).map(|w| w.len())
}

fn fixed_at_a90(m: &Machine, clamp: FixtureBox) -> Said {
    said(&job(m, FROM_PIVOT), lean(90.0), &[], &[clamp])
}

fn refused(said: Said, words: &[&str]) {
    let why = said.expect_err("not judged");
    for w in ["a fixture that stands still is not judged"].iter().chain(words) {
        assert!(why.contains(w), "{w}: {why}");
    }
}

#[test]
fn a_clamp_is_judged_where_the_lone_table_turns_the_part() {
    for name in TABLES {
        let m = shipped(name);
        assert_eq!(fixed_at_a90(&m, block_at(90.0, FROM_PIVOT)), Ok(1), "{name}: on the cutter at A90");
        assert_eq!(fixed_at_a90(&m, block_in_part()), Ok(0), "{name}: only the frame of the part reaches it");
        assert_eq!(fixed_at_a90(&m, far()), Ok(0), "{name}: clear");
    }
}

#[test]
fn a_lone_b_table_is_read_about_its_own_line() {
    let m = with(shipped(TABLES[1]), |a| (a.name, a.axis) = ("B".into(), Some([0.0, 1.0, 0.0])));
    // At B90 the tool lies along +X, and the turn upright takes (x, z) to (-z, x).
    let (x, z) = (TIP[0] + FROM_PIVOT[0], TIP[2] + FROM_PIVOT[2]);
    let struck = around(-z - FROM_PIVOT[0], TIP[1], x - FROM_PIVOT[2] + 5.0);
    let job = job(&m, FROM_PIVOT);
    assert_eq!(said(&job, [1.0, 0.0, 0.0], &[], &[struck]), Ok(1));
    assert_eq!(said(&job, [1.0, 0.0, 0.0], &[], &[around(TIP[0] + 5.0, TIP[1], TIP[2])]), Ok(0));
}

/// The letters of a tool under the horizontal can read A45 B180. The table
/// stands at A135.
#[test]
fn a_tool_under_the_horizontal_is_read_at_a135_not_at_a45() {
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        assert_eq!(said(&job, lean(135.0), &[], &[block_at(135.0, FROM_PIVOT)]), Ok(1), "{name}: A135");
        assert_eq!(said(&job, lean(135.0), &[], &[block_at(45.0, FROM_PIVOT)]), Ok(0), "{name}: A45");
    }
}

/// The other sense of the turn: at A-35 the clamp of A35 is clear.
#[test]
fn a_negative_angle_turns_the_table_the_other_way() {
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        assert_eq!(said(&job, lean(-35.0), &[], &[block_at(-35.0, FROM_PIVOT)]), Ok(1), "{name}: A-35");
        assert_eq!(said(&job, lean(-35.0), &[], &[block_at(35.0, FROM_PIVOT)]), Ok(0), "{name}: A35");
    }
}

#[test]
fn the_stated_pivot_is_the_centre_of_the_turn() {
    let on_line = job(&shipped(TABLES[1]), [0.0; 3]);
    assert_eq!(said(&on_line, lean(90.0), &[], &[block_at(90.0, [0.0; 3])]), Ok(1), "the origin on the line");
    assert_eq!(said(&on_line, lean(90.0), &[], &[block_at(90.0, FROM_PIVOT)]), Ok(0), "the clamp of the other pivot");
}

#[test]
fn a_pose_off_the_plane_of_the_table_is_refused_by_name() {
    let side = [0.5, 0.0, 0.75_f64.sqrt()];
    for name in TABLES {
        let job = job(&shipped(name), FROM_PIVOT);
        refused(said(&job, side, &[], &[far()]), &["no turn about its line stands the tool of move 0 upright"]);
        assert_eq!(said(&job, side, &[far()], &[]), Ok(0), "{name}: nothing stands still");
    }
}

#[test]
fn a_clamp_that_turns_with_the_part_stays_in_the_frame_of_the_part() {
    let job = job(&shipped(TABLES[1]), FROM_PIVOT);
    assert_eq!(said(&job, lean(90.0), &[block_in_part()], &[]), Ok(1));
    assert_eq!(said(&job, lean(90.0), &[block_at(90.0, FROM_PIVOT)], &[]), Ok(0));
}

#[test]
fn a_head_that_tilts_keeps_the_frame_of_the_part() {
    let m = with(shipped(TABLES[1]), |a| a.turns_part = Some(false));
    assert_eq!(fixed_at_a90(&m, block_in_part()), Ok(1));
    assert_eq!(fixed_at_a90(&m, block_at(90.0, FROM_PIVOT)), Ok(0));
}

/// A job saved before #804: judged only where the two cases agree.
#[test]
fn a_rotary_that_does_not_state_what_it_turns_is_refused_unless_both_cases_agree() {
    let m = with(shipped(TABLES[1]), |a| a.turns_part = None);
    let words = ["does not state whether its rotary A turns the part or tilts the head", "load the machine again"];
    refused(fixed_at_a90(&m, block_at(90.0, FROM_PIVOT)), &words);
    refused(fixed_at_a90(&m, block_in_part()), &words);
    assert_eq!(fixed_at_a90(&m, far()), Ok(0), "clear in both cases");
    let both = said(&job(&m, FROM_PIVOT), lean(90.0), &[], &[block_in_part(), block_at(90.0, FROM_PIVOT)]);
    assert_eq!(both, Ok(1), "struck in both cases: the strike is reported");
    // With no line that can be read, no clear reading as a table exists.
    let no_line = with(m, |a| a.pivot = Some([0.0, 1.0, 0.0]));
    refused(fixed_at_a90(&no_line, far()), &words);
}

/// The pivot is not stated either (a job saved before #5455): the reading as
/// a table would turn about the WCS origin, and would find this clamp clear.
#[test]
fn a_rotary_that_states_nothing_in_a_setup_with_no_pivot_is_refused() {
    let m = with(shipped(TABLES[1]), |a| a.turns_part = None);
    let unstated = job(&m, None::<[f64; 3]>);
    let words = ["does not state its WCS origin from the rotary pivot", "load the machine again", "set_setup_wcs_from_pivot"];
    for clamp in [block_at(90.0, FROM_PIVOT), far()] {
        refused(said(&unstated, lean(90.0), &[], &[clamp]), &words);
    }
    assert_eq!(said(&unstated, [0.0, 0.0, 1.0], &[], &[far()]), Ok(0), "an upright path has one reading");
    assert_eq!(said(&job(&m, [0.0; 3]), lean(90.0), &[], &[far()]), Ok(0), "a stated zero is a statement");
}

#[test]
fn a_table_line_that_cannot_be_read_is_refused_by_name() {
    let of = |change: &dyn Fn(&mut AxisLimits)| fixed_at_a90(&with(shipped(TABLES[1]), change), far());
    refused(of(&|a| a.axis = Some([0.0, 0.0, 1.0])), &["its line is vertical"]);
    refused(of(&|a| a.axis = Some([0.0, 0.6, 0.8])), &["neither level nor vertical"]);
    refused(of(&|a| a.pivot = Some([0.0, 0.0, 2.0])), &["off the WCS origin"]);
    refused(of(&|a| (a.name, a.axis) = ("W".into(), None)), &["states no axis"]);
}

/// The generation, the report and the gate take the line of one function.
#[test]
fn the_line_goes_to_each_reader_and_the_report_names_what_it_cannot_measure() {
    let stated = shipped(TABLES[1]);
    let path = moves(lean(90.0));
    let (world, op) = job(&stated, FROM_PIVOT);
    let line = crate::fixture::fixed_rotary_axis_of(&world, &op).expect("the line of the table");
    let at = [line.origin.x, line.origin.y, line.origin.z];
    assert_eq!(at, FROM_PIVOT.map(|v| -v), "through the pivot");
    assert_eq!(not_measured(&world, &op, &path), None);

    let (world, op) = job(&with(stated, |a| a.turns_part = None), FROM_PIVOT);
    assert!(crate::fixture::fixed_rotary_axis_of(&world, &op).is_none(), "not stated: no line");
    let why = not_measured(&world, &op, &path).expect("not computed");
    assert!(why.contains("is not computed") && why.contains("load the machine again"), "{why}");
    assert_eq!(not_measured(&world, &op, &moves([0.0, 0.0, 1.0])), None, "an upright path has one reading");
}

/// The post refuses a table with no stated pivot; the report gives no
/// distance about the WCS origin.
#[test]
fn the_report_gives_no_distance_about_a_pivot_that_is_not_stated() {
    let path = moves(lean(90.0));
    for turns_part in [Some(true), None] {
        let m = with(shipped(TABLES[1]), |a| a.turns_part = turns_part);
        let (world, op) = job(&m, None::<[f64; 3]>);
        let why = not_measured(&world, &op, &path).expect("not computed");
        assert!(why.contains("is not computed") && why.contains("set_setup_wcs_from_pivot"), "{turns_part:?}: {why}");
    }
}
