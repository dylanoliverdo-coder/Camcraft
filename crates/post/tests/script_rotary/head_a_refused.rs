//! #9864: the posts that write for a rotary table turn the positions with
//! the part. A rotary that the machine states in the head leaves the part
//! standing, so each of these posts refuses such a tilt by one rule and one
//! text (`headTilt`), and writes no A word but A0. A rotary that does not
//! state what it turns is refused the same way, by a text that asks for it.
//! The same streams post on a table, and an upright section posts on each.
//! Provenance: original streams over our own machines and posts.
//!
//! Gate map (#9864): covers camcraft_post::post::head_tilt,
//! camcraft_post::post::machine_rotary, assets/posts/haas.cps,
//! assets/posts/tormach.cps, assets/posts/linuxcnc.cps, assets/posts/grbl.cps,
//! assets/posts/fluidnc.cps, assets/posts/grblhal.cps, assets/posts/mach4.cps.

use camcraft_post::cl::MoveKind;
use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, machine};
use serde_json::json;

const MICROARC: &str = include_str!("../../../../assets/machines/tormach-770mx-microarc4.mch");
const TILT_HEAD: &str = include_str!("../../../../assets/machines/tilthead.mch");

/// The posts that write for a rotary table. The first three index the A of the
/// microARC, and wrote the program of a table for a head (#9864).
const POSTS: [(&str, &str); 7] = [
    ("Haas", include_str!("../../../../assets/posts/haas.cps")),
    ("Tormach PathPilot", include_str!("../../../../assets/posts/tormach.cps")),
    ("LinuxCNC", include_str!("../../../../assets/posts/linuxcnc.cps")),
    ("Grbl 1.1", include_str!("../../../../assets/posts/grbl.cps")),
    ("FluidNC", include_str!("../../../../assets/posts/fluidnc.cps")),
    ("grblHAL", include_str!("../../../../assets/posts/grblhal.cps")),
    ("Mach4", include_str!("../../../../assets/posts/mach4.cps")),
];

/// One section, operation "Face", whose moves stand at these A and B angles.
fn stream(poses: [Option<[f64; 2]>; 3]) -> String {
    let param = |name: &str, value| cnc::Record::Param { name: name.into(), value };
    let mut records = vec![
        param("OperationName", json!("Face")),
        param("SpindleSpeed", json!(6000)),
        param("WorkOffset", json!("G54")),
        param("ClearancePlane", json!(40.0)),
        cnc::Record::Tool { number: 3, name: "EM".into() },
        cnc::Record::Section { begin: true },
    ];
    let at = [([0.0, 0.0, 30.0], None), ([0.0, 0.0, 10.0], Some(300.0)), ([20.0, 0.0, 10.0], Some(600.0))];
    for (([x, y, z], feed), pose) in at.into_iter().zip(poses) {
        records.push(cnc::Record::Move(cnc::MoveRec {
            kind: if feed.is_some() { MoveKind::Feed } else { MoveKind::Rapid },
            x,
            y,
            z,
            feed,
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: pose.map(|[a, b]| [a, b, 0.0]),
        }));
    }
    records.push(cnc::Record::Section { begin: false });
    cnc::serialize(&records)
}

fn about_x(angles: [f64; 3]) -> String {
    stream(angles.map(|a| Some([a, 0.0])))
}

/// The machine with each named rotary stated on the table (`Some(true)`), in
/// the head (`Some(false)`) or not at all.
fn post(script: &str, mch: &str, sides: &[(&str, Option<bool>)], stream: &str) -> engine::PostOutput {
    let mut m = parse_mch(mch).expect("a shipped machine parses");
    for (name, turns_part) in sides {
        m.axes.iter_mut().find(|a| a.name == *name).expect("the machine has the rotary").turns_part = *turns_part;
    }
    engine::run_with(script, &machine::mirror(&m), stream, &json!({ "Units": "mm" })).expect("post runs")
}

/// The A words of the program, comments left out.
fn a_words(program: &str) -> Vec<f64> {
    let blocks = program.lines().filter(|l| !l.starts_with('('));
    blocks.flat_map(str::split_whitespace).filter_map(|w| w.strip_prefix('A')?.parse().ok()).collect()
}

/// One refusal, by the rule of the head, and no A word but A0.
fn refused(name: &str, axis: &str, out: &engine::PostOutput) {
    let said = out.warnings.join("\n");
    let rule = format!(
        "has its {axis} axis in the head, so the part does not turn; the {name} post writes the positions of a part that a table turns; select a post for a tilting head (Fanuc or Doosan DNM) on a control with tool tip control (RTCP)"
    );
    for part in [rule.as_str(), "operation Face"] {
        assert!(said.contains(part), "{name}: no '{part}' in {said:?}\n{}", out.program);
    }
    assert_eq!(out.warnings.len(), 1, "{name}: one refusal for a program: {said}");
    let posted = a_words(&out.program);
    assert!(posted.iter().all(|a| a.abs() < 1e-9), "{name}: posted {posted:?}\n{}", out.program);
}

/// An index at the first move, one the other way, the face underneath, and
/// an A that turns inside the operation.
const TILTED: [[f64; 3]; 4] = [[90.0; 3], [-30.0; 3], [180.0; 3], [0.0, 0.0, 45.0]];

#[test]
fn a_tilted_move_on_an_a_in_the_head_is_refused_by_name() {
    for (name, script) in &POSTS[..3] {
        for angles in TILTED {
            refused(name, "A", &post(script, MICROARC, &[("A", Some(false))], &about_x(angles)));
        }
    }
    // Grbl 1.1 and FluidNC say "it does not turn the part" on their own machine
    // (grbl_indexed_a::refusals, fluidnc_a::refusals).
    let (name, script) = POSTS[5];
    let own = include_str!("../../../../assets/machines/grblhal-4axis.mch");
    refused(name, "A", &post(script, own, &[("A", Some(false))], &about_x([90.0; 3])));
}

/// The shipped machine of the issue, A and B in the head, as its file reads.
#[test]
fn each_post_for_a_table_refuses_the_tilt_head_5_axis_by_one_rule() {
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &[], &about_x([90.0; 3]));
        assert!(out.warnings.join("").contains("TILT-HEAD 5-AXIS"), "{name}: {:?}", out.warnings);
        refused(name, "A", &out);
        // A tilt that no A about X reaches is a tilt of the B.
        refused(name, "B", &post(script, TILT_HEAD, &[], &stream([Some([0.0, 30.0]); 3])));
    }
}

/// An A in the head beside a B on the table, and a tilt that only the B
/// makes: the part does turn, so the refusal does not say that it stands.
#[test]
fn a_tilt_of_the_table_b_is_not_refused_for_the_a_in_the_head() {
    let sides = [("A", Some(false)), ("B", Some(true))];
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &sides, &stream([Some([0.0, 30.0]); 3]));
        let said = out.warnings.join("\n");
        assert!(!out.warnings.is_empty(), "{name}: no table post writes this B\n{}", out.program);
        assert!(!said.contains("in the head"), "{name}: {said}");
        assert!(a_words(&out.program).iter().all(|a| a.abs() < 1e-9), "{name}:\n{}", out.program);
        // With the A in the tilt too, the A in the head is the reason.
        refused(name, "A", &post(script, TILT_HEAD, &sides, &stream([Some([20.0, 30.0]); 3])));
    }
}

/// A table A beside a B in the head: the A turns the part, so its tilt posts,
/// and only a tilt that needs the B is refused.
#[test]
fn a_b_in_the_head_refuses_the_tilt_that_needs_it() {
    let sides = [("A", Some(true)), ("B", Some(false))];
    for (name, script) in &POSTS[..2] {
        refused(name, "B", &post(script, TILT_HEAD, &sides, &stream([Some([0.0, 30.0]); 3])));
        let out = post(script, TILT_HEAD, &sides, &about_x([90.0; 3]));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert!(a_words(&out.program).contains(&90.0), "{name}: no A90\n{}", out.program);
    }
}

/// The control: a table posts each of them.
#[test]
fn the_same_moves_post_where_the_table_turns_the_part() {
    for (name, script) in &POSTS[..3] {
        for angles in TILTED {
            let out = post(script, MICROARC, &[("A", Some(true))], &about_x(angles));
            assert!(out.warnings.is_empty(), "{name}, {angles:?}: {:?}", out.warnings);
            let want = angles[2];
            assert!(a_words(&out.program).contains(&want), "{name}: no A{want}\n{}", out.program);
        }
    }
}

/// One refusal that asks what the rotary turns, and no A word but A0.
fn asked(name: &str, letter: &str, out: &engine::PostOutput) {
    let said = out.warnings.join("\n");
    let rule = format!(
        "does not state whether its rotary {letter} turns the part or tilts the head: load the machine again, or state it on the machine page"
    );
    assert!(said.contains(&rule), "{name}: no '{rule}' in {said:?}\n{}", out.program);
    assert_eq!(out.warnings.len(), 1, "{name}: one refusal for a program: {said}");
    let posted = a_words(&out.program);
    assert!(posted.iter().all(|a| a.abs() < 1e-9), "{name}: posted {posted:?}\n{}", out.program);
}

/// A machine that does not say what its rotary turns (a job saved before
/// #804): nobody can know which program is right, so each post asks. The
/// upright section is the table's program, word for word.
#[test]
fn a_rotary_that_does_not_state_what_it_turns_refuses_a_tilt() {
    for (name, script) in &POSTS[..3] {
        for angles in TILTED {
            asked(name, "A", &post(script, MICROARC, &[("A", None)], &about_x(angles)));
        }
        let on = |side| post(script, MICROARC, &[("A", side)], &about_x([0.0; 3]));
        assert!(on(None).warnings.is_empty(), "{name}: {:?}", on(None).warnings);
        assert_eq!(on(None).program, on(Some(true)).program, "{name}: upright");
    }
    // The posts that index an A only on the machine of their own model.
    let own = [
        (3, include_str!("../../../../assets/machines/grbl-4axis.mch")),
        (4, include_str!("../../../../assets/machines/fluidnc-4axis.mch")),
        (5, include_str!("../../../../assets/machines/grblhal-4axis.mch")),
    ];
    for (i, mch) in own {
        asked(POSTS[i].0, "A", &post(POSTS[i].1, mch, &[("A", None)], &about_x([90.0; 3])));
    }
    let neither = [("A", None), ("B", None)];
    for (name, script) in POSTS {
        asked(name, "A", &post(script, TILT_HEAD, &neither, &about_x([90.0; 3])));
        asked(name, "B", &post(script, TILT_HEAD, &neither, &stream([Some([0.0, 30.0]); 3])));
    }
}

/// Mach4 resolves its trunnion at the first section, an upright one too: a
/// tilt after it is judged all the same, and every rotary Mach4 commands on
/// a tilt (both A and C) is asked for, including A0 B30, A30 B0, A30 B30,
/// and a C turn. The machine that states all posts; upright posts on each.
#[test]
fn the_mach4_post_asks_after_an_upright_section_too() {
    let (name, script) = POSTS[6];
    let mch = include_str!("../../../../assets/machines/ac-trunnion-mach4.mch");
    let upright = about_x([0.0; 3]);
    let both = format!("{upright}{}", about_x([-30.0; 3]));
    let table = post(script, mch, &[], &both);
    assert!(table.warnings.is_empty(), "the control posts: {:?}", table.warnings);
    assert!(a_words(&table.program).iter().any(|a| a.abs() > 1.0), "{}", table.program);
    type Side = (&'static str, Option<bool>);
    let cases: [(&[Side], &str); 3] = [
        (&[("A", None)], "A"),
        (&[("C", None)], "C"),
        (&[("A", None), ("C", None)], "A"),
    ];
    for (sides, want) in cases {
        asked(name, want, &post(script, mch, sides, &both));
        let alone = post(script, mch, sides, &upright);
        assert_eq!(alone.program, post(script, mch, &[], &upright).program, "{sides:?}: upright posts as before");
        assert!(alone.warnings.is_empty(), "{sides:?}: {:?}", alone.warnings);
    }
    let c_turn = "; HSMW-CNC v1\nPARAM OperationName Face\nPARAM SpindleSpeed 6000\nPARAM WorkOffset G54\n\
                  PARAM ClearancePlane 40\nTOOL 3 EM\nSECTION\nRapid X 0 Y 0 Z 30000 A 0 B 0 C 90000\n\
                  Feed X 0 Y 0 Z 10000 A 0 B 0 C 90000 F 300000\nENDSECTION\n";
    for tilt in [
        stream([Some([0.0, 30.0]); 3]),
        stream([Some([30.0, 0.0]); 3]),
        stream([Some([30.0, 30.0]); 3]),
        stream([Some([0.0, -30.0]); 3]),
        c_turn.to_owned(),
    ] {
        let ctrl = post(script, mch, &[], &tilt);
        assert!(ctrl.warnings.is_empty() && ctrl.program.contains("G01"), "{:?}\n{}", ctrl.warnings, ctrl.program);
        for (sides, want) in cases {
            let out = post(script, mch, sides, &tilt);
            asked(name, want, &out);
            assert!(!out.program.contains("G01"), "{sides:?}: posted G01\n{}", out.program);
        }
        let head_a = post(script, mch, &[("A", Some(false))], &tilt);
        assert!(!head_a.warnings.is_empty() && !head_a.program.contains("G01"), "{}", head_a.program);
    }
}

/// The Haas A B trunnion turns the part by the part turn of the setup, not by
/// a tilt of the operation, and by solved moves in simultaneous 5-axis: the
/// same question for A, B, and both, before the table turns.
#[test]
fn the_haas_post_asks_before_the_trunnion_turns_a_setup() {
    let section = |turn: &str| {
        format!(
            "; HSMW-CNC v1\nPARAM OperationName Face\n{turn}TOOL 1 BALL6\nPARAM SpindleSpeed 8000\nSECTION\n\
             Rapid X 0 Y 0 Z 30000\nFeed X 0 Y 0 Z 2000 F 500000\nRapid X 0 Y 0 Z 30000\nENDSECTION\n"
        )
    };
    let turns = [
        section("PARAM PartTurn 0 -1 0 0.866025404 0 -0.5 0.5 0 0.866025404\nPARAM PartShift 0 0 0\n"), // Rx(30) Rz(90): tool A0 B30
        section("PARAM PartTurn 1 0 0 0 0.866025404 -0.5 0 0.5 0.866025404\nPARAM PartShift 0 0 0\n"),  // Rx(30): tool A30 B0
        section("PARAM PartTurn 0.707106781 -0.707106781 0 0.612372436 0.612372436 -0.5 0.353553391 0.353553391 0.866025404\nPARAM PartShift 0 0 0\n"), // Rx(30) Rz(45)
    ];
    let sim = crate::ab_trunnion_pass::haas_text(&crate::ac_trunnion_pass::stream("simultaneous 5-axis"));
    let table = crate::ab_trunnion_pass::trunnion("B", "tool_rh");
    let on = |mch: &serde_json::Value, stream: &str| {
        engine::run_with(POSTS[0].1, mch, stream, &json!({ "Units": "mm", "trunnionSetups": "index" }))
    };
    for turned in &turns {
        assert!(on(&table, turned).expect("post runs").warnings.is_empty(), "the control posts");
    }
    assert!(on(&table, &sim).expect("sim posts").warnings.is_empty(), "the sim control posts");
    for (drop, want) in [(&[0usize][..], "A"), (&[1usize][..], "B"), (&[0usize, 1][..], "A")] {
        let mut old = table.clone();
        for &i in drop {
            let rotary = old["kinematics"]["static"]["rotaries"][i].as_object_mut().expect("a rotary");
            assert!(rotary.remove("turnsPart").is_some(), "the machine states rotary {i}");
        }
        for turned in &turns {
            let out = on(&old, turned).expect("post runs");
            asked("Haas", want, &out);
            assert!(!out.program.contains("G01") && !out.program.contains("G1 "), "{}", out.program);
        }
        assert_eq!(on(&old, &section("")).expect("runs").program, on(&table, &section("")).expect("runs").program, "{drop:?}: upright");
        let sim_err = on(&old, &sim).expect_err("unstated rotary in simultaneous 5-axis must refuse").to_string();
        assert!(sim_err.contains(&format!("does not state whether its rotary {want} turns the part")), "{drop:?}: {sim_err}");
    }
}

/// An endless table B under a head A, posed at A60 B180 (tool axis A120):
/// the pose needs A, so Haas and Tormach PathPilot refuse it by name rather
/// than writing A120.
#[test]
fn an_a_head_above_a_b_table_refuses_a60_b180() {
    let pose = stream([Some([60.0, 180.0]); 3]);
    for (name, script) in &POSTS[..2] {
        let out = post(script, TILT_HEAD, &[("A", Some(false)), ("B", Some(true))], &pose);
        refused(name, "A", &out);
        assert!(!a_words(&out.program).iter().any(|a| a.abs() > 1.0), "{name}:\n{}", out.program);
        // The A that the post would write is asked for, not the B of the letters.
        asked(name, "A", &post(script, TILT_HEAD, &[("A", None), ("B", Some(true))], &pose));
        let ok = post(script, TILT_HEAD, &[("A", Some(true)), ("B", Some(true))], &pose);
        assert!(ok.warnings.is_empty() && a_words(&ok.program).contains(&120.0), "{name}: {:?}\n{}", ok.warnings, ok.program);
    }
}

/// A stream record that states only a B: the reader gives the script A0 and C0
/// with it, so it is the pose A0 B30. Each post refuses it, and names a B in
/// the head.
#[test]
fn a_b_only_tilt_without_a_is_refused() {
    let b_only = "; HSMW-CNC v1\nPARAM OperationName Face\nPARAM SpindleSpeed 6000\nPARAM WorkOffset G54\n\
                  PARAM ClearancePlane 40\nTOOL 3 EM\nSECTION\nRapid X 0 Y 0 Z 30000 B 30000\n\
                  Feed X 20000 Y 0 Z 10000 B 30000 F 300000\nENDSECTION\n";
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &[], b_only);
        refused(name, "B", &out);
        assert!(!out.program.split_whitespace().any(|w| w == "G1" || w == "G01"), "{name}:\n{}", out.program);
    }
    for (name, script) in &POSTS[..2] {
        let out = post(script, MICROARC, &[("A", Some(true))], b_only);
        assert!(!out.warnings.is_empty(), "{name}: expected refusal on B30");
        assert!(!out.program.split_whitespace().any(|w| w == "G1" || w == "G01"), "{name}:\n{}", out.program);
    }
}

#[test]
fn an_upright_section_posts_on_an_a_in_the_head() {
    for (name, script) in &POSTS[..3] {
        let on = |side| post(script, MICROARC, &[("A", Some(side))], &about_x([0.0; 3]));
        let out = on(false);
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert_eq!(out.program, on(true).program, "{name}: upright is the table's program");
    }
}

/// A 3-axis operation on the shipped machine is the program of a machine that
/// does not say where its rotaries stand.
#[test]
fn a_3_axis_operation_on_the_tilt_head_5_axis_is_unchanged() {
    for (name, script) in POSTS {
        let out = post(script, TILT_HEAD, &[], &stream([None; 3]));
        let unstated = post(script, TILT_HEAD, &[("A", None), ("B", None)], &stream([None; 3]));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        assert!(out.program.contains("G1"), "{name}: no cut\n{}", out.program);
        assert_eq!(out.program, unstated.program, "{name}");
    }
}
