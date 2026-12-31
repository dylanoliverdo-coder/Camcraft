//! Pins of the least depth of a milled thread (#9122): a thread whose helix does not go below the top of its hole or boss is refused by name, and one a little deeper is cut.
//!
//! Provenance: our own checks of [`super::thread_depth_law`], read off the
//! moves of the ride.

use crate::cl::{ThreadHand, Toolpath};

use super::thread_mill::{thread_mill, ThreadParams};
use super::thread_tests::params;
use super::ThreadPasses;

/// The thread of `p`, `depth` deep under the top of its first feature.
fn at_depth(p: &ThreadParams, depth: f64) -> ThreadParams {
    let mut p = p.clone();
    p.holes[0].floor_z = p.holes[0].top_z - depth;
    p
}

/// The lowest end of the arcs about the first feature's axis: the helix
/// itself, without its lead arcs.
fn helix_low(p: &ThreadParams, path: &Toolpath) -> f64 {
    let c = p.holes[0].xy;
    path.moves
        .iter()
        .filter(|m| m.arc.is_some_and(|a| (a.center.x - c.x).hypot(a.center.y - c.y) < 1e-9))
        .filter(|m| (m.to.z - m.from.z).abs() > 1e-9)
        .map(|m| m.from.z.min(m.to.z))
        .fold(f64::INFINITY, f64::min)
}

/// The climb of the lead-in arc, read off a deep thread: its helix starts
/// that far above the floor.
fn climb(p: &ThreadParams) -> f64 {
    let deep = at_depth(p, 6.0);
    helix_low(&deep, &thread_mill(&deep).expect("a deep thread")) + 6.0
}

fn err_of(p: &ThreadParams, case: &str) -> String {
    format!("{:?}", thread_mill(p).expect_err(case))
}

#[test]
fn a_thread_with_no_turn_below_its_top_is_refused_from_both_sides_of_the_limit() {
    for external in [false, true] {
        for rows in [1, 4] {
            for starts in [1, 2, 4] {
                for hand in ThreadHand::ALL {
                    let base = params(rows, external, hand, true);
                    let base = ThreadParams {
                        passes: ThreadPasses { starts, ..base.passes },
                        // A long lead needs room over the top to run out.
                        clearance_z: 40.0,
                        // Four starts of the 1.5 mm pitch break the flank law beside this boss.
                        pitch: if external { 0.5 } else { base.pitch },
                        infeed: if external { 0.1 } else { base.infeed },
                        ..base
                    };
                    let case = format!("external {external} rows {rows} starts {starts} {hand:?}");
                    let rise = climb(&base);
                    if !external {
                        let quarter = f64::from(starts) * 1.5 / 4.0;
                        assert!((rise - quarter).abs() < 1e-5, "{case}: a quarter of the lead, not {rise}");
                    }
                    let what = if external { "below the top of the boss" } else { "below the top of the hole" };
                    for depth in [0.5 * rise, rise - 0.01, rise] {
                        let e = err_of(&at_depth(&base, depth), &case);
                        assert!(e.contains("no turn of it would be") && e.contains(what), "{case} depth {depth}: {e}");
                    }
                    let ok = at_depth(&base, rise + 0.002);
                    let low = helix_low(&ok, &thread_mill(&ok).expect(&case));
                    assert!(low < 0.0, "{case}: the helix starts below the top, not at {low}");
                }
            }
        }
    }
}

/// The job of the issue: pitch 1.25 in a 6.8 mm hole. The refusal states
/// the depth, the lead and the least depth, and that least depth is cut.
#[test]
fn the_refusal_states_a_depth_that_is_cut() {
    let mut base = params(1, false, ThreadHand::Right, true);
    base.pitch = 1.25;
    base.tool_diameter = 5.0;
    base.holes[0].radius = 3.4;
    for depth in [0.25, 0.31] {
        let e = err_of(&at_depth(&base, depth), "no turn in the hole");
        assert!(e.contains(&format!("is {depth:.3} mm deep")), "{e}");
        assert!(e.contains("1.250 mm lead"), "{e}");
        assert!(e.contains("a part of a turn needs at least 0.314 mm; one whole turn needs 1.563 mm"), "{e}");
    }
    let least = at_depth(&base, 0.314);
    let path = thread_mill(&least).expect("the stated depth");
    assert!(helix_low(&least, &path) < 0.0);
    // 0.0015 mm of a 1.25 mm lead: the path is cut, and it says how little that is.
    assert_eq!(path.notes, ["the thread at (10, 20) has less than 0.01 of one turn in its hole: one whole turn needs 1.563 mm of depth (read at the tool tip; the lowest tooth stands higher, so add its height over the tip)"]);
}

/// The note stands up to one whole turn and not past it, for holes and
/// bosses, each row count, start count and hand; the depth it states is
/// one that has the turn.
#[test]
fn a_thread_with_less_than_one_whole_turn_says_so() {
    for external in [false, true] {
        for rows in [1, 4] {
            for starts in [1, 2, 4] {
                for hand in ThreadHand::ALL {
                    let base = params(rows, external, hand, true);
                    let base = ThreadParams {
                        passes: ThreadPasses { starts, ..base.passes },
                        clearance_z: 40.0,
                        pitch: if external { 0.5 } else { base.pitch },
                        infeed: if external { 0.1 } else { base.infeed },
                        ..base
                    };
                    let case = format!("external {external} rows {rows} starts {starts} {hand:?}");
                    let (rise, lead) = (climb(&base), base.lead());
                    let notes = |depth: f64| thread_mill(&at_depth(&base, depth)).expect(&case).notes;
                    let half = notes(rise + 0.505 * lead);
                    let what = if external { "has 0.50 of one turn in its boss" } else { "has 0.50 of one turn in its hole" };
                    assert!(half.len() == 1 && half[0].contains(what), "{case}: {half:?}");
                    let stated: f64 = half[0].split("one whole turn needs ").nth(1).and_then(|t| t.split(' ').next()).and_then(|t| t.parse().ok()).expect(&case);
                    assert!((stated - rise - lead).abs() < 0.0011, "{case}: {stated}");
                    assert!(notes(stated - 0.002).len() == 1, "{case}: short of a turn");
                    assert!(notes(stated).is_empty(), "{case}: the stated depth has the turn");
                }
            }
        }
    }
}

/// On a through hole the turns count in the plate alone, not in the
/// break-through; a plate thinner than the lead gets no depth to reach.
#[test]
fn a_thin_through_hole_states_the_part_of_a_turn_in_the_plate() {
    let mut plate = at_depth(&params(1, false, ThreadHand::Right, true), 0.3);
    plate.holes[0].through = true;
    let path = thread_mill(&plate).expect("one pitch of break-through");
    let says = |path: &Toolpath, text: &str| assert!(path.notes.len() == 1 && path.notes[0].starts_with(text), "{:?}", path.notes);
    says(&path, "the thread at (10, 20) has 0.20 of one turn in its hole: the hole is thinner than the 1.500 mm lead (");
    // A plate of one lead with no break-through loses the climb of the lead-in.
    let mut bare = at_depth(&plate, 1.5);
    bare.through_run = Some(0.0);
    let path = thread_mill(&bare).expect("three quarters of a turn");
    says(&path, "the thread at (10, 20) has 0.75 of one turn in its hole: one whole turn needs 1.875 mm of depth with its break-through (");
    bare.through_run = None;
    assert!(thread_mill(&bare).expect("the default break-through").notes.is_empty());
}

/// One note stands for the operation: it names the shortest thread and
/// counts the others.
#[test]
fn the_note_names_the_shortest_thread_of_a_list() {
    let mut p = at_depth(&params(1, false, ThreadHand::Right, true), 6.0);
    for (dx, depth) in [(30.0, 1.0), (60.0, 0.7)] {
        let mut x = p.holes[0];
        x.xy.x += dx;
        x.floor_z = x.top_z - depth;
        p.holes.push(x);
    }
    let notes = thread_mill(&p).expect("three threads").notes;
    assert!(notes.len() == 1 && notes[0].starts_with("the thread at (70, 20) has 0.21 of one turn"), "{notes:?}");
    assert!(notes[0].contains("2 threads here have less than one turn"), "{notes:?}");
}

/// The break-through of a through hole is part of the depth: a thin plate
/// is threaded with it, and refused where the operation sets it to zero.
#[test]
fn a_thin_through_hole_is_judged_with_its_break_through() {
    let mut plate = at_depth(&params(1, false, ThreadHand::Right, true), 0.3);
    plate.holes[0].through = true;
    let path = thread_mill(&plate).expect("one pitch of break-through");
    assert!(helix_low(&plate, &path) < -0.3, "the helix starts under the plate");
    plate.through_run = Some(0.0);
    let e = err_of(&plate, "no break-through");
    assert!(e.contains("is 0.300 mm deep with its break-through"), "{e}");
    assert!(!e.contains("one whole turn"), "no depth gives this plate a whole turn: {e}");
}

/// Each feature is judged: one shallow hole behind a deep one refuses the
/// operation, and the refusal names that hole.
#[test]
fn one_shallow_hole_in_a_list_is_named() {
    let mut p = params(4, false, ThreadHand::Right, true);
    let mut shallow = p.holes[0];
    shallow.xy.x += 30.0;
    shallow.floor_z = -0.2;
    p.holes.push(shallow);
    let e = err_of(&p, "the second hole");
    assert!(e.contains("the thread at (40, 20) is 0.200 mm deep"), "{e}");
}
