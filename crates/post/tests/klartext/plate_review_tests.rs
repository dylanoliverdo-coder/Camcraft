//! #6547: the machinist's review of a posted plate program. One plunge of a peck
//! or deep drill is cycle 200; Q204 is the hop plane; a call of the tool that
//! is running writes no stop and no spindle or coolant toggle; the tip-height
//! stop is a post option; the program ends with the final retract; a repeated
//! position is not written. The stream is `cycles.cnc` (tool T3 in every
//! operation, flood off), changed where a test needs it.

use super::*;
use serde_json::json;

const CYCLES: &str = include_str!("cycles.cnc");

fn blocks(nc: &str) -> Vec<String> {
    nc.lines()
        .map(|l| match l.split_once(' ') {
            Some((n, rest)) if n.parse::<u32>().is_ok() => rest.to_string(),
            _ => l.trim().to_string(),
        })
        .collect()
}

fn count(nc: &str, word: &str) -> usize {
    blocks(nc).iter().filter(|b| *b == word).count()
}

/// The stream with the Peck operation made one plunge (Q at least the travel).
fn one_plunge(kind: &str) -> String {
    let from = "CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 4000 P 0 F 100000\n\
Plunge X 105000 Y 20000 Z 7000 F 100000\nRapid X 105000 Y 20000 Z 8000\n\
Plunge X 105000 Y 20000 Z 3000 F 100000\nRapid X 105000 Y 20000 Z 4000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\nRapid X 105000 Y 20000 Z 11000\n";
    assert!(CYCLES.contains(from), "the Peck operation of the stream");
    let to = if kind == "PECK" {
        "CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 24000 P 0 F 100000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\nRapid X 105000 Y 20000 Z 11000\n"
    } else {
        "CYCLE DEEP X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 24000 P 300 F 100000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\n"
    };
    CYCLES.replacen(from, to, 1)
}

#[test]
fn a_peck_that_is_one_plunge_posts_cycle_200() {
    let nc = post(MCH, &one_plunge("PECK"), &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    assert!(b.iter().any(|x| x == "CYCL DEF 200 DRILLING ~"), "{nc}");
    assert!(b.iter().any(|x| x == "CYCL CALL"), "{nc}");
    assert!(b.iter().any(|x| x == "Q202=+10 ~"), "the whole depth in one plunge: {nc}");
    assert!(!b.iter().any(|x| x.ends_with("R0 F100")), "no chain of L feeds: {nc}");
}

#[test]
fn a_deep_drill_that_is_one_plunge_posts_cycle_200_with_its_dwell() {
    let nc = post(MCH, &one_plunge("DEEP"), &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    assert!(b.iter().any(|x| x == "CYCL DEF 200 DRILLING ~"), "{nc}");
    assert!(b.iter().any(|x| x == "Q211=+0.3"), "the dwell at the depth: {nc}");
    assert!(!b.iter().any(|x| x.starts_with("CYCL DEF 9")), "{nc}");
}

#[test]
fn a_peck_with_several_plunges_stays_a_chain() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    assert!(!peck.contains("CYCL DEF 200"), "{nc}");
}

#[test]
fn the_cycle_retracts_to_the_hop_plane_and_the_post_writes_no_lift() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    // The stream lifts to Z12 (preset frame Z+7) over a hole that has R at Z11
    // and the entry at Z10: Q204 is 2, not the 1 of R.
    assert!(drill.contains("Q204=+2 ~"), "{drill}");
    // The second hole is reached at the hop plane; no lift is written after a call.
    let b = blocks(drill);
    let call = b.iter().position(|x| x == "CYCL CALL").unwrap();
    assert_eq!(b[call + 1], "L X+15 Y+5 Z+7 R0 FMAX", "{drill}");
    assert!(!b.iter().any(|x| x == "L X+5 Y+5 Z+7 R0 FMAX"), "{drill}");
}

#[test]
fn a_call_of_the_tool_that_is_running_writes_no_stop_and_no_toggle() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    // T3 in all three drilling operations: one TOOL CALL, one tip-height stop,
    // one spindle start; M9/M5 once at the end (the stream has no tool change).
    let first = nc.find("; OPERATION Drill").unwrap();
    let peck = nc.find("; OPERATION Peck").unwrap();
    let deep = nc.find("; OPERATION Deep").unwrap();
    let rigid = nc.find("; OPERATION Rigid tap").unwrap();
    for part in [&nc[peck..deep], &nc[deep..rigid]] {
        let mut b = blocks(part);
        // M9 and M5 before the next tool are written ahead of its operation comment.
        if part.as_ptr() == nc[deep..rigid].as_ptr() {
            assert_eq!(b[b.len() - 3..], ["M9", "M5", ""], "{nc}"); // "" is the next block number
            b.truncate(b.len() - 3);
        }
        assert!(!b.iter().any(|x| x.starts_with("TOOL CALL") || x == "M0" || x == "M3" || x == "M5" || x == "M9"), "{nc}");
        assert!(!b.iter().any(|x| x.contains("TIP HEIGHT")), "{nc}");
        assert_eq!(b[1], "L M140 MB MAX", "the retract stays: {nc}");
    }
    assert!(blocks(&nc[first..peck]).iter().any(|x| x == "TOOL CALL 3 Z S1500"));
}

#[test]
fn a_new_speed_of_the_same_tool_calls_it_again_without_the_tip_height_stop() {
    let stream = CYCLES.replacen("PARAM SpindleSpeed 1500\nPARAM WorkOffset 2\nPARAM OriginX 100\nPARAM OriginY 25\nPARAM OriginZ 5\nPARAM ClearancePlane 15\nPARAM RetractPlane 12\nPARAM TopOfStock 10\nPARAM StockXYLeft 80\nPARAM StockXYRight 120\nPARAM StockXYFront 10\nPARAM StockXYBack 40\nPARAM StockZTop 10\nPARAM StockZBottom -3\nPARAM Coolant off\nTOOL 3 DRILL-6\nSECTION\nRapid X 105000 Y 20000", "PARAM SpindleSpeed 2000\nPARAM WorkOffset 2\nPARAM OriginX 100\nPARAM OriginY 25\nPARAM OriginZ 5\nPARAM ClearancePlane 15\nPARAM RetractPlane 12\nPARAM TopOfStock 10\nPARAM StockXYLeft 80\nPARAM StockXYRight 120\nPARAM StockXYFront 10\nPARAM StockXYBack 40\nPARAM StockZTop 10\nPARAM StockZBottom -3\nPARAM Coolant off\nTOOL 3 DRILL-6\nSECTION\nRapid X 105000 Y 20000", 1);
    assert_ne!(stream, CYCLES);
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let peck = &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()];
    let b = blocks(peck);
    // The held M9 and M5 come before the operation comment.
    let before = blocks(&nc[..nc.find("; OPERATION Peck").unwrap()]);
    assert_eq!(before[before.len() - 3..], ["M9", "M5", ""], "{nc}"); // "" is the next block number
    assert_eq!(&b[1..3], ["TOOL CALL 3 Z S2000", "L M140 MB MAX"], "{nc}");
    assert!(!peck.contains("TIP HEIGHT") && !b.iter().any(|x| x == "M0"), "{nc}");
}

#[test]
fn the_tip_height_stop_of_a_new_tool_is_an_option_that_is_on_by_default() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    assert_eq!(count(&nc, "; CHECK ACTUAL TIP HEIGHT AND ENTIRE XY PATH"), 3, "{nc}");
    let on = post(MCH, CYCLES, &json!({"tipHeightStop": true})).unwrap();
    assert_eq!(on, nc);
    let off = post(MCH, CYCLES, &json!({"tipHeightStop": false})).unwrap();
    assert!(!off.contains("TIP HEIGHT"), "{off}");
    // The change stop of the quill stays: it is not the tip-height stop.
    assert_eq!(count(&off, "M0"), count(&nc, "M0") - 3, "{off}");
    assert!(off.contains("; THEN INSTALL TOOL 4"), "{off}");
}

#[test]
fn the_program_ends_with_the_final_retract() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let b = blocks(&nc);
    let n = b.len();
    assert_eq!(b[n - 5..], ["M9", "M5", "L M140 MB MAX", "M2", "END PGM CAMCRAFT MM"], "{nc}");
}

#[test]
fn a_repeated_position_is_not_written() {
    let nc = post(MCH, CYCLES, &Value::Null).unwrap();
    let b = blocks(&nc);
    for pair in b.windows(2) {
        assert!(!(pair[0] == pair[1] && pair[0].starts_with("L ")), "{nc}");
    }
    // The section start goes to Z+10 once: the stream's own rapid to that point is not written.
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    assert_eq!(blocks(drill).iter().filter(|x| x.contains("Z+10 R0 FMAX")).count(), 2, "{drill}");
}

/// The Peck operation with its own cycle record and chain (`chain` ends with the lines before the rapid to R).
fn peck_with(q: &str, chain: &str) -> String {
    let from = "CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q 4000 P 0 F 100000\n\
Plunge X 105000 Y 20000 Z 7000 F 100000\nRapid X 105000 Y 20000 Z 8000\n\
Plunge X 105000 Y 20000 Z 3000 F 100000\nRapid X 105000 Y 20000 Z 4000\n\
Plunge X 105000 Y 20000 Z 0 F 100000\nRapid X 105000 Y 20000 Z 11000\n";
    assert!(CYCLES.contains(from));
    CYCLES.replacen(from, &format!("CYCLE PECK X 105000 Y 20000 Z 0 R 11000 ENTRY 10000 Q {q} P 0 F 100000\n{chain}Rapid X 105000 Y 20000 Z 11000\n"), 1)
}

fn peck_part(nc: &str) -> &str {
    &nc[nc.find("; OPERATION Peck").unwrap()..nc.find("; OPERATION Deep").unwrap()]
}

#[test]
fn the_one_plunge_boundary_is_the_travel_from_r_to_the_depth() {
    let one = "Plunge X 105000 Y 20000 Z 0 F 100000\n";
    // The travel is 11 mm. Q equal to it, and Q within 1e-6 mm under it, are one plunge.
    for q in ["11000", "10999.9995"] {
        let nc = post(MCH, &peck_with(q, one), &Value::Null).unwrap();
        assert!(peck_part(&nc).contains("CYCL DEF 200 DRILLING ~"), "Q {q}: {nc}");
    }
    // 1 um under the travel is two plunges: the explicit chain, not a cycle.
    let two = "Plunge X 105000 Y 20000 Z 1 F 100000\nRapid X 105000 Y 20000 Z 1001\nPlunge X 105000 Y 20000 Z 0 F 100000\n";
    let nc = post(MCH, &peck_with("10999", two), &Value::Null).unwrap();
    assert!(!peck_part(&nc).contains("CYCL DEF 200"), "{nc}");
    assert!(peck_part(&nc).contains("Z-4.999 R0 F100"), "{nc}");
}

#[test]
fn a_hole_with_no_lift_above_r_keeps_q204_at_r() {
    // No rapid above R follows the first hole in its own column (the tool goes to the
    // next hole at R), so there is no HopZ: Q204 is R (1), and the last hole's lift
    // to the start height is its HopZ (Z15 - entry Z10 = 5).
    let stream = CYCLES
        .replacen(
            "Rapid X 105000 Y 30000 Z 11000\nRapid X 105000 Y 30000 Z 12000\nRapid X 115000 Y 30000 Z 12000\nRapid X 115000 Y 30000 Z 11000",
            "Rapid X 105000 Y 30000 Z 11000\nRapid X 115000 Y 30000 Z 11000",
            1,
        )
        .replacen(
            "Rapid X 115000 Y 30000 Z 11000\nRapid X 115000 Y 30000 Z 12000\nRapid X 115000 Y 30000 Z 15000",
            "Rapid X 115000 Y 30000 Z 11000\nRapid X 115000 Y 30000 Z 15000",
            1,
        );
    assert_ne!(stream, CYCLES);
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    let q204: Vec<_> = drill.lines().filter(|l| l.trim_start().starts_with("Q204=")).map(str::trim).collect();
    assert_eq!(q204, ["Q204=+1 ~", "Q204=+5 ~"], "{drill}");
    // The first hole's retract to R is the cycle's own: the next move goes to the next hole.
    let b = blocks(drill);
    let call = b.iter().position(|x| x == "CYCL CALL").unwrap();
    assert_eq!(b[call + 1], "L X+15 Y+5 Z+6 R0 FMAX", "{drill}");
}

#[test]
fn a_new_coolant_on_the_same_tool_stops_and_starts_the_spindle_again() {
    let at = CYCLES.find("PARAM OperationName Peck").unwrap();
    let stream = format!("{}{}", &CYCLES[..at], CYCLES[at..].replacen("PARAM Coolant off", "PARAM Coolant flood", 1));
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let before = blocks(&nc[..nc.find("; OPERATION Peck").unwrap()]);
    assert_eq!(before[before.len() - 3..], ["M9", "M5", ""], "{nc}");
    let b = blocks(peck_part(&nc));
    assert_eq!(&b[1..3], ["TOOL CALL 3 Z S1500", "L M140 MB MAX"], "{nc}");
    assert!(b.iter().any(|x| x == "M3") && b.iter().any(|x| x == "M8"), "{nc}");
    assert!(!b.iter().any(|x| x == "M0"), "no tip-height stop for the same tool: {nc}");
}

#[test]
fn a_note_between_sections_refuses_the_program_so_no_note_lands_beside_the_held_stop() {
    // A WARN record is the only note that reaches onComment between sections, and the
    // post's failOnWarning refuses the program: the held M9/M5 need no flush there.
    let between = CYCLES.replacen("ENDSECTION\nPARAM SetupName Setup1\nPARAM OperationName Peck", "ENDSECTION\nWARN a note\nPARAM SetupName Setup1\nPARAM OperationName Peck", 1);
    assert_ne!(between, CYCLES);
    let err = post(MCH, &between, &Value::Null).expect_err("a note record refuses the program");
    assert!(err.contains("a note"), "{err}");
}

#[test]
fn a_cycle_200_level_that_the_post_does_not_write_keeps_the_peck_a_chain() {
    let script = std::fs::read_to_string(recorded::repo().join("assets/posts/heidenhain-klartext.cps")).unwrap();
    let mch = machine::mirror(&parse_mch(MCH).unwrap());
    // Only the Peck operation: the whole stream with the other operations cut out.
    let full = peck_with("24000", "Plunge X 105000 Y 20000 Z 0 F 100000\n");
    let a = full.find("PARAM SetupName Setup1\nPARAM OperationName Peck").unwrap();
    let z = full.find("PARAM SetupName Setup1\nPARAM OperationName Deep").unwrap();
    let only = format!("{}{}", &full[..full.find("PARAM SetupName").unwrap()], &full[a..z]);
    let cycle = engine::run_with(&script, &mch, &only, &Value::Null).unwrap();
    assert!(cycle.program.contains("CYCL DEF 200"), "{}", cycle.program);
    // No profile that the post accepts has another level, so the script is told one.
    let other = script.replacen("  dialect = d;", "  d.drillC200 = \"base\";\n  dialect = d;", 1);
    assert_ne!(other, script);
    let chain = engine::run_with(&other, &mch, &only, &Value::Null).unwrap();
    assert!(chain.warnings.is_empty(), "{:?}", chain.warnings);
    assert!(!chain.program.contains("CYCL DEF 200") && chain.program.contains("Z-5 R0 F100"), "{}", chain.program);
}

#[test]
fn a_cutting_move_above_r_before_the_lift_keeps_q204_at_r_and_posts_the_moves() {
    // The probe of the #6563 review: a chamfer mill, cycle 200, then plunge, rapid to R,
    // a FEED above R and a rapid. The feed is not part of the cycle: no Q204 hop, and
    // the feed and the rapid are written as they are.
    let stream = CYCLES
        .replace("PARAM ToolKind drill\n", "PARAM ToolKind chamfer mill\n")
        .replacen(
            "Rapid X 105000 Y 30000 Z 11000\nRapid X 105000 Y 30000 Z 12000\nRapid X 115000 Y 30000 Z 12000",
            "Rapid X 105000 Y 30000 Z 11000\nFeed X 105000 Y 30000 Z 11500 F 100000\nRapid X 105000 Y 30000 Z 12000\nRapid X 115000 Y 30000 Z 12000",
            1,
        );
    assert_ne!(stream, CYCLES);
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let drill = &nc[nc.find("; OPERATION Drill").unwrap()..nc.find("; OPERATION Peck").unwrap()];
    assert!(drill.contains("Q204=+1 ~"), "{drill}");
    let b = blocks(drill);
    let call = b.iter().position(|x| x == "CYCL CALL").unwrap();
    assert_eq!(b[call + 1..call + 3], ["L X+5 Y+5 Z+6.5 R0 F100", "L X+5 Y+5 Z+7 R0 FMAX"], "{drill}");
}

#[test]
fn a_q204_retract_that_the_chain_does_not_make_refuses_by_name() {
    let script = std::fs::read_to_string(recorded::repo().join("assets/posts/heidenhain-klartext.cps")).unwrap();
    let mch = machine::mirror(&parse_mch(MCH).unwrap());
    // The script is told a hop that the chain never makes (Z+5 above R).
    let wrong = script.replacen("var hop = finite(p.HopZ)", "var hop = r + 5; var unused = finite(p.HopZ)", 1);
    assert_ne!(wrong, script);
    let err = engine::run_with(&wrong, &mch, CYCLES, &Value::Null).expect_err("an unmade Q204 retract refuses");
    assert!(err.to_string().contains("second set-up clearance Q204"), "{err}");
}

#[test]
fn a_floating_tap_after_a_rigid_tap_of_the_same_tool_starts_the_spindle_again() {
    // Cycle 207 runs the spindle itself: the next operation, tool, speed and coolant equal, writes M5/M9 and M3.
    let stream = CYCLES.replacen("TOOL 5 TAP-M6-FLOAT", "TOOL 4 TAP-M6", 1);
    assert_ne!(stream, CYCLES);
    let nc = post(MCH, &stream, &Value::Null).unwrap();
    let before = blocks(&nc[..nc.find("; OPERATION Floating tap").unwrap()]);
    assert_eq!(before[before.len() - 3..], ["M9", "M5", ""], "{nc}");
    let floating = blocks(&nc[nc.find("; OPERATION Floating tap").unwrap()..]);
    assert!(floating.iter().any(|x| x == "M3"), "{nc}");
}

#[test]
fn the_tip_height_option_is_declared_as_a_boolean_that_is_on() {
    use camcraft_post::post::options::{declared_options, OptionKind, OptionValue};
    let script = std::fs::read_to_string(recorded::repo().join("assets/posts/heidenhain-klartext.cps")).unwrap();
    let options = declared_options(&script).unwrap();
    assert_eq!(options.len(), 1, "{options:?}");
    assert_eq!(options[0].key, "tipHeightStop");
    assert!(matches!(options[0].kind, OptionKind::Boolean));
    assert_eq!(options[0].default, OptionValue::Bool(true));
}
