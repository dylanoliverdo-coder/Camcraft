//! #9057: an outside 2D Contour that stays down between levels (level link
//! Keep down) beside a "Do not touch" box lower than the first level. From
//! the second level the box takes the room of the lead-out, which then runs
//! on a new line: it cut both levels at once, 8 mm at a stepdown of 4 mm,
//! and no note named it.
//!
//! Gate map (#9057): covers camcraft_motion::machining2d
//! (contour_avoid_stay, contour_avoid_emit).
//! Provenance: the inputs of issue #9057, our own test; no vendor material.

use super::*;

/// The issue's boss: 20 mm square, an arc lead of 5 mm, no plunge height.
fn boss(entry: Entry3D, level: Link) -> ContourParams {
    let mut p = params(entry, Lead::Arc { radius: 5.0 }, level);
    p.side = Side::Outside;
    p.links.approach.plunge_height = 0.0;
    p
}

fn cut(p: &ContourParams, x: f64, y: f64) -> Toolpath {
    contour_avoid(&square(10.0), p, &item(x, y, -5.0)).expect("a path beside the box")
}

/// 11 places in the row of the issue, 1 mm apart, and a grid of 4 mm over
/// the boss and the leads around it.
fn around() -> impl Iterator<Item = (f64, f64)> {
    let row = (0..11).map(|k| (-1.0 + f64::from(k), -21.0));
    row.chain((0..121).map(|k| (-22.0 + 4.0 * f64::from(k / 11), -22.0 + 4.0 * f64::from(k % 11))))
}

#[test]
fn the_lead_out_of_a_level_that_stays_down_cuts_one_stepdown() {
    for entry in ENTRIES {
        for level in [Link::KeepDown, Link::Clearance, Link::Retract] {
            let t = cut(&boss(entry, level), 5.0, -21.0);
            assert_safe(&t, STEP, &format!("{entry:?}, {level:?}"));
            assert!(
                t.notes.iter().any(|n| n.contains("its start is cut one stepdown at a time")),
                "{entry:?}, {level:?}: the extra pass is named: {:?}",
                t.notes
            );
        }
    }
}

/// The issue's second row: the lead-out on the new line is 5.7 mm long.
#[test]
fn a_long_lead_out_on_a_new_line_cuts_one_stepdown() {
    let mut p = boss(Entry3D::Ramp, Link::KeepDown);
    (p.lead, p.bottom_z) = (Lead::Arc { radius: 8.0 }, -10.0);
    p.links.approach.overlap = 3.0;
    assert_safe(&cut(&p, -3.124, -20.694), STEP, "Arc 8 mm, overlap 3 mm");
}

/// The issue's conventional row.
#[test]
fn a_conventional_lead_out_on_a_new_line_cuts_one_stepdown() {
    let mut p = boss(Entry3D::Ramp, Link::KeepDown);
    p.climb = false;
    p.links.approach.plunge_height = 1.0;
    assert_safe(&cut(&p, 16.170, -20.252), STEP, "conventional");
}

#[test]
fn a_box_at_any_place_never_makes_a_kept_down_level_cut_two_stepdowns() {
    let cases = ENTRIES.map(|entry| [(entry, true), (entry, false)]).concat();
    std::thread::scope(|s| {
        let runs: Vec<_> = cases
            .into_iter()
            .map(|(entry, climb)| {
                let sweep = move || -> Vec<String> {
                    let p = ContourParams { climb, ..boss(entry, Link::KeepDown) };
                    let run = |(x, y)| fault(&cut(&p, x, y), STEP).map(|why| format!("({x}, {y}): {why}"));
                    around().filter_map(run).collect()
                };
                (entry, climb, s.spawn(sweep))
            })
            .collect();
        for (entry, climb, run) in runs {
            let bad = run.join().expect("the sweep ran");
            assert!(bad.is_empty(), "{entry:?}, climb {climb}: {} places\n{}", bad.len(), bad.join("\n"));
        }
    });
}

/// A box that leaves each level's lead-out on one line changes nothing: the
/// tool still stays down, with no retract between the levels.
#[test]
fn a_level_whose_lead_out_keeps_its_line_still_stays_down() {
    for entry in ENTRIES {
        let p = boss(entry, Link::KeepDown);
        let free = contour(&square(10.0), &p).expect("no item");
        let far = cut(&p, 30.0, 30.0);
        let rapids = |t: &Toolpath| t.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
        assert_safe(&far, STEP, &format!("{entry:?}, far box"));
        assert_eq!(rapids(&far), rapids(&free), "{entry:?}: no new lift: {:?}", far.notes);
    }
}
