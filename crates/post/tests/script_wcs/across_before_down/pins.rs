//! #10130: the lines of #9963 that keep the tool up until X and Y stand over
//! the next part, one row for each that no test held.
//!
//! Provenance: our synthetic CL streams; the frames are RS-274 / ISO 6983.
//!
//! Gate map (#10130): covers assets/posts/*.cps (each mill post with a machine
//! lift), assets/machines/ac-trunnion-mach4.mch, camcraft_post::post::engine.

use super::openings::{at, in_g55, post, DATUMS};
use super::*;
use camcraft_post::cl::ArcPlane;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::cnc::MoveRec;
use camcraft_post::post::machine;

/// A feed or an arc that is first in the new offset, with no TOOL record and a
/// stated start below the clearance: Z goes to the clearance over the next part
/// before the cut starts. The Centroid goes across at its `G28` height and then
/// straight to the stated start.
#[test]
fn a_cut_with_no_tool_record_starts_from_the_clearance_over_the_next_part() {
    let (x, y) = PART2;
    let feed = mv(MoveKind::Feed, x + 10.0, y, 5.0, Some(300.0));
    let arc = Record::Move(MoveRec {
        kind: MoveKind::Feed, x: x + 10.0, y, z: 5.0, feed: Some(300.0), center: Some((x + 5.0, y)),
        ccw: false, plane: ArcPlane::Xy, abc: None,
    });
    let mut faults = Vec::new();
    for (stem, stated) in lifting_posts() {
        for (name, first) in [("feed", &feed), ("arc", &arc)] {
            let mut op2 = opening("Op2", 2, Tool::NoRecord, PART2);
            set(&mut op2, "StartZ", 5.0);
            op2.extend([Record::Section { begin: true }, first.clone(), Record::Section { begin: false }]);
            let out = post(stem, &machine_with(stem, stated), &[op1(), op2].concat(), &opts_for(stem));
            let tag = format!("{stem} stated={stated} {name}");
            assert!(out.warnings.is_empty(), "{tag}: {:?}", out.warnings);
            let lines = in_g55(&out.program);
            let has = |l: &str, axis, v| has_val(&line_tokens(l), axis, v);
            let across = at(&lines, "X/Y at the next part", |l| has(l, 'X', x));
            let cut = at(&lines, "the cut", |l| has(l, 'X', x + 10.0));
            let z = if stem == "centroid-mill" { 5.0 } else { 26.0 };
            if !lines[across..cut].iter().any(|l| has(l, 'Z', z)) {
                faults.push(format!("{tag}:\n{}", lines.join("\n")));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// Mach4, a tilted section at the table tilt of the section before, with no
/// TOOL record, in a new offset: after the stop Z is lifted again before X/Y.
#[test]
fn a_tilted_section_with_no_tool_record_lifts_after_the_stop() {
    let trunnion = machine::mirror(&parse_mch(&read("assets/machines/ac-trunnion-mach4.mch")).expect("trunnion"));
    let leaned = |kind, (x, y): (f64, f64), z, feed| {
        let mut r = mv(kind, x, y, z, feed);
        if let Record::Move(m) = &mut r {
            m.abc = Some([-45.0, 0.0, 0.0]);
        }
        r
    };
    let section = |mut recs: Vec<Record>, to| {
        recs.extend([
            Record::Section { begin: true },
            leaned(MoveKind::Rapid, to, 26.0, None),
            leaned(MoveKind::Feed, to, 5.0, Some(300.0)),
            Record::Section { begin: false },
        ]);
        recs
    };
    for stop in ["stop", "optional-stop"] {
        let mut op1 = section(section_params("Op1", "S1", 1, true, 20.0), (10.0, 10.0));
        op1.insert(0, Record::Param { name: "AfterOperation".into(), value: json!(stop) });
        let op2 = section(opening("Op2", 2, Tool::NoRecord, PART2), PART2);
        let out = post("mach4", &trunnion, &[op1, op2].concat(), &Value::Null);
        assert!(out.warnings.is_empty(), "{stop}: {:?}", out.warnings);
        let lines = in_g55(&out.program);
        let word = |l: &str, c, v| has_val(&line_tokens(l), c, v);
        let across = at(&lines, "X/Y", |l| line_tokens(l).iter().any(|(c, _)| *c == 'X'));
        let all: Vec<&str> = out.program.lines().collect();
        let across = all.len() - lines.len() + across;
        let stopped = all[..across].iter().rposition(|l| word(l, 'M', 0.0) || word(l, 'M', 1.0));
        let stopped = stopped.unwrap_or_else(|| panic!("{stop}: no stop:\n{}", out.program));
        let lifted = all[stopped..across].iter().any(|l| word(l, 'G', 28.0) || word(l, 'G', 53.0));
        assert!(lifted, "{stop}: no lift after the stop:\n{}", out.program);
    }
}

/// A section with no move in the new offset, then one that cuts there: the
/// change is not forgotten, so X/Y still go across first.
#[test]
fn a_section_with_no_move_does_not_use_up_the_change_of_offset() {
    let mut faults = Vec::new();
    for (stem, stated) in lifting_posts() {
        for tool in [Tool::Same, Tool::NoRecord] {
            for first in [First::RapidLow, First::Feed] {
                let mut empty = opening("Empty", 2, tool, PART2);
                empty.extend([Record::Section { begin: true }, Record::Section { begin: false }]);
                let recs = [op1(), empty, part("Op3", 2, tool, first, PART2)].concat();
                let out = post(stem, &machine_with(stem, stated), &recs, &opts_for(stem));
                let tag = format!("{stem} stated={stated} {tool:?} {first:?}");
                if !out.warnings.is_empty() {
                    faults.push(format!("{tag}: warnings {:?}", out.warnings));
                    continue;
                }
                let program = walked(stem, &out.program);
                for datum2 in DATUMS {
                    let low = lowest_over_the_first_part(&program, datum2);
                    if low != Ok(LIFT) {
                        faults.push(format!("{tag} datum {datum2}: {low:?}\n{}", out.program));
                        break;
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
