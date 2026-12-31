//! The fixture laws on a turn that the joints make on a side of their own (#9846, #9954).
//! Provenance: as the parent module.

use super::*;
use serde_json::{json, Value};

/// The travel of A leaves only A -90 B 180 (the pre-check of #9845): the tool goes round by +X. A cube on the
/// shank there is struck, and the stated way and the one at B 0 pass it 15 mm beside.
#[test]
fn a_chain_that_goes_to_a_minus_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-120.0, 30.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for (kind, b) in KINDS.into_iter().flat_map(|k| [0.0, 50.0, -50.0, 170.0].map(|b| (k, b))) {
        let path = swing(kind, &[[0.0, 0.0], [90.0, b]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?} B{b}: to A -90 B 180");
    }
    let path = swing(MoveKind::Feed, &[[0.0, 0.0], [90.0, 0.0]]);
    assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "to A 90 B 0");
}

/// A half turn with no pole in the path: the table goes through B -90, and the letters through B 90.
#[test]
fn a_half_turn_with_no_pole_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 0.0], [20.0, 180.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 20.0, -90.0), false, 3.0), vec![1], "{kind:?}");
    }
}

/// The table that stands at B 180 goes on to B 360 (finding 5086867166): out of the pole back to the upright
/// it passes B 234 and not B 126.
#[test]
fn a_turn_out_of_the_pole_from_b_180_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 180.0], [0.0, 0.0]]);
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 63.0, 234.0), false, 3.0), vec![2], "{kind:?}");
    }
}

/// Steel that stands still is read one time, at the joints (finding 5086867149): a clamp that the half turn
/// of the table to B -180 passes is not held for a turn to B 180.
#[test]
fn a_clamp_that_the_half_turn_passes_stays_clear() {
    let m = endless_b_table();
    // A 1 mm box of the grid of the finding, and one 5 mm nearer.
    let clamp = |x: f64| FixtureBox { min: Point3::new(x - 0.5, 14.5, 24.5), max: Point3::new(x + 0.5, 15.5, 25.5) };
    let half_turn = |kind| swing(kind, &[[0.0, 0.0], [90.0, 0.0], [20.0, 180.0]]);
    for kind in KINDS {
        assert_eq!(struck_by(&m, &half_turn(kind), clamp(-20.0), true, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
    assert_eq!(struck_by(&m, &half_turn(MoveKind::Feed), clamp(-15.0), true, 3.0), vec![2], "on the way");
}

/// The mirror of A -90 B 180: a travel with A 90 only, and A -90 stated (finding 5086764288).
#[test]
fn a_stated_a_minus_90_that_posts_a_90_b_180_is_read_on_that_way() {
    let open = a_table_with(Some("b_head"));
    let flips = crate::pole_swing::tests::with_travel(open.clone(), "A", (-30.0, 120.0));
    let steel = on_the_tool(15.0, 0.0, 90.0);
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [-90.0, 0.0]]);
        assert_eq!(struck_by(&flips, &path, steel, false, 3.0), vec![1], "{kind:?}: to A 90 B 180");
        assert_eq!(struck_by(&open, &path, steel, false, 3.0), Vec::<usize>::new(), "{kind:?}: to A -90 B 0");
    }
}

/// The table stands at the seam and turns on through the pole (finding 5086764275): from B 180 to B 60.
#[test]
fn a_turn_on_from_the_seam_is_read_on_the_side_of_the_table() {
    let m = endless_b_table();
    for kind in KINDS {
        let path = swing(kind, &[[20.0, 180.0], [90.0, 70.0], [35.0, 60.0]]);
        // Half way out of the pole the joints are A 62.5 B 120; the letters are at B 65. (The letters of move 1
        // pass near that box too: the stated way counts as before.)
        let hits = struck_by(&m, &path, on_the_tool(15.0, 62.5, 120.0), false, 3.0);
        assert!(hits.contains(&2), "{kind:?}: {hits:?}");
        assert_eq!(struck_by(&m, &path, on_the_tool(15.0, 62.5, 0.0), false, 3.0), Vec::<usize>::new(), "{kind:?}: off the way");
    }
}

/// The upright to a lean with an A and a B on a chain with A outside, no pole in it (row 4 of #9954).
#[test]
fn a_chain_with_a_outside_is_read_in_its_joints_with_no_pole() {
    let m = a_table_with(Some("b_head"));
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 0.0], [30.0, -150.0]]);
        let half = at_joints(&m, &path, 1, 0.5);
        let steel = around(along(path.moves[1].to, half, 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{kind:?}");
        let mirror = around(along(path.moves[1].to, [half[0], -half[1], half[2]], 15.0), 0.5);
        assert_eq!(struck_by(&m, &path, mirror, false, 3.0), Vec::<usize>::new(), "{kind:?}: the mirror image");
    }
}

fn along(tip: Point3, axis: [f64; 3], up: f64) -> Point3 {
    Point3::new(tip.x + up * axis[0], tip.y + up * axis[1], tip.z + up * axis[2])
}

fn around(c: Point3, half: f64) -> FixtureBox {
    FixtureBox { min: Point3::new(c.x - half, c.y - half, c.z - half), max: Point3::new(c.x + half, c.y + half, c.z + half) }
}

/// The tool axis at share `s` of move `at`, by the joints that the post writes for `path`.
fn at_joints(m: &Machine, path: &Toolpath, at: usize, s: f64) -> [f64; 3] {
    let mut track = crate::machine::tilt_chain::JointTrack::new(m);
    let solved = |mv: &Move| track.step(mv).or_else(|| track.step_upright(mv)).expect("posed").expect("solved").joints;
    let j: Vec<[f64; 3]> = path.moves.iter().map(solved).collect();
    track.axis_at([0, 1].map(|k| j[at - 1][k] + (j[at][k] - j[at - 1][k]) * s))
}

/// Random turns against the exact cylinder of the shank, on each kind of chain: a small box inside the tool at a
/// random share of a move is struck (#9954).
#[test]
fn no_random_strike_on_the_way_of_the_joints_is_missed() {
    let chain = a_table_with(Some("b_head"));
    let turned = |lo, hi| crate::pole_swing::tests::with_travel(chain.clone(), "A", (lo, hi));
    let limited = crate::pole_swing::tests::with_travel(endless_b_table(), "B", (-360.0, 360.0));
    let machines = [
        ("endless B table", endless_b_table()),
        ("limited B table", limited),
        ("A outside", chain.clone()),
        ("A -120 to 30", turned(-120.0, 30.0)),
        ("A -30 to 120", turned(-30.0, 120.0)),
    ];
    let mut seed = 9954_u64;
    let mut random = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as f64 / f64::from(1_u32 << 31)
    };
    for (name, m) in &machines {
        for case in 0..160_usize {
            let mut pose = || match (random() * 6.0) as u32 {
                0 => [90.0, random() * 360.0 - 180.0],
                1 => [-90.0, random() * 360.0 - 180.0],
                2 => [random() * 60.0, 180.0],
                3 => [0.0, 0.0],
                _ => [random() * 170.0 - 85.0, random() * 360.0 - 180.0],
            };
            let poses = [pose(), pose(), pose()];
            let path = swing(KINDS[case % 2], &poses);
            let (at, s) = (1 + case / 2 % 2, random());
            let axis = at_joints(m, &path, at, s);
            // Beside the axis, inside the radius of 3 mm: the box has a half diagonal of 0.35 mm.
            let across = [axis[1], -axis[0]];
            let long = across[0].hypot(across[1]).max(1e-9);
            let (up, out) = (4.0 + 13.0 * random(), 5.0 * random() - 2.5);
            let c = along(path.moves[at].to, axis, up);
            let steel = around(Point3::new(c.x + out * across[0] / long, c.y + out * across[1] / long, c.z), 0.2);
            let hits = struck_by(m, &path, steel, false, 3.0);
            assert!(hits.contains(&at), "{name}, case {case}: {poses:?}, move {at} at {s}, {up} up, {out} out: {hits:?}");
        }
    }
}

/// Steel that stands still is not read in the frame of the part where the table turns: a half turn of the table
/// takes the tool past this clamp there, and on the machine the tool stays clear of it.
#[test]
fn a_clamp_that_stands_still_is_read_at_the_table_and_not_in_the_part() {
    let m = endless_b_table();
    let path = swing(MoveKind::Rapid, &[[20.0, 0.0], [20.0, 180.0]]);
    for up in [12.0, 15.0, 18.0] {
        let steel = on_the_tool(up, 20.0, -30.0);
        assert_eq!(struck_by(&m, &path, steel, false, 3.0), vec![1], "{up}: it rides the part");
        assert_eq!(struck_by(&m, &path, steel, true, 3.0), Vec::<usize>::new(), "{up}: it stands still");
    }
}

/// The machine of #10157: an A and a B side by side under the Z column, both turning the table, and neither
/// naming the other as its parent. The shipped tilt-head file with its head moved under the Z column and its B
/// moved beside A. The machine states no nest: the pair is there, and the way of the chain is unknown.
fn side_by_side() -> Machine {
    let mut m: Value = serde_json::from_str(include_str!("../../../assets/machines/tilthead.mch")).expect("mch");
    let col = &mut m["kinematics"]["default"]["parts"][0]["parts"][1]["parts"]; // the parts of the Z column: [A]
    let head = col[0]["parts"][0]["parts"][0].take(); // the head of Z > A > B > head
    let mut b = col[0]["parts"][0].take(); // the B of Z > A > B
    b["parts"] = json!([]); // the head is gone: B turns the table
    let mut a = col[0].take(); // the A of Z, now without its B
    a["parts"] = json!([]); // no B under A: A turns the table
    // The row of the issue turns B to -175: both rotaries reach it.
    a["travel"] = json!({ "min": -360.0, "max": 360.0 });
    b["travel"] = json!({ "min": -360.0, "max": 360.0 });
    *col = json!([head, a, b]);
    crate::machine::parse_mch(&m.to_string()).expect("parses")
}

/// [`side_by_side`] with the nest stated (A rides on B, A outside): the same machine and the same row, as the
/// check reads it when the file says which rotary carries the other.
fn side_by_side_stated() -> Machine {
    let mut m = side_by_side();
    m.axes.iter_mut().find(|a| a.rotary && a.name == "A").expect("the A").parent = Some("B".to_owned());
    m
}

/// The moves of `path` that strike the steel, as the post gate reads them: `Ok` with the moves, or `Err` with
/// the reason the gate could not judge (#10157).
fn judged_by(m: &Machine, path: &Toolpath, steel: FixtureBox, holder: f64) -> Result<Vec<usize>, String> {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: holder, holder_len: 20.0 };
    let steel = [steel];
    let wh = Workholding { a_turn_short: false, turning: &steel, fixed: &[], axis: None, chain: None };
    let (hits, _) = swept_hits(&world, &op, path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), true)?;
    Ok(crate::fixture_struck::warned_moves(&hits))
}

/// The row of #10157 and the four rows of its review (#10204): a pair with no stated nest reads the joints
/// the program writes on both ways. The wall stands on the chain way at the middle of the letters' joints,
/// taken from the words of the program: the axis the chain with A outside reads there. The stated machine is
/// not the wall's source - for four of the five rows its solver takes the other solution (A 180 B -5 and
/// kin), and a wall taken from it hides the fault. Red before the repair on the four rows the old check
/// read on the re-solved way: it gave no finding (the BLOCKER of #10204).
#[test]
fn a_pair_with_no_stated_nest_is_read_on_both_ways() {
    let m = side_by_side();
    // The test machine states no nest: the pair is there, and the way is unknown.
    let chain = crate::machine::tilt_chain::of_machine(&m);
    let Some((a, b)) = &chain.pair else { panic!("the machine states the A and B pair") };
    assert_eq!(crate::machine::tilt_chain::tilt_nest(a, b), crate::machine::tilt_chain::TiltNest::Unstated, "the test machine states no nest");
    // The five rows of the review table: two poses, and the middle of the letters' joints where the wall
    // stands. The words of the program are the poses; the middle is their half.
    let rows = [
        ([[-85.0, 0.0], [0.0, -175.0]], [-42.5, -87.5], "A-85 B0 to A0 B-175"),
        ([[85.0, 0.0], [0.0, -175.0]], [42.5, -87.5], "A85 B0 to A0 B-175"),
        ([[85.0, 0.0], [0.0, 175.0]], [42.5, 87.5], "A85 B0 to A0 B175"),
        ([[60.0, 0.0], [0.0, 150.0]], [30.0, 75.0], "A60 B0 to A0 B150"),
        ([[0.0, 175.0], [85.0, 0.0]], [42.5, 87.5], "A0 B175 to A85 B0"),
    ];
    for kind in KINDS {
        for (poses, mid, name) in rows {
            let path = swing(kind, &poses);
            // The wall on the chain way at the middle of the letters: the axis the chain with A outside
            // reads there, from the words of the program.
            let axis = crate::cl::tilt_chain::chain_axis(mid);
            let wall = around(along(path.moves[1].to, axis, 15.0), 0.5);
            // The unstated pair: both ways are read, and the wall on the chain way is held.
            assert_eq!(judged_by(&m, &path, wall, 3.0), Ok(vec![1]), "{kind:?}: {name}");
        }
    }
}

/// The same pair with no wall near either way: the job posts as before (#10157). A machine with one rotary,
/// and a machine that states the nest, ask nothing new either.
#[test]
fn a_pair_with_no_stated_nest_with_no_wall_posts_as_before() {
    let m = side_by_side();
    let far = FixtureBox { min: Point3::new(400.0, 400.0, 400.0), max: Point3::new(401.0, 401.0, 401.0) };
    for kind in KINDS {
        let path = swing(kind, &[[-85.0, 0.0], [0.0, -175.0]]);
        // No wall near either way: clear on both, and the post goes as before.
        assert_eq!(judged_by(&m, &path, far, 3.0), Ok(Vec::<usize>::new()), "{kind:?}: the unstated pair");
        assert_eq!(struck_by(&m, &path, far, false, 3.0), Vec::<usize>::new(), "{kind:?}: as before");
        // A stated nest and a lone rotary ask nothing new.
        assert_eq!(struck_by(&side_by_side_stated(), &path, far, false, 3.0), Vec::<usize>::new(), "{kind:?}: stated nest");
        assert_eq!(struck_by(&a_table_with(None), &path, far, false, 3.0), Vec::<usize>::new(), "{kind:?}: lone A");
    }
}

/// The shipped machine files with two rotaries (row 3 of #10157): a row that says which of them state no
/// nest. Every shipped file that carries an A and a B pair states the nest of that pair; a new file with two
/// rotaries and no stated nest turns this row red, and names the file.
#[test]
fn the_shipped_two_rotary_machines_state_their_nest() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let mut two = 0_usize;
    let mut unstated: Vec<String> = vec![];
    for entry in std::fs::read_dir(&dir).expect("the machines directory") {
        let path = entry.expect("an entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("mch") {
            continue;
        }
        let name = path.file_name().expect("a file name").to_string_lossy().into_owned();
        let m = crate::machine::parse_mch(&std::fs::read_to_string(&path).expect("reads"))
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let chain = crate::machine::tilt_chain::of_machine(&m);
        let Some((a, b)) = &chain.pair else { continue };
        two += 1;
        if crate::machine::tilt_chain::tilt_nest(a, b) == crate::machine::tilt_chain::TiltNest::Unstated {
            unstated.push(name);
        }
    }
    assert!(two > 0, "no shipped machine states an A and B pair - the row is empty");
    assert!(unstated.is_empty(), "these shipped machines state no nest for their A and B pair: {unstated:?} - state the nest (the parent and the turnsPart of each rotary) in the file");
}
