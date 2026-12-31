//! #9060: the tool length in the machine checks and in the picture. The
//! spindle nose is one whole tool length over the tip, a Z reference move
//! states the nose and not the tip, and a tool with no stated length is
//! named, not guessed.
//!
//! Gate map: covers camcraft-simview src/check/gauge.rs,
//! src/check/model.rs, src/check/mechanical.rs and src/playback.rs.
//!
//! Provenance: our own invented gantry (`urdf_mill`: its bed top is at
//! machine Z-5, its Z stops are -100 and 400) and our own programs.

use std::collections::BTreeMap;

use camcraft_gcode::{DReading, Dialect};
use camcraft_sim::geometry::Point3;
use camcraft_simview::check::args::{parse, Parsed, ToolSpec};
use camcraft_simview::check::{gauge, program as nc};
use camcraft_simview::play_seed::seed;
use camcraft_simview::playback::Playback;

use super::urdf_mill::{mch, Mill, URDF, URDF_BLOCK};
use super::{at, check, program, text, tmp, tree_mch, STOCK};

/// A stock deep enough for the cut to Z-60.
const DEEP: &str = "-40,-20,-80,40,20,0";

fn run(name: &str, body: &str, tools: &str, z: &str) -> String {
    let m = Mill::new(name);
    let (nc, post, mch) = (tmp(&format!("gauge-{name}.nc"), body), at("assets/posts/fanuc.cps"), m.path("mill.mch"));
    let wcs = format!("G54=0,0,{z}");
    let out = text(&check(&[&nc, "--post", &post, "--machine", &mch, "--stock", DEEP, "--tools", tools, "--wcs", &wcs, "--start", "-30,0,20"]));
    assert!(out.contains("result: "), "the run judges:\n{out}");
    out
}

#[test]
fn the_length_of_the_tool_decides_a_machine_collision() {
    // Line 12 feeds to work Z-60: the tip at machine Z-80. The nose of a
    // 70 mm tool is at Z-10, in the bed; of a 90 mm tool at Z10, clear.
    let body = program("G1 Z-60. F300.\n");
    let short = run("short", &body, "T1=10:flute=20:holder=40x50:center-cut", "-20");
    assert!(short.contains("FAIL        machine model: line 12: the body of link spindle meets link bed"), "{short}");
    let long = run("long", &body, "T1=10:flute=20:shank=10x20:holder=40x50:center-cut", "-20");
    assert!(long.contains("PASS        machine model: "), "the shank counts too:\n{long}");
}

#[test]
fn the_length_of_the_tool_decides_the_two_z_stops() {
    // The upper stop is 400: the tip at Z360 needs the nose at Z430 or Z390.
    let over = run("over", &program(""), "T1=10:flute=20:holder=40x50:center-cut", "350");
    assert!(over.contains("FAIL        mechanical limits: line 8: axis Z (URDF joint z_ram): the joint value 440 mm is past"), "{over}");
    assert!(over.contains("(at machine X-30.000 Y0.000 Z440.000)") || over.contains("Z440.000"), "the position is the slide's:\n{over}");
    let fits = run("fits", &program(""), "T1=10:flute=5:holder=40x10:center-cut", "350");
    assert!(fits.contains("PASS        mechanical limits: "), "{fits}");
    // The lower stop is -100: the tip at Z-122 is past it, the nose at Z-52 is not.
    let low = run("low", &program(""), "T1=10:flute=20:holder=40x50:center-cut", "-120");
    assert!(low.contains("PASS        mechanical limits: "), "{low}");
}

#[test]
fn a_z_reference_move_states_the_nose_and_not_the_tip() {
    // To the upper stop at Z400 with each tool, then over X and Y there.
    let body = program("G53 G0 Z400.\nG0 X0. Y0.\n");
    for (name, tools) in [("ref-short", "T1=10:flute=20:holder=40x50:center-cut"), ("ref-long", "T1=10:flute=20:holder=40x150:center-cut")] {
        let out = run(name, &body, tools, "-20");
        assert!(out.contains("PASS        mechanical limits: "), "{name}:\n{out}");
        assert!(!out.contains("states the Z of the spindle nose"), "the URDF model has the stop:\n{out}");
    }
    let past = run("ref-past", &program("G53 G0 Z401.\n"), "T1=10:flute=20:holder=40x50:center-cut", "-20");
    assert!(past.contains("FAIL        mechanical limits: line 12: axis Z (URDF joint z_ram): the joint value 401 mm is past"), "{past}");
}

#[test]
fn each_tool_of_a_program_has_its_own_length() {
    let body = program("G0 Z10.\nT2 M6\nG43 H2\nS8000 M3\nG0 X30. Y0. Z10.\nG1 Z-60. F300.\n");
    let tools = "T1=10:flute=20:holder=40x50:center-cut,T2=10:flute=70:holder=40x50:center-cut";
    let out = run("two", &body, tools, "-20");
    assert!(out.contains("PASS        machine model: "), "the longer T2 is clear:\n{out}");
    let tools = "T1=10:flute=70:holder=40x50:center-cut,T2=10:flute=20:holder=40x50:center-cut";
    let out = run("two-swapped", &body, tools, "-20");
    assert!(out.contains("FAIL        machine model: line 17: "), "the shorter T2 is not:\n{out}");
}

#[test]
fn a_tool_with_no_stated_length_is_named_and_only_z_is_left_out() {
    let body = program("G0 Z10.\nG0 X270.\n");
    for tools in ["T1=10", "T1=10:flute=20:center-cut", "T1=10:holder=40x50"] {
        // The tip goes down to machine Z-105, past the lower stop at -100: the
        // nose is higher, so that says nothing of the slide.
        let out = run("none", &body, tools, "-101");
        let why = "T1: the T map states no whole length (flute=, holder=): the height of the spindle over the tip is not known";
        assert!(out.contains(&format!("NOT JUDGED  machine model: lines 8-13: {why}")), "{tools}:\n{out}");
        assert!(out.contains(&format!("NOT JUDGED  mechanical limits: lines 8-13: {why}; a tip that is not past the upper stop is not judged on Z")), "{tools}:\n{out}");
        // The X stop at 250 is still judged, and no Z stop is.
        assert!(out.contains("FAIL        mechanical limits: line 13: axis X (URDF joint x_rail): the joint value 270 mm"), "{tools}:\n{out}");
        assert!(!out.contains("axis Z (URDF joint z_ram): the joint value"), "{tools}:\n{out}");
    }
    let inside = run("none-inside", &program(""), "T1=10", "50");
    assert!(!inside.contains("PASS        mechanical limits"), "a Z that is not judged is no pass:\n{inside}");
}

fn spec(flute: f64, holder: f64) -> ToolSpec {
    ToolSpec { diameter: 10.0, ball: false, probe: false, flute: Some(flute), shank: None, holder: Some((40.0, holder)), center_cut: None, flat: false, corner: None, point: None, form: false }
}

/// The Z of the end of each move of `body` (tip, work frame, `G54` at
/// machine Z-500), each with its line, with T1 70 mm and T2 100 mm long.
fn ends(body: &str, origin: bool) -> Vec<(usize, f64, f64)> {
    let wcs = if origin { BTreeMap::from([(1, [0.0, 0.0, -500.0])]) } else { BTreeMap::new() };
    settled(body, &wcs).expect("the program parses")
}

/// [`ends`] with the offsets `wcs`, or the refusal of the reader. D1 is a cutter radius of 5 mm.
fn settled(body: &str, wcs: &BTreeMap<u8, [f64; 3]>) -> Result<Vec<(usize, f64, f64)>, String> {
    let text = format!("G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nS1000 M3\nG0 X0. Y0. Z10.\n{body}M30\n");
    let mut p = nc::read_with(&text, Dialect::fanuc(), wcs, None, &[], None, Some((DReading::Radius, &[(1, 5.0)])))?;
    let tools = BTreeMap::from([(1, spec(20.0, 50.0)), (2, spec(20.0, 80.0))]);
    gauge::settle(&mut p, &tools);
    Ok(p.sections.iter().flat_map(|s| s.lines.iter().zip(&s.moves).map(|(l, m)| (*l, m.from.z, m.to.z))).filter(|(l, ..)| *l > 5).collect())
}

#[test]
fn the_tip_of_a_z_reference_move_is_one_length_under_the_gauge_line() {
    // Machine Z0 is work Z500, and the tip of T1 is 70 mm under it.
    for home in ["G53 G0 Z0.\n", "G91 G28 Z0.\nG90\n", "G91 G30 Z0.\nG90\n"] {
        let at = ends(home, true);
        assert_eq!(at.last().map(|m| m.2), Some(430.0), "{home}: {at:?}");
        assert_eq!(at.first().map(|m| m.1), Some(10.0), "the move starts at a tip: {home}: {at:?}");
    }
    // It stays there along X and Y, and a Z word of the program ends it.
    let at = ends("G53 G0 Z0.\nG0 X5.\nG0 X9. Z10.\nG0 X0.\n", true);
    assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 430.0), (8, 430.0, 10.0), (9, 10.0, 10.0)]);
    // The intermediate point of a G28 is a tip; its end is not.
    let at = ends("G28 Z50.\n", true);
    assert_eq!(at, [(6, 10.0, 50.0), (6, 50.0, 430.0)]);
    // An increment from the gauge line stays on it.
    let at = ends("G53 G0 Z0.\nG91 G0 Z-20.\nG90 G0 Z10.\n", true);
    assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 410.0), (8, 410.0, 10.0)]);
    // X and Y references do not touch Z.
    assert_eq!(ends("G53 G0 X0. Y3.\n", true), [(6, 10.0, 10.0)]);
}

#[test]
fn the_middle_of_a_helix_from_the_gauge_line_is_between_the_two_tips() {
    // #9309: the tip of T1 starts at 430, so the middle of the turn to Z300 is at 365, not at 400.
    for g in ["G2", "G3"] {
        let at = ends(&format!("G53 G0 Z0.\n{g} X0. Y0. Z300. I5. J0. F500.\nG0 Z310.\n"), true);
        assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 365.0), (7, 365.0, 300.0), (8, 300.0, 310.0)], "{g}");
    }
    for home in ["G91 G28 Z0.\nG90\n", "G91 G30 Z0.\nG90\n"] {
        let at = ends(&format!("{home}G2 X0. Y0. Z300. I5. J0. F500.\n"), true);
        assert_eq!(at.iter().rev().take(2).copied().collect::<Vec<_>>(), [(8, 365.0, 300.0), (8, 430.0, 365.0)], "{home}: {at:?}");
    }
    // From a tip, and by an increment along the gauge line, both ends have one kind.
    let at = ends("G0 Z400.\nG2 X0. Y0. Z300. I5. J0. F500.\n", true);
    assert_eq!(at, [(6, 10.0, 400.0), (7, 400.0, 350.0), (7, 350.0, 300.0)]);
    let at = ends("G53 G0 Z0.\nG91 G2 X0. Y0. Z-100. I5. J0. F500.\n", true);
    assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 380.0), (7, 380.0, 330.0)]);
    // Half a circle has no middle point.
    let at = ends("G53 G0 Z0.\nG2 X10. Y0. Z300. I5. J0. F500.\n", true);
    assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 300.0)]);
    // The next line is an inside corner: cutter compensation trims the end of the turn, and the
    // two halves do not close.
    let at = ends("G53 G0 Z0.\nG41 D1 G1 X20. Y0. F500.\nG3 X20. Y0. Z300. I-30. J0.\nG1 X-5.\nG40 G1 Y20.\n", true);
    assert_eq!(at, [(6, 10.0, 430.0), (7, 430.0, 430.0), (8, 430.0, 365.0), (8, 365.0, 300.0), (9, 300.0, 300.0), (10, 300.0, 300.0)]);
}

#[test]
fn a_helix_of_more_than_one_turn_is_refused_by_name() {
    // #9309: a P word on the arc block would state the turns. The reader does not read it as one turn.
    let wcs = BTreeMap::from([(1, [0.0, 0.0, -500.0])]);
    for words in ["P3", "L3"] {
        let why = settled(&format!("G53 G0 Z0.\nG2 X0. Y0. Z300. I5. J0. {words} F500.\n"), &wcs).expect_err("not read");
        assert!(why.contains(&format!("word '{}'", &words[..1])) && why.contains('7'), "{words}: {why}");
    }
}

#[test]
fn the_next_tool_leaves_from_its_own_tip_at_the_gauge_line() {
    let at = ends("G53 G0 Z0.\nT2 M6\nS1000 M3\nG0 X5.\nG0 Z10.\n", true);
    // The nose stays at machine Z0: the tip of T2, 100 mm long, is at Z400.
    assert_eq!(at, [(6, 10.0, 430.0), (9, 400.0, 400.0), (10, 400.0, 10.0)]);
}

#[test]
fn a_reference_move_with_no_known_origin_is_not_moved() {
    let at = ends("G53 G0 Z0.\n", false);
    assert_eq!(at, [(6, 10.0, 0.0)], "the run knows no place for it, and other checks name it");
}

#[test]
fn the_picture_has_the_nose_one_length_over_the_tip() {
    let playback = |name: &str, tools: &str| {
        let raw: Vec<String> = [&tmp(name, &program("")), "--dialect", "fanuc", "--machine", &tree_mch(), "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,50"]
            .iter().map(|s| (*s).to_owned()).collect();
        let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
        Playback::new(seed(&a).expect("seeds"))
    };
    let p = playback("gauge-picture.nc", "T1=10:flute=20:holder=40x50:center-cut");
    let tool = p.tool_at(3, 0.5).expect("a tool");
    assert_eq!(tool.nose(), Some(Point3::new(tool.tip.x, tool.tip.y, tool.tip.z + 70.0)));
    let edges = p.machine_at(3, 0.5).expect("poses");
    let low = edges.iter().filter(|e| e.head).flat_map(|e| [e.from.z, e.to.z]).fold(f64::INFINITY, f64::min);
    assert!((low - (tool.tip.z + 70.0)).abs() < 1e-9, "the lowest of the spindle side is at {low}");
    // With no length the stock and the tool play on, and the machine says why.
    let p = playback("gauge-picture-none.nc", "T1=10");
    assert!(p.machine().is_ok() && p.tool_at(3, 0.5).is_some_and(|t| t.nose().is_none()));
    let why = p.machine_at(3, 0.5).expect_err("no nose, no machine");
    assert!(why.contains("the whole length of this tool is not stated (flute=, holder=)"), "{why}");
    // After the last move the tool of the last move stands there.
    let p = playback("gauge-picture-end.nc", "T1=10:flute=20:holder=40x50:center-cut");
    assert!(p.machine_at(999, 0.0).is_ok());
}

/// The checks of `body` after a tool change, with no move before it and no
/// `--start`: the way that a post starts a program.
fn bare(name: &str, body: &str, extra: &[&str]) -> String {
    let m = Mill::new(name);
    let text_of = format!("%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\n{body}M5\nM30\n%\n");
    let (nc, post, mch) = (tmp(&format!("gauge-{name}.nc"), &text_of), at("assets/posts/fanuc.cps"), m.path("mill.mch"));
    let mut args = vec![nc.as_str(), "--post", &post, "--machine", &mch, "--stock", DEEP, "--tools", "T1=10:flute=20:holder=40x50:center-cut", "--wcs", "G54=0,0,-20"];
    args.extend(extra);
    let out = text(&check(&args));
    assert!(out.contains("result: "), "the run judges:\n{out}");
    out
}

#[test]
fn a_program_that_starts_with_a_z_reference_move_starts_at_the_gauge_line() {
    // The Haas post writes `G53 G0 Z0.` before the first move of a tool.
    let body = |z: &str| format!("T1 M6\nG43 H1\nS8000 M3\nG53 G0 Z{z}\nG0 X-30. Y0.\nG0 Z10.\n");
    let out = bare("first-g53", &body("400."), &[]);
    assert!(out.contains("PASS        mechanical limits: "), "{out}");
    let out = bare("first-g53-past", &body("401."), &[]);
    assert!(out.contains("FAIL        mechanical limits: line 8: axis Z (URDF joint z_ram): the joint value 401 mm is past"), "{out}");
}

#[test]
fn a_reference_move_before_the_first_tool_needs_no_tool_length() {
    let out = bare("no-tool", "G91 G28 Z0.\nG90\nT1 M6\nG43 H1\nS8000 M3\nG0 X-30. Y0. Z10.\n", &[]);
    assert!(out.contains("PASS        mechanical limits: ") && out.contains("PASS        machine model: "), "{out}");
    // A move of the tip with no tool is still named, with its own reason.
    let out = bare("no-tool-tip", "G0 X-30. Y0. Z30.\nT1 M6\nG43 H1\nS8000 M3\nG0 Z10.\n", &[]);
    assert!(out.contains("NOT JUDGED  mechanical limits: lines 5-5: no tool is called before these lines (no T word)"), "{out}");
}

#[test]
fn a_subprogram_after_the_end_of_the_main_program_keeps_the_mode_of_its_call() {
    // The text ends the main program in G91; line 17 runs in G90, so its Z is a tip again.
    let body = "T1 M6\nG43 H1\nS8000 M3\nG0 X-30. Y0. Z10.\nG53 G0 Z300.\nM98 P200\nG91 G28 Z0.\nM5\nM30\nO0200\nG0 X0. Y0.\nG0 Z360.\nM99\n";
    let m = Mill::new("subprogram");
    let nc = tmp("gauge-subprogram.nc", &format!("%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\n{body}%\n"));
    let out = text(&check(&[&nc, "--post", &at("assets/posts/fanuc.cps"), "--machine", &m.path("mill.mch"), "--stock", DEEP, "--tools", "T1=10:flute=20:holder=40x50:center-cut", "--wcs", "G54=0,0,-20", "--start", "-30,0,20"]));
    assert!(out.contains("FAIL        mechanical limits: line 16: axis Z (URDF joint z_ram): the joint value 410 mm is past"), "{out}");
}

#[test]
fn a_computed_z_of_a_reference_move_is_the_gauge_line() {
    let out = run("computed", &program("#500=400\nG53 G0 Z#500\n"), "T1=10:flute=20:holder=40x50:center-cut", "-20");
    assert!(out.contains("PASS        mechanical limits: "), "{out}");
}

#[test]
fn a_section_at_an_a_index_is_named_and_not_judged_on_the_stops() {
    let out = bare("index", "T1 M6\nG43 H1\nS8000 M3\nG0 X-30. Y0. Z30.\nG0 A10.\nG53 G0 Z400.\n", &["--indexed-a", "+X"]);
    assert!(!out.contains("FAIL        mechanical limits") && !out.contains("PASS        mechanical limits"), "{out}");
    assert!(out.contains("NOT JUDGED  mechanical limits: lines 10-10: the moves at A10 are not judged"), "{out}");
}

#[test]
fn a_tip_past_the_upper_stop_fails_for_each_length() {
    // The tip goes to machine Z405, the stop is at 400: the nose is not lower.
    let out = run("none-over", &program("G0 Z10.\n"), "T1=10", "395");
    let fail = |line: u32, z: u32| format!("FAIL        mechanical limits: line {line}: axis Z (URDF joint z_ram): the joint value {z} mm is past");
    assert!(out.contains(&fail(12, 405)), "{out}");
    assert!(out.contains("Z405.000, the tip: the spindle nose is higher)"), "{out}");
    // A reference move states the nose itself: no length is necessary.
    let at_stop = run("none-ref", &program("G53 G0 Z400.\n"), "T1=10", "-20");
    assert!(!at_stop.contains("FAIL        mechanical limits"), "{at_stop}");
    let past = run("none-ref-past", &program("G53 G0 Z401.\n"), "T1=10", "-20");
    assert!(past.contains(&fail(12, 401)) && !past.contains("the tip: the spindle nose"), "{past}");
    // The lower stop too, where the nose is there and not higher.
    let low = run("none-ref-low", &program("G53 G0 Z-101.\n"), "T1=10", "50");
    assert!(low.contains("line 12: axis Z (URDF joint z_ram): the joint value -101 mm is past"), "{low}");
}

#[test]
fn an_arc_from_the_gauge_line_keeps_its_radius() {
    // A quarter circle down from machine Z380: no point of it is over Z380.
    for (name, arc) in [("arc-xz", "G18 G2 X10. Z-10. I0. K-10. F500."), ("arc-yz", "G19 G3 Y-10. Z-10. J0. K-10. F500.")] {
        let out = run(name, &program(&format!("G53 G0 Z380.\nG91\n{arc}\nG90 G17\n")), "T1=10:flute=20:holder=40x50:center-cut", "-20");
        assert!(out.contains("PASS        mechanical limits: "), "{name}:\n{out}");
    }
}

#[test]
fn a_machine_with_no_slide_stop_names_each_z_that_a_reference_move_states() {
    // The Z travel of `vmc-tree.mch` is -100 to 400, a limit of the tip.
    let run = |name: &str, body: &str| {
        let (nc, post, mch) = (tmp(name, &program(body)), at("assets/posts/fanuc.cps"), tree_mch());
        text(&check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", "T1=10:flute=20:holder=40x50:center-cut", "--wcs", "G54=0,0,0"]))
    };
    let named = |lines: &str| format!("NOT JUDGED  machine limits: {lines}: G28, G30 or G53 states the Z of the spindle nose, and vmc-tree.mch has no URDF model");
    for z in ["395", "430", "460"] {
        let out = run(&format!("slide-{z}.nc"), &format!("G53 G0 Z{z}.\nG0 X0.\n"));
        assert!(out.contains(&named("line 12")), "{z}: the move along X names no line:\n{out}");
    }
    let out = run("slide-two.nc", "G53 G0 Z395.\nG0 Z10.\nG91 G28 Z0.\nG90\n");
    assert!(out.contains(&named("lines 12, 14")), "{out}");
    let out = run("slide-none.nc", "G0 Z10.\nG53 G0 X0.\n");
    assert!(!out.contains("states the Z of the spindle nose"), "{out}");
}

#[test]
fn a_line_with_no_reference_word_is_never_named_for_the_slide_stop() {
    let two = "G53 G0 Z395.\nT2 M6\nG43 H2\nS8000 M3\nG53 G0 Z395.\nG0 X0.\nG0 Z10.\n";
    let run = |name: &str, body: &str, t2: &str, flags: &[&str]| {
        let (nc, post, mch) = (tmp(name, &program(body)), at("assets/posts/fanuc.cps"), tree_mch());
        let tools = format!("T1=10:flute=20:holder=40x50:center-cut,T2=10:flute=20:holder=40x{t2}:center-cut");
        let mut args = vec![nc.as_str(), "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", &tools];
        args.extend_from_slice(flags);
        text(&check(&args))
    };
    // The second `G53` moves nothing, and line 17 moves along X with the other tool.
    for t2 in ["50", "150"] {
        let out = run(&format!("slide-t2-{t2}.nc"), two, t2, &["--wcs", "G54=0,0,0"]);
        assert!(out.contains("NOT JUDGED  machine limits: line 12: G28, G30 or G53"), "{t2}:\n{out}");
    }
    // With no work position the reference move is named by its own check, and no later line is.
    let out = run("slide-no-wcs.nc", "G53 G0 Z395.\nG0 X0.\nG0 X5.\nG0 Z10.\n", "50", &[]);
    assert!(out.contains("reference moves: lines 12") && !out.contains("states the Z of the spindle nose"), "{out}");
    // At an A index a move along Y turns into Z in the part frame, and the slide stays.
    let nc = "G53 G0 Z395.\nG0 A30.\nG0 Y10.\nG0 Y20.\nG0 A0.\nG0 Z10.\n";
    let out = run("slide-index.nc", nc, "50", &["--wcs", "G54=0,0,0", "--indexed-a", "+X"]);
    assert!(out.contains("NOT JUDGED  machine limits: line 12: G28, G30 or G53"), "{out}");
}

#[test]
fn a_reference_move_to_the_number_of_the_tip_moves_the_slide() {
    // The tip is at machine Z-120 with the nose at Z-50; then the nose goes to Z-120, past the
    // stop at -100. It is the last move, so no later move shows it.
    let tools = "T1=10:flute=20:holder=40x50:center-cut";
    let out = run("same-number", &program("G0 Z-120.\nG53 G0 Z-120.\n"), tools, "0");
    assert!(out.contains("FAIL        mechanical limits: line 13: axis Z (URDF joint z_ram): the joint value -120 mm is past"), "{out}");
    // With no known length the nose is still there.
    let out = run("same-number-none", &program("G0 Z-120.\nG53 G0 Z-120.\n"), "T1=10", "0");
    assert!(out.contains("line 13: axis Z (URDF joint z_ram): the joint value -120 mm is past"), "{out}");
    // The way back is a move too: the tip goes up by one length.
    assert_eq!(ends("G53 G0 Z0.\nG0 Z500.\n", true), [(6, 10.0, 430.0), (7, 430.0, 500.0)]);
    // On a machine with no slide stop the line is named.
    let (nc, post, mch) = (tmp("same-number-slide.nc", &program("G0 Z390.\nG53 G0 Z390.\nG0 X5.\n")), at("assets/posts/fanuc.cps"), tree_mch());
    let out = text(&check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,0"]));
    assert!(out.contains("NOT JUDGED  machine limits: line 13: G28, G30 or G53"), "{out}");
}

#[test]
fn a_reversed_z_joint_has_its_upper_stop_at_its_lower_limit() {
    // The joint goes down while Z goes up: its limits -400..100 are the stops 400 and -100.
    let block = URDF_BLOCK.replace(r#""Z": "z_ram""#, r#""Z": { "joint": "z_ram", "sign": -1 }"#);
    let urdf = URDF.replace(r#"<axis xyz="0 0 1"/>"#, r#"<axis xyz="0 0 -1"/>"#).replace(r#"lower="-0.1" upper="0.4""#, r#"lower="-0.4" upper="0.1""#);
    assert!(block != URDF_BLOCK && urdf != URDF);
    let m = Mill::with("reversed", &mch(&block), &urdf);
    let run = |name: &str, z: &str| {
        let (nc, post, wcs) = (tmp(name, &program("G0 Z10.\n")), at("assets/posts/fanuc.cps"), format!("G54=0,0,{z}"));
        text(&check(&[&nc, "--post", &post, "--machine", &m.path("mill.mch"), "--stock", DEEP, "--tools", "T1=10", "--wcs", &wcs, "--start", "-30,0,20"]))
    };
    let over = run("reversed-over.nc", "395");
    assert!(over.contains("line 12: axis Z (URDF joint z_ram): the joint value -405 mm is past"), "{over}");
    let low = run("reversed-low.nc", "-121");
    assert!(low.contains("NOT JUDGED  mechanical limits: ") && !low.contains("axis Z (URDF joint z_ram)"), "{low}");
}

#[test]
fn a_reference_height_is_new_at_the_first_move_and_after_a_height_the_program_states() {
    let run = |name: &str, nc: &str| {
        let (nc, post, mch) = (tmp(name, nc), at("assets/posts/fanuc.cps"), tree_mch());
        let tools = "T1=10:flute=20:holder=40x50:center-cut";
        text(&check(&[&nc, "--post", &post, "--machine", &mch, "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,0", "--start", "0,0,325"]))
    };
    let head = "%\nO0100 (TEST)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n";
    let out = run("slide-first.nc", &format!("{head}G53 G0 X0. Y0. Z395.\nG0 X5.\nM5\nM30\n%\n"));
    assert!(out.contains("NOT JUDGED  machine limits: line 8: G28, G30 or G53"), "{out}");
    // The tip is at Z325 on both lines: the program states it on line 8, the slide on line 9.
    let out = run("slide-same.nc", &format!("{head}G0 X0. Y0. Z325.\nG53 G0 X5. Z395.\nM5\nM30\n%\n"));
    assert!(out.contains("NOT JUDGED  machine limits: line 9: G28, G30 or G53"), "{out}");
}
