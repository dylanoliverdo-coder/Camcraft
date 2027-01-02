//! Pins of the frame that a fixture is read in on the first turn (#9993).
//! Provenance: our own fixtures; edits of the shipped machine files.

use super::*;

const PIVOT: Point3 = Point3 { x: 1.0, y: 2.0, z: 3.0 };

fn machine(name: &str) -> Machine {
    let text = crate::posting::builtin_machine_text(name).expect("shipped");
    let file = tempfile::Builder::new().suffix(".mch").tempfile().expect("temp file");
    std::fs::write(file.path(), text).expect("write mch");
    let world = crate::world::new_world();
    let mut h = crate::commands::History::default();
    h.execute(&world, crate::commands::LoadMachine::from_file(&world, file.path()).expect("mount"));
    crate::machine::of_setup(&world, None).1.expect("mounted")
}

fn horizontal() -> Machine {
    machine("Horizontal 5-axis A/B (G550-style, MMS2)")
}

fn turn(joints: [f64; 2], a_outer: bool) -> FirstTurn {
    FirstTurn { to: Point3::new(0.0, 5.0, 5.0), from_z: 50.0, joints, a_outer }
}

fn rotary_mut<'m>(m: &'m mut Machine, letter: &str) -> &'m mut AxisLimits {
    m.axes.iter_mut().find(|a| a.rotary && a.name == letter).expect("the rotary")
}

/// The joints of the tables in each answer, the nearest to the part first.
fn joints(m: &Machine, t: &FirstTurn) -> Vec<Vec<usize>> {
    let read = frames(m, t, Some(PIVOT)).expect("readable");
    assert!(read.iter().flatten().all(|t| t.line.origin == PIVOT), "{read:?}");
    read.iter().map(|tables| tables.iter().map(|t| t.joint).collect()).collect()
}

fn with(turns: [Option<bool>; 2]) -> Machine {
    let mut m = horizontal();
    rotary_mut(&mut m, "A").turns_part = turns[0];
    rotary_mut(&mut m, "B").turns_part = turns[1];
    m
}

#[test]
fn each_rotary_that_turns_the_part_is_a_table() {
    let both = turn([30.0, 40.0], true);
    assert_eq!(joints(&with([Some(true); 2]), &both), [vec![0, 1]]);
    assert_eq!(joints(&with([Some(true); 2]), &turn([30.0, 40.0], false)), [vec![1, 0]]);
    assert_eq!(joints(&with([Some(false); 2]), &both), [Vec::<usize>::new()]);
    assert_eq!(joints(&with([Some(true), Some(false)]), &both), [vec![0]]);
    // A rotary that stands still needs no reading.
    assert_eq!(joints(&with([Some(true); 2]), &turn([0.0, 40.0], true)), [vec![1]]);
}

/// A job saved before #804 does not say what a rotary turns: each case that a
/// machine can be is read.
#[test]
fn a_rotary_that_states_nothing_is_read_as_each() {
    let both = turn([30.0, 40.0], true);
    // The table that A would carry under a B head, no head, or two heads.
    assert_eq!(joints(&with([None; 2]), &both), [vec![], vec![0], vec![0, 1]]);
    assert_eq!(joints(&with([None, Some(false)]), &both), [vec![], vec![0]]);
    assert_eq!(joints(&with([None, Some(true)]), &both), [vec![0, 1]]);
}

#[test]
fn a_table_that_cannot_be_read_is_refused_by_name() {
    let both = turn([30.0, 40.0], true);
    let why = |edit: fn(&mut Machine)| {
        let mut m = with([Some(true); 2]);
        edit(&mut m);
        frames(&m, &both, Some(PIVOT)).expect_err("refused")
    };
    assert!(why(|m| rotary_mut(m, "B").axis = Some([0.0, 0.7, 0.7])).contains("the line of B is not along +Y"));
    // A line that is stated the other way round is not read as this one.
    assert!(why(|m| rotary_mut(m, "A").axis = Some([-1.0, 0.0, 0.0])).contains("the line of A is not along +X"));
    assert!(why(|m| rotary_mut(m, "B").axis = Some([0.0, -1.0, 0.0])).contains("the line of B is not along +Y"));
    assert!(why(|m| rotary_mut(m, "A").offset = Some([0.0, 0.0, 40.0])).contains("the stated pivot or offset of A"));
    assert!(why(|m| m.axes.retain(|a| a.name != "B")).contains("has no rotary B"));
    // The part cannot stand on a table that a head carries.
    assert!(why(|m| rotary_mut(m, "A").turns_part = Some(false)).contains("the order of the rotaries"));
    // Under a head the line of the rotary is not used.
    let mut head = with([Some(false); 2]);
    rotary_mut(&mut head, "A").offset = Some([0.0, 0.0, 40.0]);
    assert_eq!(joints(&head, &both), [Vec::<usize>::new()]);
}

/// The shipped microARC on the right side states -X, and its post negates the
/// words: the pose gives the sense of its turn. A lone B along -Y has no post
/// that does so.
#[test]
fn a_lone_a_can_state_its_line_either_way() {
    for name in ["Tormach 770MX + microARC 4", "Tormach 770MX + microARC 4 (right side)"] {
        assert_eq!(joints(&machine(name), &turn([-135.0, 0.0], false)), [vec![0]], "{name}");
    }
    let mut lone = with([Some(true); 2]);
    lone.axes.retain(|a| a.name != "A");
    rotary_mut(&mut lone, "B").axis = Some([0.0, -1.0, 0.0]);
    let why = frames(&lone, &turn([0.0, 40.0], false), Some(PIVOT)).expect_err("refused");
    assert!(why.contains("the line of B is not along +Y"), "{why}");
}

/// The WCS origin does not stand in for a pivot that nobody stated, also where
/// a lone rotary does not say that it is a table: the gate has no other
/// refusal there. Under a head no pivot is used.
#[test]
fn a_table_with_no_stated_pivot_is_refused() {
    let both = turn([30.0, 40.0], true);
    let refused = |m: &Machine, t: &FirstTurn, what: &str| {
        let why = frames(m, t, None).expect_err(what);
        assert!(why.contains(swing_pivot::PIVOT_NOT_STATED) && why.contains("set_setup_wcs_from_pivot"), "{what}: {why}");
    };
    refused(&with([Some(true); 2]), &both, "two tables");
    refused(&with([None, Some(false)]), &both, "A states nothing, B is a head");
    refused(&with([None, Some(true)]), &both, "A states nothing, B is a table");
    let mut lone = with([None; 2]);
    lone.axes.retain(|a| a.name != "B");
    refused(&lone, &turn([30.0, 0.0], true), "a lone A that states nothing");
    assert_eq!(frames(&with([Some(false); 2]), &both, None).expect("a head").len(), 1);
}

/// #9702: an A/B pair that states nothing, as in a job saved before #804,
/// counts as a head. With a stated pivot it is read as a table too.
#[test]
fn an_old_pair_with_no_stated_pivot_counts_as_a_head() {
    let both = turn([30.0, 40.0], true);
    let read = frames(&with([None; 2]), &both, None).expect("readable");
    assert!(read.len() == 1 && read[0].is_empty(), "{read:?}");
    assert_eq!(joints(&with([None; 2]), &both).len(), 3);
}

/// A table that can wrap goes to B180 on two ways, and a head on one.
#[test]
fn a_table_that_wraps_is_read_on_the_other_way_too() {
    let mut m = with([Some(true); 2]);
    let ends = |m: &Machine, b: f64| rounds(m, &turn([0.0, b], true)).iter().map(|w| (w.turn.joints[1], w.other.is_some())).collect::<Vec<_>>();
    rotary_mut(&mut m, "B").rollover = Some(true);
    assert_eq!(ends(&m, 180.0), [(180.0, false), (-180.0, true)]);
    assert_eq!(ends(&m, 170.0), [(170.0, false)]);
    rotary_mut(&mut m, "B").rollover = Some(false);
    assert_eq!(ends(&m, 180.0), [(180.0, false)]);
    rotary_mut(&mut m, "B").rollover = Some(true);
    rotary_mut(&mut m, "B").turns_part = Some(false);
    assert_eq!(ends(&m, 180.0), [(180.0, false)]);
}

/// The posted way takes the holder to X+, the other way round to X-.
#[test]
fn a_clamp_on_the_other_way_round_is_struck_and_the_way_is_named() {
    use crate::verify::FixturePart::{Flute, Holder};
    let mut m = with([Some(true); 2]);
    let turn = FirstTurn { to: Point3::new(0.0, 5.0, -50.0), from_z: 100.0, joints: [0.0, 180.0], a_outer: true };
    let block = |name: &str, x: f64| Fixture {
        name: name.to_owned(),
        steel: FixtureBox { min: Point3::new(x - 10.0, -20.0, -20.0), max: Point3::new(x + 10.0, 20.0, 20.0) },
        fixed: false,
    };
    let stack = [(Flute, 0.0, 40.0, 3.0), (Holder, 40.0, 80.0, 20.0)].map(|(part, lo, hi, r)| SteelBand { part, lo, hi, r });
    let mut on = Fixtures { all: vec![block("left", -60.0)], meshes: Vec::new(), stack: stack.to_vec(), pad: 0.0, pivot: None };
    let read = |on: &Fixtures, m: &Machine| on.struck(m, &turn, &|_| vec![TurnWay::Stops(vec![[1.0; 3]])]).expect("readable");
    rotary_mut(&mut m, "B").rollover = Some(false);
    assert_eq!(read(&on, &m), Struck::default());
    rotary_mut(&mut m, "B").rollover = Some(true);
    let found = read(&on, &m);
    assert!(found.names == ["left"] && found.other_way.is_some(), "{found:?}");
    // The posted way strikes too: the text is about that one.
    on.all.push(block("right", 60.0));
    assert_eq!(read(&on, &m), Struck { names: vec!["left".into(), "right".into()], other_way: None });
}

/// #10108: many turns over a plate at 0.5 mm, with more places than are read. The
/// refusal names the rates to state, and none where all are stated.
#[test]
fn a_fixture_with_too_many_places_names_the_rates_to_state() {
    use crate::verify::FixturePart::{Flute, Holder};
    let mut m = with([Some(false); 2]);
    let turn = FirstTurn { to: Point3::new(0.0, 0.0, 50.0), from_z: 60.0, joints: [90.0, 36000.0], a_outer: false };
    let steel = FixtureBox { min: Point3::new(-200.0, -200.0, -60.0), max: Point3::new(200.0, 200.0, -33.0) };
    let stack = [(Flute, 0.0, 40.0, 3.0), (Holder, 40.0, 80.0, 20.0)].map(|(part, lo, hi, r)| SteelBand { part, lo, hi, r });
    let on = Fixtures { all: vec![Fixture { name: "plate".into(), steel, fixed: false }], meshes: Vec::new(), stack: stack.to_vec(), pad: 0.0, pivot: None };
    let why = |m: &Machine| on.struck(m, &turn, &|t| crate::verify::turn_ways([t.to.z - t.from_z, t.joints[0], t.joints[1]], [None; 3])).expect_err("too many places");
    let want = "plate: the machine states no rapid rate for Z and A and B, so each order of the axes is read, and the turn has too many places to read: state it in the machine file";
    assert_eq!(why(&m), want);
    for a in &mut m.axes {
        a.rapid = Some(1000.0);
    }
    assert_eq!(why(&m), "plate: the turn has too many places to read");
}

/// #10108: the refusal of the work tells of the other way round only where a
/// table can take it, and only where stating the rates is the step.
#[test]
fn the_other_way_round_is_told_only_where_a_table_can_take_it() {
    use super::super::rotary_first_words::why_work_unread;
    use crate::verify::Unread;
    let (mut m, t) = (with([Some(true); 2]), turn([60.0, 180.0], false));
    for (rollover, why, told) in [(None, Unread::TooManyPlaces, true), (Some(true), Unread::TooManyPlaces, true), (Some(false), Unread::TooManyPlaces, false), (None, Unread::NotKnown, false)] {
        rotary_mut(&mut m, "B").rollover = rollover;
        let said = why_work_unread(&m, &t, why);
        assert_eq!(said.contains("still not read on the other way round of table B"), told, "{rollover:?}: {said}");
        assert!(said.starts_with(&why_unread(&m, &t, why)), "{said}");
    }
}
