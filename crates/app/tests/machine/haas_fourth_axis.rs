//! #1984: the Haas 4th axis - `haas-vf2-hrt210.mch` states an HRT210 as an
//! A rotary about X, and the Haas post indexes it between operations
//! (3+1): G53 G0 Z to the machine's safe Z, then G0 A alone (with M11
//! before it and M10 after it when the rotaryBrake option is on), and
//! each indexed section in the turned frame. It refuses by name what it
//! cannot state: a tilt the A axis cannot reach, an A past travel, an arc
//! or a cycle on an indexed A, a tilt on a machine with no A about X, and
//! an index on a machine that states no safe Z. An A that changes inside
//! an operation (G93) is `haas_wrapped_a.rs`. The refusals are in
//! `haas_fourth_axis_refusals.rs`, the streams and readers in
//! `haas_fourth_axis_support.rs`.
//! #5201: after each tool change (and at program start) the first
//! traverse lifts to the machine's safe Z, moves X Y, and only then brings
//! Z down (on the 4th-axis machine every section turns A at that lift,
//! before X Y); a machine that states no safe Z keeps #1633's
//! clearance-first order.
//! Provenance: our own tests over our own machine file and post. The
//! machine facts: Haas's HRT210/HT Installation Dimensions drawing (Rev 1,
//! 2019-11-11), Haas's VF-2/VF-2SS/VF-2TR Machine Layout Drawing
//! (2023-01-17), and a dial check of an HRT210's direction on a VF-2SS YT
//! (2026-09-15). The brake and G28 facts: Haas Mill Operator's Manual
//! 96-8000 rev V (January 2009), M10/M11 and G28.
//!
//! Regenerate the golden after an intentional change:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test machine haas_fourth_axis`
//!
//! Gate map (M4.4): covers post::post (haas.cps), post::machine (rotary
//! mirror), app::posting (MACHINES registry, post_setup).

use super::haas_fourth_axis_support::*;
use camcraft_app::cl::MoveKind;
use camcraft_app::machine::{Kind, kind};
use camcraft_app::post::{cnc, machine};
use serde_json::{Value, json};

#[test]
fn the_hrt210_machine_states_an_a_about_x() {
    let m = shipped(HRT);
    assert_eq!(kind(Some(&m)), Kind::Mill, "an A about X leans the tool: a mill");
    let a = m.axes.iter().find(|a| a.name == "A").expect("an A axis");
    assert!(a.rotary, "A is a rotary");
    assert_eq!(a.axis, Some([1.0, 0.0, 0.0]), "A turns about X");
    assert_eq!(a.travel, None, "the HRT210 turns continuously: no A travel is stated");
    // X Y Z, spindle and coolant are the VF-2's own, unchanged by the add-on.
    let base = shipped("Haas VF-2");
    let lin: Vec<_> = m.axes.iter().filter(|a| !a.rotary).cloned().collect();
    assert_eq!(lin, base.axes);
    assert_eq!(m.safe_retract_z, Some(0.0));
    assert_eq!((m.spindle_min, m.spindle_max), (base.spindle_min, base.spindle_max));
    assert_eq!(m.rigid_tapping, base.rigid_tapping);
    assert_eq!(m.coolants, base.coolants);
    let p = machine::script_props(&machine::mirror(&m));
    assert_eq!(p["rotaries"][0]["name"], "A");
    assert_eq!(p["rotaries"][0]["travel"], Value::Null);
    // Dial-checked: + A turns the part right-handed about +X (a point at +Y
    // toward +Z), the opposite of ISO 841's tool-relative default.
    assert_eq!(p["rotaries"][0]["signConvention"], "table_rh");
    // The picker lists it, valid, with the Haas post.
    let e = camcraft_app::machine::library::builtins().into_iter().find(|e| e.name == HRT).expect("a picker entry");
    assert!(e.is_valid(), "{:?}", e.refusals);
    assert!(e.posts.contains(&"Haas"), "the picker offers the Haas post: {:?}", e.posts);
}

/// The golden: four faces, each indexed alone with Z up between M11 and
/// M10, each posted in its own turned frame - the same square every time.
#[test]
fn an_indexed_four_face_job_posts_a_between_operations() {
    let out = run(&mirrored(HRT), &four_face_stream());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let nc = out.program;
    let path = repo(GOLDEN);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &nc).unwrap_or_else(|e| panic!("{GOLDEN}: {e}"));
    } else {
        assert_eq!(nc, read(GOLDEN), "{GOLDEN} is stale; regenerate with WRITE_GOLDEN=1");
    }
    let lines: Vec<&str> = nc.lines().collect();
    // Every A word stands alone on a G0 line: Z up, release, turn, engage.
    // table_rh negates the tool angle: the face at tool angle 90 is A-90.
    // The table turns the short way: the face at tool angle -90 (A90) is
    // A-270 after A-180, the same face 360 on.
    let a_lines: Vec<usize> = (0..lines.len()).filter(|&i| has_a(lines[i])).collect();
    let want = ["G0 A0.", "G0 A-90.", "G0 A-180.", "G0 A-270.", "G0 A0."];
    assert_eq!(a_lines.iter().map(|&i| lines[i]).collect::<Vec<_>>(), want, "an A word only on the index lines and the end\n{nc}");
    for &i in &a_lines[..4] {
        assert_eq!(&lines[i - 2..=i + 1], ["G53 G0 Z0.", "M11", lines[i], "M10"], "Z up, M11, turn, M10\n{nc}");
        // X Y go first at the safe Z, then Z comes down: a clearance Z
        // first would drop the tool at an unknown X Y, over the rotary.
        assert!(lines[i + 2].starts_with("G0 X") && !lines[i + 2].contains('Z'), "X Y first after the turn\n{nc}");
    }
    // The program leaves A turned to 90, so its end turns it back to 0
    // after Z goes home (absolute, after the G90).
    let end = a_lines[4];
    assert_eq!(&lines[end - 4..=end + 2], ["G91 G28 Z0", "G28 X0 Y0", "G90", "M11", "G0 A0.", "M10", "M30"], "{nc}");
    assert_eq!(nc.matches("(4TH AXIS A ABOUT X - G54 Y0 Z0 ON THE A CENTERLINE)").count(), 1);
    // Each section, after its index, posts the indexed-frame square: the
    // same X Y Z on every face - the turn undone exactly.
    let mut sections: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut cur = [f64::NAN; 3];
    for l in &lines[..end] {
        if l.starts_with("G0 A") {
            sections.push(Vec::new());
            cur = [f64::NAN; 3];
            continue;
        }
        if !(l.starts_with("G0 X") || l.starts_with("G0 Z") || l.starts_with("G1 ")) {
            continue;
        }
        for t in l.split(' ') {
            match word(t) {
                Some(('X', v)) => cur[0] = v,
                Some(('Y', v)) => cur[1] = v,
                Some(('Z', v)) => cur[2] = v,
                _ => {}
            }
        }
        if l.starts_with("G1 ")
            && let Some(s) = sections.last_mut()
        {
            s.push(cur);
        }
    }
    assert_eq!(sections.len(), 4);
    let want: Vec<[f64; 3]> = face_local().iter().filter(|(k, _, _)| *k != MoveKind::Rapid).map(|(_, l, _)| *l).collect();
    for (i, s) in sections.iter().enumerate() {
        assert_eq!(s.len(), want.len(), "face {i}\n{nc}");
        for (got, w) in s.iter().zip(&want) {
            for k in 0..3 {
                assert!((got[k] - w[k]).abs() < 1.5e-3, "face {i}: {got:?} vs {w:?}\n{nc}");
            }
        }
    }
    assert!(!nc.contains("G93"), "{nc}");
}

/// The brake codes are an option: off, the turn is G0 A alone after the
/// lift, and the control works its own brake.
#[test]
fn the_brake_codes_are_written_only_when_asked() {
    let out = run_opts(&mirrored(HRT), &four_face_stream(), false);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let lines: Vec<&str> = out.program.lines().collect();
    assert!(!lines.iter().any(|l| *l == "M10" || *l == "M11"), "{}", out.program);
    let turns: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].starts_with("G0 A")).collect();
    assert_eq!(turns.len(), 5, "four indexes and the end\n{}", out.program);
    for &i in &turns[..4] {
        assert_eq!(lines[i - 1], "G53 G0 Z0.", "{}", out.program);
    }
    assert_eq!(lines[turns[4] - 1], "G90", "{}", out.program);
}

/// The program end turns a table left turned back to A0, after Z is
/// home and before the table comes out, in either retract style. A
/// program that ends upright writes no return.
#[test]
fn a_program_that_ends_indexed_turns_a_back_to_0() {
    let s = tilted_stream([90.0, 0.0, 0.0]);
    for (style, tail) in [
        ("G28", ["G91 G28 Z0", "G28 X0 Y0", "G90", "G0 A0.", "M30"]),
        ("G53", ["G53 G49 G0 Z0.", "G0 A0.", "G53 G0 Y0.", "M30", ""]),
    ] {
        let out = run_with(&mirrored(HRT), &s, &json!({ "Units": "mm", "safeRetract": style }));
        assert!(out.warnings.is_empty(), "{style}: {:?}", out.warnings);
        let lines: Vec<&str> = out.program.lines().collect();
        let end = lines.iter().rposition(|l| *l == "G0 A0.").unwrap_or_else(|| panic!("{style}: the end return\n{}", out.program));
        let tail: Vec<&str> = tail.into_iter().filter(|l| !l.is_empty()).collect();
        let from = end - tail.iter().position(|l| *l == "G0 A0.").expect("the return in the tail");
        assert_eq!(&lines[from..from + tail.len()], tail.as_slice(), "{style}\n{}", out.program);
    }
}

/// The lift before a turn is G53, never G28: on a Haas, G28 "cancels tool
/// length offsets for the following lines of code" (96-8000 rev V), and
/// the section's cuts run on the G43 its tool call wrote. Every cut and
/// every Z move outside G53 runs with the offset on, on every face.
#[test]
fn the_tool_length_offset_holds_through_the_index() {
    let out = run(&mirrored(HRT), &four_face_stream());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let mut tlo = false;
    let mut cuts = 0;
    for l in out.program.lines().filter(|l| !l.starts_with('(')) {
        let ws: Vec<&str> = l.split(' ').collect();
        if ws.iter().any(|w| *w == "G49" || *w == "G28") {
            tlo = false;
        }
        if ws.iter().any(|w| w.starts_with("G43")) {
            tlo = true;
        }
        let z_move = ws.iter().any(|w| w.starts_with('Z')) && !ws.contains(&"G53") && !ws.contains(&"G28");
        if ws.contains(&"G1") || (ws.contains(&"G0") && z_move) {
            assert!(tlo, "a move with no tool length offset: {l}\n{}", out.program);
            cuts += 1;
        }
    }
    assert!(cuts > 20, "{}", out.program);
}

/// A program on the 4th-axis machine never assumes where the last run left
/// the table: an upright job states A0 first. The same job on the plain
/// VF-2 writes no A at all.
#[test]
fn an_upright_job_states_a0_on_the_4th_axis_machine_only() {
    let mut recs = head();
    face_section(&mut recs, "TOP", 0.0);
    let s = cnc::serialize(&recs);
    let hrt = run(&mirrored(HRT), &s);
    assert!(hrt.warnings.is_empty(), "{:?}", hrt.warnings);
    assert_eq!(hrt.program.matches("G0 A0.").count(), 1, "{}", hrt.program);
    let plain = run(&mirrored("Haas VF-2"), &s);
    assert!(plain.warnings.is_empty(), "{:?}", plain.warnings);
    assert!(!plain.program.lines().any(has_a), "{}", plain.program);
    assert!(!plain.program.contains("M11"), "{}", plain.program);
}

/// The word is the tool angle signed as the machine check signs it
/// (`judge.rs` `x_rotary_problem`): negated for an axis along -X, and
/// negated again for `table_rh`.
#[test]
fn the_a_word_follows_the_axis_direction_and_the_sign_convention() {
    for (dir, conv, want) in [
        (1.0, "tool_rh", "G0 A90."),
        (1.0, "table_rh", "G0 A-90."),
        (-1.0, "tool_rh", "G0 A-90."),
        (-1.0, "table_rh", "G0 A90."),
    ] {
        let mut m = mirrored(HRT);
        m["kinematics"]["static"]["rotaries"][0]["direction"] = json!([dir, 0.0, 0.0]);
        m["kinematics"]["static"]["rotaries"][0]["signConvention"] = json!(conv);
        let out = run(&m, &tilted_stream([90.0, 0.0, 0.0]));
        assert!(out.warnings.is_empty(), "{dir} {conv}: {:?}", out.warnings);
        assert!(out.program.lines().any(|l| l == want), "{dir} {conv}: want {want}\n{}", out.program);
    }
}

/// Two faces 360 apart from the short way: a tilted face takes the word
/// nearest the last A written on a table with no stated travel. Two pads
/// on either side of the underneath face come out A151.05 then A208.95,
/// never A-151.05 (a turn of 302 degrees the long way). With a stated
/// travel, the word is the one the machine check judges.
#[test]
fn the_table_turns_the_short_way_between_faces() {
    let mut recs = head();
    for (n, a) in [("PAD 1", -151.05), ("PAD 2", 151.05), ("PAD 1 AGAIN", -151.05)] {
        face_section(&mut recs, n, a);
    }
    let stream = cnc::serialize(&recs);
    let out = run(&mirrored(HRT), &stream);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let turns: Vec<&str> = out.program.lines().filter(|l| has_a(l)).collect();
    assert_eq!(turns, ["G0 A151.05", "G0 A208.95", "G0 A151.05", "G0 A0."], "{}", out.program);
    let mut m = mirrored(HRT);
    m["kinematics"]["static"]["rotaries"][0]["travel"] = json!([-360.0, 360.0]);
    let out = run(&m, &stream);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let turns: Vec<&str> = out.program.lines().filter(|l| has_a(l)).collect();
    assert_eq!(turns, ["G0 A151.05", "G0 A-151.05", "G0 A151.05", "G0 A0."], "{}", out.program);
}

/// Two operations at tool angle `a`, the second with another tool (T4):
/// a tool change between them and no A turn.
fn two_tool_stream(a: f64) -> String {
    let mut recs = head();
    face_section(&mut recs, "FIRST", a);
    face_section(&mut recs, "SECOND", a);
    let i = recs.iter().rposition(|r| matches!(r, cnc::Record::Tool { .. })).expect("the second operation states its tool");
    recs[i] = cnc::Record::Tool { number: 4, name: "8MM END MILL".into() };
    cnc::serialize(&recs)
}

/// The program's lines, comments left out.
fn code(program: &str) -> Vec<&str> {
    program.lines().filter(|l| !l.starts_with('(')).collect()
}

/// #5201: for each `T.. M6`, the lines that move Z or A between it and its
/// first `G0 X.. Y..`, that traverse, and the line after it.
fn first_traverses(program: &str) -> Vec<(Vec<String>, String, String)> {
    let l = code(program);
    let mut out = Vec::new();
    for i in (0..l.len()).filter(|&i| l[i].ends_with(" M6")) {
        let xy = (i..l.len()).find(|&j| l[j].starts_with("G0 X")).unwrap_or_else(|| panic!("no X Y after {}:\n{program}", l[i]));
        let on_the_way = l[i..xy].iter().filter(|x| x.split(' ').any(|w| w.starts_with('Z') || w.starts_with('A'))).map(|x| (*x).to_owned()).collect();
        out.push((on_the_way, l[xy].to_owned(), l.get(xy + 1).map_or_else(String::new, |x| (*x).to_owned())));
    }
    out
}

/// #5201: after each tool change (and at program start) the first traverse
/// lifts to the machine's safe Z, moves X Y there, and only then brings Z
/// down. A Z drop first comes down at the X Y where the last operation
/// ended, over whatever stands there (Haas 96-8000 rev V: the control's
/// own Second Home move is Z to machine zero, then X and Y, then Z).
#[test]
fn after_a_tool_change_x_y_go_first_at_the_safe_z() {
    let out = run(&mirrored("Haas VF-2"), &two_tool_stream(0.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let t = first_traverses(&out.program);
    assert_eq!(t.len(), 2, "{}", out.program);
    for (on_the_way, xy, next) in t {
        assert_eq!(on_the_way, ["G53 G0 Z0."], "only the lift moves before X Y:\n{}", out.program);
        assert_eq!(xy, "G0 X0. Y-10.", "{}", out.program);
        assert_eq!(next, "G0 X0. Y-10. Z40.", "then Z, at that X Y:\n{}", out.program);
    }
}

/// #5201 on the 4th axis: after every tool change the table turns at the
/// safe Z before any X Y move, even at an unchanged A (#1984: a section
/// boundary restates A), so X Y never move with the table still to turn.
#[test]
fn on_the_4th_axis_a_turns_at_the_safe_z_before_x_y() {
    let out = run(&mirrored(HRT), &two_tool_stream(90.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let t = first_traverses(&out.program);
    assert_eq!(t.len(), 2, "{}", out.program);
    for (on_the_way, xy, next) in &t {
        assert_eq!(on_the_way, &["G53 G0 Z0.", "G0 A-90."], "lift, A, then X Y:\n{}", out.program);
        assert_eq!(xy, "G0 X0. Y-10.", "{}", out.program);
        assert_eq!(next, "G0 X0. Y-10. Z40.", "{}", out.program);
    }
}

/// #5201 leaves a machine that states no safe Z with #1633's order: the
/// post does not guess machine Z0, so Z goes to the clearance first.
#[test]
fn a_machine_with_no_safe_z_keeps_the_clearance_first() {
    let mut m = mirrored("Haas VF-2");
    m["safeRetractZ"] = Value::Null;
    let out = run(&m, &two_tool_stream(0.0));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let l = code(&out.program);
    let changes: Vec<usize> = (0..l.len()).filter(|&i| l[i].ends_with(" M6")).collect();
    assert_eq!(changes.len(), 2, "{}", out.program);
    for i in changes {
        let first = l[i + 1..].iter().find(|x| x.starts_with("G0")).expect("a move after the tool change");
        assert_eq!(*first, "G0 Z40.", "{}", out.program);
    }
    assert!(!out.program.contains("G53"), "{}", out.program);
}
