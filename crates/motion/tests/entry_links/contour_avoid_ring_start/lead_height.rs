//! #8953: a vertical lead-in height of one stepdown or more turned the extra
//! pass of #8529 off on the bore side. The check read the stock under the
//! lead-in from that height, but the bore side's entry goes down to the
//! level and cuts the lead-in there. A Ramp entry then went down in rapid
//! 3 mm into stock, and each other entry fed two stepdowns deep. On the
//! wall side only the plunge stops at the height: a Ramp or a Helix on the
//! last level had the same rapid.
//!
//! Provenance: the input of issue #8953, our own test; no vendor material.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};

use super::{ENTRIES, STEP, assert_safe, deepest, fault, issue_item, item, params, places, square};

const ARC_2: Lead = Lead::Arc { radius: 2.0 };
const ARC_5: Lead = Lead::Arc { radius: 5.0 };
/// The overlap and the lead-out (`None`: as the lead-in) of the issue's table.
const ENDS: [(f64, Option<Lead>); 3] = [(0.0, Some(Lead::None)), (3.0, None), (3.0, Some(Lead::None))];

fn high(entry: Entry3D, lead: Lead, height: f64, (overlap, lead_out): (f64, Option<Lead>)) -> ContourParams {
    let mut p = params(entry, lead, Link::Clearance);
    p.links.approach.lead_height = height;
    p.links.approach.overlap = overlap;
    p.links.approach.lead_out = lead_out;
    p
}

/// One stepdown, or what the bore-side arc cuts with no item (0.2 mm over).
fn limit(p: &ContourParams) -> f64 {
    if p.entry != Entry3D::Arc {
        return STEP;
    }
    STEP.max(deepest(&contour(&square(20.0), p).expect("no item"))[0].0)
}

#[test]
fn a_lead_in_height_of_a_stepdown_or_more_keeps_the_extra_pass() {
    for entry in ENTRIES {
        for height in [0.0, 3.9, 4.0, 5.0, 9.0] {
            for ends in ENDS {
                let p = high(entry, ARC_2, height, ends);
                let t = contour_avoid(&square(20.0), &p, &issue_item()).expect("the input of issue #8953");
                let what = format!("{entry:?}, height {height}, {ends:?}");
                assert_safe(&t, limit(&p), &what);
                let stepped = t.notes.iter().any(|n| n.contains("the ring at Z -8.000 starts at"));
                assert!(stepped, "{what}: the note names the level: {:?}", t.notes);
            }
        }
    }
}

/// A ring that keeps its start on each level gets no extra pass from the
/// height, with no item in its way.
#[test]
fn a_lead_in_height_adds_no_pass_where_the_ring_keeps_its_start() {
    for entry in ENTRIES {
        for height in [2.0, 4.0, 5.0] {
            let p = high(entry, ARC_2, height, ENDS[1]);
            let t = contour_avoid(&square(20.0), &p, &item(-8.0, -13.0, 20.0)).expect("a tall item");
            let what = format!("{entry:?}, height {height}");
            assert_safe(&t, limit(&p), &what);
            assert!(!t.notes.iter().any(|n| n.contains("one stepdown at a time")), "{what}: {:?}", t.notes);
        }
    }
}

/// The wall side: a lead-in height adds no fault to a place that has none
/// without it. A boss of 20 mm keeps the ring and its leads on the grid.
#[test]
fn an_outside_ring_with_a_lead_in_height_gets_no_fault_from_it() {
    let run = |entry, lead, ends| {
        let at = |height: f64, (x, y): (f64, f64)| {
            let mut p = high(entry, lead, height, ends);
            p.side = Side::Outside;
            contour_avoid(&square(10.0), &p, &item(x, y, -5.0)).ok().map(|t| fault(&t, STEP))
        };
        let clean: Vec<_> = places().filter(|&q| at(0.0, q) == Some(None)).collect();
        let fault_at = |&q: &(f64, f64)| at(STEP, q).unwrap_or(Some("refused".into())).map(|why| (q, why));
        (clean.len(), clean.iter().filter_map(fault_at).collect::<Vec<_>>())
    };
    std::thread::scope(|s| {
        let mut runs = Vec::new();
        for entry in ENTRIES {
            for lead in [ARC_2, ARC_5] {
                for ends in ENDS {
                    runs.push((entry, lead, ends, s.spawn(move || run(entry, lead, ends))));
                }
            }
        }
        for (entry, lead, ends, run) in runs {
            let (clean, bad) = run.join().expect("the sweep ran");
            assert!(clean > 100, "{entry:?}, {lead:?}, {ends:?}: only {clean} places to judge");
            assert!(bad.is_empty(), "{entry:?}, {lead:?}, {ends:?}: {bad:?}");
        }
    });
}

/// The wall side's plunge stops at the height, but its lead-in goes down
/// from there to the level: its end cut 7.4 mm where the check read the
/// lead-in at the height alone. The rows are from the pre-read of PR #9015.
#[test]
fn an_outside_plunge_cuts_one_stepdown_at_the_end_of_its_sloped_lead_in() {
    for (radius, x, y) in [(8.0, 13.4, -19.6), (5.0, 7.9, -20.7)] {
        for height in [3.9, 4.0, 5.0, 9.0] {
            let mut p = high(Entry3D::Plunge, Lead::Arc { radius }, height, ENDS[0]);
            p.side = Side::Outside;
            let t = contour_avoid(&square(10.0), &p, &item(x, y, -5.0)).expect("the wall side");
            assert_safe(&t, STEP, &format!("arc {radius}, height {height}"));
        }
    }
}

/// A sloped lead-in on the line of the level above is one stepdown lower all
/// along: the wall side's plunge gets an extra pass only where it has one
/// with no lead-in height also.
#[test]
fn an_outside_plunge_gets_no_extra_pass_from_its_lead_in_height() {
    let run = |lead| {
        let stepped = |height, (x, y)| {
            let mut p = high(Entry3D::Plunge, lead, height, ENDS[0]);
            p.side = Side::Outside;
            let t = contour_avoid(&square(10.0), &p, &item(x, y, -5.0)).expect("the wall side");
            t.notes.iter().any(|n| n.contains("one stepdown at a time"))
        };
        let more: Vec<_> = places().filter(|&q| stepped(STEP, q) != stepped(0.0, q)).collect();
        assert!(more.is_empty(), "{lead:?}: the height alone changes the passes at {more:?}");
    };
    std::thread::scope(|s| {
        for lead in [ARC_5, Lead::Arc { radius: 8.0 }, Lead::Linear { length: 5.0 }, Lead::Perpendicular { length: 5.0 }] {
            s.spawn(move || run(lead));
        }
    });
}

/// A place can be refused by name, but only where it is refused with no
/// lead-in height also.
#[test]
fn an_item_anywhere_with_a_lead_in_height_leaves_each_entry_within_one_stepdown() {
    let run = |entry, lead, ends| {
        let (p, flat) = (high(entry, lead, STEP, ends), high(entry, lead, 0.0, ends));
        let most = limit(&p);
        let mut paths = 0;
        let bad = |(x, y)| {
            let why = match contour_avoid(&square(20.0), &p, &item(x, y, -5.0)) {
                Ok(t) => {
                    paths += 1;
                    fault(&t, most)
                }
                Err(e) if !e.to_string().contains("entry refused") => Some(format!("no named refusal: {e}")),
                Err(e) => contour_avoid(&square(20.0), &flat, &item(x, y, -5.0)).is_ok().then(|| format!("only the height is refused: {e}")),
            };
            why.map(|why| format!("({x}, {y}): {why}"))
        };
        let bad: Vec<_> = places().filter_map(bad).collect();
        (paths, bad)
    };
    std::thread::scope(|s| {
        let mut runs = Vec::new();
        for entry in ENTRIES {
            for (lead, ends) in [(ARC_5, ENDS[0]), (ARC_5, ENDS[1]), (ARC_2, ENDS[2])] {
                runs.push((entry, lead, ends, s.spawn(move || run(entry, lead, ends))));
            }
        }
        for (entry, lead, ends, run) in runs {
            let (paths, bad) = run.join().expect("the sweep ran");
            assert!(bad.is_empty(), "{entry:?}, {lead:?}, {ends:?}: {} faults: {bad:?}", bad.len());
            assert!(paths > 100, "{entry:?}, {lead:?}, {ends:?}: only {paths} places gave a path");
        }
    });
}
