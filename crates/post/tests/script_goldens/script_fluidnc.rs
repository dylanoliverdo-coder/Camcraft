//! The `fluidnc.cps` script suite (#3192): the post binary on every recorded
//! edge-case stream (`recorded/streams/*.cnc`), its program or its named
//! refusal compared with the golden in `recorded/golden/fluidnc/`, and the
//! FluidNC dialect pins on the 3040 router machine. Provenance: original
//! tests of our own stream and the FluidNC post contract (#3192).
//!
//! Regenerate after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_goldens script_fluidnc::`
//!
//! Gate map (M4.4): covers assets/posts/fluidnc.cps,
//! assets/machines/fluidnc-3040.mch, camcraft_post::post::engine,
//! camcraft_post::post::cnc, the post binary.

use crate::recorded;

post_suite!("fluidnc.cps");

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

fn read(rel: &str) -> String {
    std::fs::read_to_string(recorded::repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Two sections on the 3040: a plunge with tool 1, then a peck-drilled
/// hole with tool 2 (a dwell at the bottom), so the post writes a tool
/// change and a drill chain.
fn two_tools() -> String {
    let mut s = String::new();
    s.push_str("PARAM SpindleSpeed 12000\nTOOL 1 FLAT\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nSECTION\n");
    s.push_str("Rapid 20000 10000 2000\nPlunge 20000 10000 -1000 F300000\nRapid 20000 10000 5000\nENDSECTION\n");
    s.push_str("PARAM SpindleSpeed 10000\nTOOL 2 DRILL\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nSECTION\n");
    s.push_str("Rapid X 30000 Y 10000 Z 2000\n");
    s.push_str("CYCLE DRILL X 30000 Y 10000 Z -6000 R 2000 ENTRY 0 Q 0 P 500 F 120000 AT 4\n");
    s.push_str("Plunge X 30000 Y 10000 Z -6000 F 120000\nRapid X 30000 Y 10000 Z 5000\nENDSECTION\n");
    s
}

fn post_on_3040(stream: &str) -> engine::PostOutput {
    let mch = parse_mch(&read("assets/machines/fluidnc-3040.mch")).expect("the 3040 machine reads");
    engine::run(&read("assets/posts/fluidnc.cps"), &machine::mirror(&mch), stream).expect("the post runs")
}

/// The words of a line outside its comments, upper case.
fn words(line: &str) -> Vec<String> {
    let code: String = line.split('(').next().unwrap_or("").split(';').next().unwrap_or("").to_string();
    code.split_whitespace().map(|w| w.to_ascii_uppercase()).collect()
}

#[test]
fn fluidnc_header_says_not_verified_on_a_machine() {
    let out = post_on_3040(&two_tools());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let head: Vec<&str> = out.program.lines().take(3).collect();
    // The machine's model, its parentheses cleaned out of the comment.
    assert_eq!(head[0], "(3040 router FluidNC)", "{}", out.program);
    assert_eq!(head[1], "(FLUIDNC POST - NOT VERIFIED ON A MACHINE)", "{}", out.program);
    assert_eq!(head[2], "G21 G17 G90 G91.1 G94 G40 G80", "{}", out.program);
}

#[test]
fn fluidnc_tool_change_is_a_stop_without_m6() {
    let out = post_on_3040(&two_tools());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    // The first tool is loaded before the start; the second is one M0 stop.
    assert!(p.contains("(LOAD T1 AND SET Z ZERO BEFORE THE START)"), "{p}");
    assert_eq!(p.lines().filter(|l| *l == "M0").count(), 1, "{p}");
    let lines: Vec<&str> = p.lines().collect();
    let note = lines.iter().position(|l| *l == "(TOOL CHANGE - LOAD T2 - SET Z ZERO - RESUME)").expect("the T2 note");
    assert_eq!(lines[note + 1], "M0", "{p}");
    // The spindle is stopped and Z is up before the stop.
    let m5 = lines[..note].iter().rposition(|l| *l == "M5").expect("M5 before the stop");
    assert!(lines[m5..note].iter().any(|l| l.starts_with("G0 Z")), "{p}");
    for l in &lines {
        let w = words(l);
        assert!(!w.iter().any(|w| w == "M6"), "no M6 on a machine with no tool changer: {l}");
        assert!(!w.iter().any(|w| w.starts_with('T')), "no T word: {l}");
        assert!(!w.iter().any(|w| w.starts_with('H') || w == "G43" || w == "G49"), "no tool length word: {l}");
    }
}

#[test]
fn fluidnc_drill_cycle_posts_as_plain_moves_and_a_g4_dwell() {
    let out = post_on_3040(&two_tools());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    for l in p.lines() {
        let w = words(l);
        assert!(!w.iter().any(|w| w.starts_with("G8") && w != "G80"), "no canned cycle word: {l}");
        assert!(!w.iter().any(|w| w == "G98" || w == "G99"), "no cycle return word: {l}");
    }
    let lines: Vec<&str> = p.lines().collect();
    let bottom = lines.iter().position(|l| *l == "G1 X30 Y10 Z-6 F120").expect("the plunge to the bottom");
    assert_eq!(lines[bottom + 1], "G4 P0.5", "{p}");
}

#[test]
fn fluidnc_refuses_spindle_rpm_over_the_3040_maximum() {
    let out = post_on_3040(&two_tools().replace("SpindleSpeed 12000", "SpindleSpeed 30000"));
    assert!(out.warnings.iter().any(|w| w.contains("spindle rpm over machine maximum")), "{:?}", out.warnings);
}

#[test]
fn fluidnc_refuses_tapping_and_control_compensation_by_name() {
    let tap = "PARAM SpindleSpeed 500\nTOOL 3 TAP\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nSECTION\n\
        Rapid X 30000 Y 10000 Z 2000\nCYCLE TAP X 30000 Y 10000 Z -6000 R 2000 ENTRY 0 Q 0 P 0 F 750000 AT 1\n\
        Feed X 30000 Y 10000 Z -6000 F 750000\nFeed X 30000 Y 10000 Z 2000 F 750000\nENDSECTION\n";
    let out = post_on_3040(tap);
    assert!(out.warnings.iter().any(|w| w.contains("tapping") && w.contains("FluidNC")), "{:?}", out.warnings);
    let comp = "PARAM SpindleSpeed 12000\nTOOL 1 FLAT\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nSECTION\n\
        Rapid X 20000 Y 10000 Z 2000\nPlunge X 20000 Y 10000 Z -1000 F 300000\nCOMP LEFT 3000\n\
        Feed X 30000 Y 10000 Z -1000 F 300000\nENDSECTION\n";
    let out = post_on_3040(comp);
    assert!(out.warnings.iter().any(|w| w.contains("G41/G42") && w.contains("FluidNC")), "{:?}", out.warnings);
}

#[test]
fn fluidnc_lifts_in_the_work_offset_on_a_machine_with_no_safe_retract() {
    // The 3040 states no safe_retract: no homing is assumed, so the lift
    // is a work-offset G0 Z to the proven clearance, never G53 G0 Z0.
    let out = post_on_3040(&two_tools());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(!out.program.contains("G53"), "{}", out.program);
    let lines: Vec<&str> = out.program.lines().collect();
    assert_eq!(lines[lines.len() - 2], "G0 Z25", "{}", out.program);
    assert_eq!(lines[lines.len() - 1], "M30", "{}", out.program);
}

fn post_on_3040_with(stream: &str, options: serde_json::Value) -> engine::PostOutput {
    let mch = parse_mch(&read("assets/machines/fluidnc-3040.mch")).expect("the 3040 machine reads");
    engine::run_with(&read("assets/posts/fluidnc.cps"), &machine::mirror(&mch), stream, &options).expect("the post runs")
}

/// #6663: the "Tool change" option set to T M6. Each tool, the first
/// included, is one `T<n> M6` block with Z up before it, and no `M0` and
/// no new-Z-zero note: the controller (manual ATC, changer, macro or
/// spindle select) does the change.
#[test]
fn fluidnc_m6_option_writes_t_m6_for_each_tool_after_a_lift() {
    let out = post_on_3040_with(&two_tools(), serde_json::json!({ "toolChange": "m6" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let p = &out.program;
    let lines: Vec<&str> = p.lines().collect();
    for t in ["T1", "T2"] {
        let at = lines.iter().position(|l| *l == format!("{t} M6")).unwrap_or_else(|| panic!("{t} M6: {p}"));
        assert_eq!(lines[at - 1], "G0 Z25", "Z up before {t} M6: {p}");
        assert!(lines[at + 1].ends_with("M3"), "the spindle starts after {t} M6: {p}");
    }
    assert_eq!(lines.iter().filter(|l| words(l).iter().any(|w| w == "M6")).count(), 2, "{p}");
    for l in &lines {
        assert!(!words(l).iter().any(|w| w == "M0"), "no M0 from the post with T M6: {l}");
        assert!(!l.contains("SET Z ZERO") && !l.contains("LOAD T"), "no manual-change note with T M6: {l}");
    }
}

/// #6663 with #3445: a tool that stays in the spindle gets no second M6.
#[test]
fn fluidnc_m6_option_writes_no_second_m6_for_the_same_tool() {
    let sec = "PARAM SpindleSpeed 12000\nTOOL 1 FLAT\nPARAM ClearancePlane 25\nPARAM RetractPlane 5\nSECTION\n\
        Rapid 20000 10000 2000\nPlunge 20000 10000 -1000 F300000\nRapid 20000 10000 5000\nENDSECTION\n";
    let out = post_on_3040_with(&sec.repeat(2), serde_json::json!({ "toolChange": "m6" }));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.program.lines().filter(|l| *l == "T1 M6").count(), 1, "{}", out.program);
}

/// #6663: the option is declared, and its default is the M0 stop, so a
/// post without the option is the program the goldens pin.
#[test]
fn fluidnc_tool_change_option_defaults_to_the_m0_stop() {
    let schema = camcraft_post::post::options::declared_options(&read("assets/posts/fluidnc.cps")).expect("the schema reads");
    let opt = schema.iter().find(|o| o.key == "toolChange").expect("toolChange is declared");
    assert_eq!(opt.default, camcraft_post::post::options::OptionValue::Str("m0".into()), "{opt:?}");
    let camcraft_post::post::options::OptionKind::Enum { choices } = &opt.kind else { panic!("an enum: {opt:?}") };
    assert_eq!(choices.len(), 2, "{opt:?}");
    let default = post_on_3040(&two_tools()).program;
    let stated = post_on_3040_with(&two_tools(), serde_json::json!({ "toolChange": "m0" })).program;
    assert_eq!(default, stated);
}

/// #6663 review: with T M6, a machining `TOOL 0` is refused by name, a
/// counted warning that blocks the post. FluidNC's manual ATC reads
/// `T0 M6` as a tool unload and a reset of the length offset, so the
/// post writes no `T0 M6` before a spindle start and a cut.
#[test]
fn fluidnc_m6_option_refuses_tool_zero() {
    let stream = two_tools().replacen("TOOL 1 FLAT", "TOOL 0 FLAT", 1);
    let out = post_on_3040_with(&stream, serde_json::json!({ "toolChange": "m6" }));
    assert!(
        out.warnings.iter().any(|w| w.contains("tool number 0") && w.contains("T M6")),
        "{:?}",
        out.warnings
    );
    assert!(!out.program.lines().any(|l| l.trim() == "T0 M6"), "{}", out.program);
    assert_eq!(out.program.lines().filter(|l| l.trim() == "T2 M6").count(), 1, "{}", out.program);
}

/// #6663 review: the same `TOOL 0` refusal through the standalone post
/// binary. The binary names the refusal as a counted warning on stderr,
/// and the program it writes has no `T0 M6`.
#[test]
fn fluidnc_m6_option_refuses_tool_zero_in_the_post_binary() {
    let dir = std::env::temp_dir().join(format!("camcraft_fluidnc_t0_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let input = dir.join("input.cnc");
    let output = dir.join("output.nc");
    std::fs::write(&input, two_tools().replacen("TOOL 1 FLAT", "TOOL 0 FLAT", 1)).expect("stream");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_post"))
        .arg("--machine")
        .arg(recorded::repo().join("assets/machines/fluidnc-3040.mch"))
        .arg("--option")
        .arg("toolChange=m6")
        .arg(recorded::repo().join("assets/posts/fluidnc.cps"))
        .arg(&input)
        .arg(&output)
        .output()
        .expect("run post");
    let written = std::fs::read_to_string(&output).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("warning: tool number 0") && stderr.contains("T M6"), "{stderr}");
    assert!(!written.lines().any(|l| l.trim() == "T0 M6"), "{written}");
}
