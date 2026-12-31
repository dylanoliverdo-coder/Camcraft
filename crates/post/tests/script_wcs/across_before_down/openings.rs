//! #9963, the rows of the two pre-reads of #10014: how a section can open
//! after a change of the work offset. An operator stop, a control mode that is
//! on at the `G43` block, a first move with no stated start, a tilted section,
//! a rotated offset, a third part, and a probe first.
//!
//! Provenance: our synthetic CL streams; the frames are RS-274 / ISO 6983. That
//! no length offset is written under AI contour control is the rule that
//! `fanuc_aicc_tcpm.rs` pins (#3321).
//!
//! Gate map (#9963): covers assets/posts/*.cps (each mill post with a machine
//! lift), assets/machines/tilthead.mch, camcraft_post::post::engine.

use super::*;
use camcraft_post::cl::ArcPlane;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::MoveRec;
use camcraft_post::post::machine;
use camcraft_post::post::probe_rec::{GuardRec, TouchRec};

const FANUC_KIND: [&str; 2] = ["fanuc", "doosan-dnm"];
pub(super) const DATUMS: [f64; 3] = [-20.0, 0.0, 20.0];

fn cps(stem: &str) -> String {
    read(&format!("assets/posts/{stem}.cps"))
}

pub(super) fn post(stem: &str, machine: &Value, recs: &[Record], opts: &Value) -> engine::PostOutput {
    engine::run_with(&cps(stem), machine, &cnc::serialize(recs), opts).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn goes_across_first(tag: &str, program: &str) {
    for datum2 in DATUMS {
        assert_eq!(lowest_over_the_first_part(program, datum2), Ok(LIFT), "{tag} datum {datum2}:\n{program}");
    }
}

/// The lines from the `G55` word on.
pub(super) fn in_g55(program: &str) -> Vec<&str> {
    program.lines().skip_while(|l| !has_val(&line_tokens(l), 'G', 55.0)).collect()
}

pub(super) fn at(lines: &[&str], what: &str, want: impl Fn(&str) -> bool) -> usize {
    lines.iter().position(|l| want(l)).unwrap_or_else(|| panic!("no {what} in:\n{}", lines.join("\n")))
}

#[test]
fn after_an_optional_stop_the_lift_is_written_again() {
    let mut seen = 0;
    for (stem, stated) in lifting_posts().into_iter().filter(|(s, _)| cps(s).contains("optionalStop:")) {
        for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Cycle] {
            let recs = [op1(), part("Op2", 2, Tool::New, first, PART2)].concat();
            let out = post(stem, &machine_with(stem, stated), &recs, &json!({ "optionalStop": true }));
            let tag = format!("{stem} stated={stated} {first:?}");
            assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
            assert!(out.program.lines().any(|l| has_val(&line_tokens(l), 'M', 1.0)), "{tag}: no M1:\n{}", out.program);
            goes_across_first(&tag, &walked(stem, &out.program));
            seen += 1;
        }
    }
    assert!(seen >= 4 * 12, "only {seen} rows");
}

/// The stop that the first part itself asks for: after the operation, or at a
/// change of the setup. The operator can have moved Z at it.
fn lifts_again_after_the_stop(posts: &[(&str, bool)], after: &str, setup: bool) {
    let mut faults = Vec::new();
    for (stem, stated) in posts {
        for tool in [Tool::Same, Tool::New, Tool::NoRecord] {
            for first in [First::RapidLow, First::Feed] {
                let mut recs = op1();
                recs.insert(0, Record::Param { name: "AfterOperation".into(), value: json!(after) });
                if setup {
                    recs.insert(0, Record::Param { name: "SetupChange".into(), value: json!("Flip B") });
                }
                recs.extend(part("Op2", 2, tool, first, PART2));
                let out = post(stem, &machine_with(stem, *stated), &recs, &opts_for(stem));
                let tag = format!("{stem} stated={stated} {after} setup={setup} {tool:?} {first:?}");
                let stops = out.program.lines().any(|l| [0.0, 1.0].iter().any(|m| has_val(&line_tokens(l), 'M', *m)));
                if !out.warnings.is_empty() || !stops {
                    faults.push(format!("{tag}: stops {stops}, warnings {:?}", out.warnings));
                    continue;
                }
                let program = walked(stem, &out.program);
                for datum2 in DATUMS {
                    let low = lowest_over_the_first_part(&program, datum2);
                    if low != Ok(LIFT) {
                        faults.push(format!("{tag} datum {datum2}: {low:?}"));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn after_a_program_stop_the_lift_is_written_again() {
    lifts_again_after_the_stop(&lifting_posts(), "stop", false);
}

#[test]
fn after_an_optional_stop_of_the_operation_the_lift_is_written_again() {
    lifts_again_after_the_stop(&lifting_posts(), "optional-stop", false);
}

#[test]
fn after_the_stop_of_a_setup_change_the_lift_is_written_again() {
    lifts_again_after_the_stop(&lifting_posts(), "stop", true);
}

#[test]
fn after_the_optional_stop_of_a_setup_change_the_lift_is_written_again() {
    lifts_again_after_the_stop(&lifting_posts(), "optional-stop", true);
}

/// Only these two posts go home and stop in one setup change.
#[test]
fn after_a_trip_home_and_a_stop_the_lift_is_written_again() {
    lifts_again_after_the_stop(&[("sinumerik-810m", true), ("centroid-mill", true), ("centroid-mill", false)], "home", true);
}

#[test]
fn the_waiting_g43_is_written_with_contour_control_off_and_the_cut_with_it_on() {
    let options = [json!({ "aiContourControl": true }), json!({ "smoothing": true })];
    for (stem, opts) in FANUC_KIND.into_iter().zip(options) {
        for tool in [Tool::Same, Tool::New] {
            for first in [First::RapidHigh, First::RapidLow, First::Feed, First::Cycle] {
                let recs = [op1(), part("Op2", 2, tool, first, PART2)].concat();
                let out = post(stem, &machine_with(stem, true), &recs, &opts);
                let tag = format!("{stem} {tool:?} {first:?}");
                assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
                goes_across_first(&tag, &out.program);
                let (mut on, mut offsets, mut cut_on) = (false, 0, false);
                for line in in_g55(&out.program) {
                    if line.contains("5.1 Q1") {
                        on = true;
                    } else if line.contains("5.1 Q0") {
                        on = false;
                    }
                    let t = line_tokens(line);
                    if has_val(&t, 'G', 43.0) {
                        offsets += 1;
                        assert!(!on, "{tag}: `{line}` under contour control:\n{}", out.program);
                    }
                    cut_on |= on && has_val(&t, 'F', 300.0);
                }
                assert_eq!(offsets, 1, "{tag}: one G43 block:\n{}", out.program);
                assert!(cut_on || matches!(first, First::Cycle), "{tag}: the cut has no contour control:\n{}", out.program);
            }
        }
    }
}

/// The engine fills an unstated start with the end of the first part, X10 Y10
/// Z-2: in G55 that is a rapid down at a point of the wrong datum.
#[test]
fn a_first_move_with_no_stated_start_is_refused_by_name() {
    let feed = mv(MoveKind::Feed, 40.0, 10.0, 5.0, Some(300.0));
    let arc = Record::Move(MoveRec {
        kind: MoveKind::Feed, x: 20.0, y: 10.0, z: -2.0, feed: Some(300.0), center: Some((15.0, 10.0)),
        ccw: false, plane: ArcPlane::Xy, abc: None,
    });
    let guard = Record::Guard(GuardRec { to: [40.0, 10.0, 5.0], feed: 300.0 });
    let touch = Record::Touch(TouchRec { target: [40.0, 10.0, -5.0], expect: [40.0, 10.0, 0.0], feed: 60.0, measure: None });
    for stem in FANUC_KIND {
        for tool in [Tool::Same, Tool::New, Tool::NoRecord] {
            for (name, first) in [("feed", &feed), ("arc", &arc), ("guard", &guard), ("touch", &touch)] {
                for left_out in [&["StartX", "StartY", "StartZ"][..], &["StartZ"][..]] {
                    let mut op2 = opening("Op2", 2, tool, PART2);
                    op2.retain(|r| !matches!(r, Record::Param { name, .. } if left_out.contains(&name.as_str())));
                    op2.extend([Record::Section { begin: true }, first.clone(), Record::Section { begin: false }]);
                    let out = post(stem, &machine_with(stem, true), &[op1(), op2].concat(), &Value::Null);
                    let tag = format!("{stem} {tool:?} {name} without {left_out:?}");
                    assert!(out.warnings.iter().any(|w| w.contains("no stated start point")), "{tag}: {:?}\n{}", out.warnings, out.program);
                    for line in in_g55(&out.program) {
                        let t = line_tokens(line);
                        let home = has_val(&t, 'G', 28.0) || has_val(&t, 'G', 53.0);
                        assert!(home || !t.iter().any(|(c, _)| "XYZ".contains(*c)), "{tag}: `{line}` moves:\n{}", out.program);
                    }
                }
            }
        }
    }
}

/// A rapid needs no start: it states where it goes. The Z-only rapid of a CNC
/// text has the X/Y of the move before it, and goes there before it goes down.
#[test]
fn a_first_rapid_with_no_stated_start_goes_across_first() {
    for stem in FANUC_KIND {
        for to in [PART2, (10.0, 10.0)] {
            let mut op2 = part("Op2", 2, Tool::New, First::RapidLow, to);
            op2.retain(|r| !matches!(r, Record::Param { name, .. } if name.starts_with("Start")));
            let out = post(stem, &machine_with(stem, true), &[op1(), op2].concat(), &Value::Null);
            assert!(out.warnings.is_empty(), "{stem} {to:?}: {:?}", out.warnings);
            for datum2 in DATUMS {
                assert_eq!(lowest_at_change(&out.program, datum2, 1, to), Ok(LIFT), "{stem} {to:?}:\n{}", out.program);
            }
        }
    }
}

/// A tilted section: X/Y at the lift, `G43` down to the clearance over the new
/// part, then `G43.4`, and the rotary turns only after it.
#[test]
fn a_tilted_section_arms_g43_4_over_the_new_part() {
    let tilthead = machine::mirror(&parse_mch(&read("assets/machines/tilthead.mch")).expect("tilthead"));
    let leaned = |kind, z, feed| {
        let mut r = mv(kind, PART2.0, PART2.1, z, feed);
        if let Record::Move(m) = &mut r {
            m.abc = Some([0.0, 20.0, 0.0]);
        }
        r
    };
    for stem in FANUC_KIND {
        for tool in [Tool::Same, Tool::New] {
            for rapid_first in [true, false] {
                let mut op2 = opening("Op2", 2, tool, PART2);
                op2.push(Record::Section { begin: true });
                if rapid_first {
                    op2.push(leaned(MoveKind::Rapid, 26.0, None));
                }
                op2.extend([leaned(MoveKind::Feed, 5.0, Some(300.0)), Record::Section { begin: false }]);
                let opts = if stem == "doosan-dnm" { json!({ "rotaryClamp": "M10", "rotaryUnclamp": "M11" }) } else { Value::Null };
                let out = post(stem, &tilthead, &[op1(), op2].concat(), &opts);
                let tag = format!("{stem} {tool:?} rapid first: {rapid_first}");
                goes_across_first(&tag, &out.program);
                if !rapid_first {
                    // The post does not know the angle that this feed turns from.
                    assert!(out.warnings.iter().any(|w| w.contains("from an angle the post does not know")), "{tag}: {:?}", out.warnings);
                    continue;
                }
                assert!(out.warnings.is_empty(), "{tag}: {:?}\n{}", out.warnings, out.program);
                let lines = in_g55(&out.program);
                let across = at(&lines, "X/Y at the new part", |l| has_val(&line_tokens(l), 'X', PART2.0));
                let g43 = at(&lines, "G43", |l| has_val(&line_tokens(l), 'G', 43.0));
                let arm = at(&lines, "G43.4", |l| has_val(&line_tokens(l), 'G', 43.4));
                let turn = at(&lines, "turn of B", |l| line_tokens(l).iter().any(|(c, v)| *c == 'B' && *v != 0.0));
                assert!(across < g43 && g43 < arm && arm < turn, "{tag}: {across} {g43} {arm} {turn}\n{}", out.program);
            }
        }
    }
}

/// The control turns the frame (`G68`): the X/Y words are words of the turned
/// frame, so they come after it, and the `G43` block after them.
#[test]
fn in_a_rotated_offset_the_traverse_comes_after_g68_and_before_g43() {
    for stem in FANUC_KIND {
        let mut machine = machine_with(stem, true);
        machine["coordinateRotation"] = json!(true);
        let mut op2 = part("Op2", 2, Tool::New, First::RapidLow, PART2);
        op2.splice(0..0, [
            Record::Param { name: "WcsYaw".into(), value: json!(90.0) },
            Record::Param { name: "WcsRotationMode".into(), value: json!("control") },
        ]);
        let out = post(stem, &machine, &[op1(), op2].concat(), &Value::Null);
        assert!(out.warnings.is_empty(), "{stem}: {:?}", out.warnings);
        let lines = in_g55(&out.program);
        let turned = at(&lines, "G68", |l| has_val(&line_tokens(l), 'G', 68.0));
        let g43 = at(&lines, "G43", |l| has_val(&line_tokens(l), 'G', 43.0));
        let across = turned + 1 + at(&lines[turned + 1..], "X/Y", |l| line_tokens(l).iter().any(|(c, _)| *c == 'X'));
        assert!(turned < across && across < g43, "{stem}: {turned} {across} {g43}\n{}", out.program);
        assert!(!line_tokens(lines[across]).iter().any(|(c, _)| *c == 'Z'), "{stem}: {}", lines[across]);
    }
}

/// G54, G55, and G54 again: each change goes across at the lift height.
#[test]
fn a_third_part_back_in_the_first_offset_goes_across_first() {
    for (stem, stated) in lifting_posts() {
        for tools in [[Tool::Same, Tool::Same], [Tool::New, Tool::Same], [Tool::NoRecord, Tool::NoRecord]] {
            for first in [First::RapidLow, First::Feed] {
                let home = (10.0, 10.0);
                let recs = [op1(), part("Op2", 2, tools[0], first, PART2), part("Op3", 1, tools[1], first, home)].concat();
                let out = post(stem, &machine_with(stem, stated), &recs, &opts_for(stem));
                let tag = format!("{stem} stated={stated} {tools:?} {first:?}");
                assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
                let program = walked(stem, &out.program);
                for datum2 in DATUMS {
                    for (nth, to) in [(1, PART2), (2, home)] {
                        assert_eq!(lowest_at_change(&program, datum2, nth, to), Ok(LIFT), "{tag} change {nth}:\n{}", out.program);
                    }
                }
            }
        }
    }
}

/// A touch probe finds the second part: its protected move is the first one.
#[test]
fn a_probe_that_is_first_in_the_new_offset_goes_across_first() {
    for stem in ["fanuc", "doosan-dnm", "mazak", "haas", "linuxcnc", "tormach", "mach4"] {
        for tool in [Tool::Same, Tool::New] {
            let mut op2 = opening("Op2", 2, tool, PART2);
            set(&mut op2, "SpindleSpeed", 0.0);
            for r in &mut op2 {
                if let Record::Param { name, value } = r
                    && name == "ToolKind"
                {
                    *value = json!("touch probe");
                }
            }
            let (x, y) = PART2;
            op2.extend([
                Record::Section { begin: true },
                Record::Guard(GuardRec { to: [x, y, 5.0], feed: 300.0 }),
                Record::Touch(TouchRec { target: [x, y, -5.0], expect: [x, y, 0.0], feed: 60.0, measure: None }),
                Record::Section { begin: false },
            ]);
            let out = post(stem, &machine_with(stem, true), &[op1(), op2].concat(), &Value::Null);
            assert!(out.warnings.is_empty(), "{stem} {tool:?}: {:?}", out.warnings);
            goes_across_first(&format!("{stem} {tool:?}"), &out.program);
        }
    }
}
