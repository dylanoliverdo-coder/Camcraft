//! #714. Shipped grblHAL A-table data, the stream's tool frame and its refusals.
//! Provenance: CamCraft's pose convention and the public references in the decision record.

use super::{cps, generic, post};
use camcraft_app::machine::parse_mch;
use camcraft_app::post::{engine, machine};
use serde_json::{Value, json};

const INDEXED: &str = include_str!("indexed.cnc");
const INDEX: &str = "A 90000 B 0 C 0";

fn table() -> Value {
    let text =
        camcraft_app::posting::builtin_machine_text("grblHAL 4-axis").expect("shipped machine");
    machine::mirror(&parse_mch(text).expect("four-axis machine mounts"))
}

fn refused(machine: &Value, stream: &str, reason: &str) -> String {
    let out = engine::run(&cps(), machine, stream).expect("script runs");
    assert!(
        out.warnings.iter().any(|w| w.contains(reason)),
        "{:?}",
        out.warnings
    );
    out.program
}

#[test]
fn indexed_a_uses_the_stream_origin_and_holds_the_turned_frame() {
    assert_eq!(post(&table(), INDEXED), include_str!("indexed.nc"));
    let modal = INDEXED.replace("F 400000 A 90000 B 0 C 0", "F 400000");
    assert_eq!(post(&table(), &modal), include_str!("indexed.nc"));
    let underside = post(&table(), &INDEXED.replace(INDEX, "A 0 B 180000 C 0"));
    assert!(
        underside.contains("G0 A180\nG0 X2 Y15\nG0 X2 Y15 Z-7\nG1 X3 Y-3 Z-11 F400"),
        "{underside}"
    );
}

#[test]
fn first_upright_cycle_returns_a_to_zero_before_xy() {
    let stream = format!(
        "{INDEXED}PARAM SectionMode 3-axis\nPARAM ClearancePlane 45\nPARAM SpindleSpeed 8000\nSECTION\nCYCLE DRILL X 15000 Y 22000 Z 28000 R 32000 F 100000\nENDSECTION\n"
    );
    let nc = post(&table(), &stream);
    assert!(
        nc.contains("G53 G0 Z0\nG0 A0\nG0 X5 Y2\nG99\nG81 X5 Y2 Z-2 R2 F100"),
        "{nc}"
    );
}

#[test]
fn first_indexed_feed_uses_only_the_current_sections_stated_start() {
    let stream = INDEXED
        .replace("Rapid X", "Feed X")
        .replace("Z 37000 A", "Z 37000 F 200000 A");
    let start = "PARAM StartX 14\nPARAM StartY 25\nPARAM StartZ 36\n";
    let good = format!("{start}{stream}");
    let nc = post(&table(), &good);
    assert!(
        nc.contains("G0 A90\nG0 X4 Y6\nG1 Z-5 F200\nG1 X2 Y7 Z15 F200"),
        "{nc}"
    );
    for incomplete in [
        "",
        "PARAM StartX 14\nPARAM StartY 25\n",
        "PARAM StartY 25\nPARAM StartZ 36\n",
    ] {
        let nc = refused(
            &table(),
            &format!("{good}{incomplete}{stream}"),
            "stated StartX, StartY and StartZ",
        );
        assert_eq!(nc.matches("G0 X4 Y6\n").count(), 1, "{nc}");
    }
}

#[test]
fn explicit_half_turns_keep_their_sign_and_full_turns_are_refused() {
    let minus = post(&table(), &INDEXED.replace(INDEX, "A -180000 B 0 C 0"));
    assert!(minus.contains("G0 A-180\n"), "{minus}");
    for stream in [
        INDEXED.replace(INDEX, "A 450000"),
        INDEXED.replace("F 400000 A 90000", "F 400000 A 450000"),
    ] {
        let nc = refused(&table(), &stream, "wrapped absolute rotary angle A450");
        assert!(!nc.contains("G1 X3 Y11 Z-3"), "{nc}");
    }
}

#[test]
fn a_rotary_endpoint_with_omitted_z_requires_a_known_modal_z() {
    use camcraft_app::post::cnc;
    let unknown = INDEXED.replace("Z 37000 ", "");
    for prefix in ["", "Rapid X 0 Y 0\n"] {
        let err = cnc::parse(&format!("{prefix}{unknown}")).expect_err("rotary Z is unknown");
        assert!(
            err.to_string()
                .contains("rotary move without Z or a known modal Z"),
            "{err}"
        );
    }
    for prefix in ["PARAM StartZ 37\n", "START 0 0 37000\n"] {
        assert_eq!(
            post(&table(), &format!("{prefix}{unknown}")),
            include_str!("indexed.nc")
        );
    }
}

#[test]
fn a_three_axis_machine_refuses_every_explicit_rotary_pose() {
    for pose in [INDEX, "A 0 B 0 C 0"] {
        let nc = refused(
            &generic(),
            &INDEXED.replace(INDEX, pose),
            "tilted move - grblHAL post has no RTCP output",
        );
        assert!(
            !nc.lines()
                .any(|l| l.starts_with("G0 A") || l.starts_with("G1 ")),
            "{nc}"
        );
    }
}

#[test]
fn an_index_cannot_reuse_the_z_before_a_cycle_or_probe_move() {
    use camcraft_app::post::cnc;
    let index = "Rapid X 1000 Y 2000 A 90000\n";
    for boundary in [
        "CYCLE DRILL X 0 Y 0 Z -3000 R 2000 F 100000",
        "; CYCLE DRILL X 0 Y 0 Z -3000 R 2000 F 100000",
        "TOUCH 0 0 0 EXPECT 0 0 2000 F 100000 M -",
        "RETREAT 0 0 1000 EXPECT 0 0 3000 F 100000",
        "GUARD 0 0 1000 F 100000",
        "GUARD 0 0 1000 F 100000\nPARAM StartZ 37",
    ] {
        let before = format!("Rapid X 0 Y 0 Z 37000\n{boundary}\n");
        let err = cnc::parse(&format!("{before}{index}")).expect_err("stale rotary Z");
        assert!(
            err.to_string()
                .contains("rotary move without Z or a known modal Z"),
            "{boundary}: {err}"
        );
        let established = format!("{before}Rapid X 0 Y 0 Z 3000\n{index}");
        let records = cnc::parse(&established).expect("the new absolute endpoint establishes Z");
        assert!(
            matches!(records.last(), Some(cnc::Record::Move(m)) if m.z == 3.0),
            "{boundary}: {records:?}"
        );
    }
}

#[test]
fn unreachable_tilt_and_out_of_travel_index_are_named() {
    let nc = refused(
        &table(),
        &INDEXED.replace(INDEX, "A 0 B 30000 C 0"),
        "cannot reach this tilt",
    );
    assert!(!nc.contains("G0 A"), "{nc}");
    let mut limited = table();
    limited["kinematics"]["static"]["rotaries"][0]["travel"] = json!([-30, 89.9999]);
    let nc = refused(&limited, INDEXED, "outside the stated grblHAL A travel");
    assert!(!nc.contains("G0 A"), "{nc}");
}

#[test]
fn a_calibrated_indexer_refuses_angles_between_its_steps() {
    let mut m = table();
    m["kinematics"]["static"]["rotaries"][0]["resolution"] = json!(1.0);
    let between = INDEXED.replace(INDEX, "A 30400");
    let nc = refused(&m, &between, "cannot be indexed at the stated A resolution");
    assert!(!nc.contains("G0 A"), "{nc}");
    assert!(post(&m, &INDEXED.replace(INDEX, "A 30000")).contains("G0 A30\n"));
}

#[test]
fn wrapping_refuses_both_stated_and_changing_angles() {
    let mode = INDEXED.replace("3+2 indexed", "simultaneous 5-axis");
    let change = INDEXED.replace("F 400000 A 90000", "F 400000 A 75000");
    for stream in [mode, change] {
        let nc = refused(
            &table(),
            &stream,
            "grblHAL wrapping has no verified coordinate and feed contract",
        );
        assert!(
            !nc.contains("G0 A75")
                && !nc.contains("G93")
                && !nc.lines().any(|l| l.starts_with("G1 ")),
            "{nc}"
        );
    }
}

#[test]
fn indexed_arcs_and_cycles_refuse_before_their_upright_handlers() {
    let feed = "Feed X 13000 Y 23000 Z 41000 F 400000 A 90000 B 0 C 0";
    for (record, reason) in [
        (
            "Arc CW X 12000 Y 5000 Z 37000 F 400000 A 90000 B 0 C 0 I 12000 J 5000",
            "indexed arc",
        ),
        (
            "CYCLE DRILL X 12000 Y 5000 Z -3000 R 2000 F 100000",
            "indexed canned cycle",
        ),
    ] {
        let nc = refused(&table(), &INDEXED.replace(feed, record), reason);
        assert!(
            !nc.lines()
                .any(|l| l.starts_with("G2 ") || l.starts_with("G81 ")),
            "{nc}"
        );
    }
}

#[test]
fn index_requires_a_homed_retract_and_the_supported_table() {
    let mut unhomed = table();
    unhomed["safeRetractZ"] = Value::Null;
    assert!(
        !refused(&unhomed, INDEXED, "requires a homed machine Z safe_retract").contains("G0 A")
    );
    let mut head = table();
    head["kinematics"]["static"]["rotaries"][0]["turnsPart"] = json!(false);
    assert!(!refused(&head, INDEXED, "has its A axis in the head").contains("G0 A")); // #9864
}
