//! #9519: the T map states the end of a cutter (`flat`, `ball`, `corner=<radius>` or
//! `point=<angle>`), and the stock check cuts it as it cuts the same tool of a sim job. A
//! tool that states no end is cut as a flat end, as before, and a note names it.
//!
//! Gate map: covers camcraft-simview src/check/args.rs, src/check/tmap.rs, src/check/cutter.rs,
//! src/check/stock.rs, src/check/job/tools.rs and src/play_seed.rs.
//!
//! Provenance: the program of issue #9519, the slot program and the chamfer program are
//! ours; the point cone of a twist drill, `r / tan(angle / 2)` long, and the corner circle
//! of a bull nose are handbook geometry.

use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::play_seed::seed;

use super::job::{analytic, job, run as run_job, tool, Job};
use super::{check, text, tmp};

/// The program of the issue. T2 drills a hole to Z-10 at X0 Y0 (line 10). T3 goes down the
/// hole in rapid to Z-9.5 (line 17) and leaves it (line 18).
const DRILL: &str = "%\nO0200 (DRILL)\nG21\nG90 G17 G94 G54 G40 G49 G80\nT2 M6\nG43 H2\nS3000 M3\nG0 X0. Y0. Z10.\nG0 Z2.\nG1 Z-10. F150.\nG0 Z10.\nM5\n\
T3 M6\nG43 H3\nS6000 M3\nG0 X0. Y0. Z10.\nG0 Z-9.5\nG0 Z10.\nM5\nM30\n%\n";
/// T2 cuts a slot 4 mm deep along Y0, from one side of the stock to the other (line 7), and
/// leaves it in air. T3 goes down in rapid at Y2.4, 0.1 mm from the wall of the slot, to
/// 0.1 mm over its floor (line 12).
const SLOT: &str = "G21 G90 G17\nG54\nT2 M6\nS3000 M3\nG0 X-45. Y0. Z10.\nG0 Z-4.\nG1 X45. F100.\nG0 Z10.\n\
T3 M6\nS8000 M3\nG0 X-20. Y2.4\nG0 Z-3.9\nG0 Z10.\nM30\n";
/// T2 cuts a 2 mm chamfer on the front edge of the stock, with its point at Z-5 and 3 mm in
/// front of the edge (line 7). T3 goes down in rapid beside the chamfer to Z-3, 1 mm under
/// it (line 12).
const CHAMFER: &str = "G21 G90 G17\nG54\nT2 M6\nS3000 M3\nG0 X-50. Y-23. Z10.\nG0 Z-5.\nG1 X50. F300.\nG0 Z10.\n\
T3 M6\nS8000 M3\nG0 X0. Y-20.5\nG0 Z-3.\nG0 Z10.\nM30\n";
/// The stock of the issue: 80 x 40 x 20 mm, with its top at Z0.
const STOCK: &str = "-40,-20,-20,40,20,0";
const BOX: [f64; 6] = [-40.0, -20.0, -20.0, 40.0, 20.0, 0.0];
/// The holder of each tool, in the two ways to state it.
const HOLDER: &str = r#""stickout_mm":20,"holder":{"segments":[{"height_mm":50,"dia_lower_mm":40,"dia_upper_mm":40}]}"#;
const BODY: &str = "flute=20:holder=40x50";

const UNSTATED: &str = "note        --tools states no cutter end (flat, ball, corner=, point= or form) for T2, T3: cut as a flat end mill. \
A drill or a bull nose leaves more material than that, and a move into it is read as a move in air";
const CONE: &str = "note        T2: a drill with a 118 degree point, cut with its cone; a rapid that does not go straight up reads its full disc (it can only over-report)";

/// The T map of T2 and T3, each with the words of its end.
fn map(t2: &str, t3: &str) -> String {
    format!("T2=10:{BODY}:{t2},T3=8:{BODY}:{t3}")
}

fn run(name: &str, body: &str, tools: &str) -> (Option<i32>, String) {
    let nc = tmp(&format!("tmap-{name}.nc"), body);
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", tools, "--start", "0,0,100"]);
    (o.status.code(), text(&o))
}

/// The lines of the report that the check `name` speaks.
fn lines_of<'a>(out: &'a str, name: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.get(12..).is_some_and(|rest| rest.starts_with(name))).collect()
}

/// The same stock and the same two tools as a sim job; `t2` and `t3` are the kind of each.
fn as_job(dia: [f64; 2], corner: f64, t2: &str, t3: &str) -> String {
    let t2 = tool("2", dia[0], corner, &format!(",{t2}{HOLDER}"));
    let t3 = tool("3", dia[1], 0.0, &format!(",{t3}{HOLDER}"));
    Job { stock: analytic("rectangular", BOX), tools: vec![t2, t3], solids: vec![], ..job() }.write()
}

#[test]
fn a_rapid_into_the_cone_of_a_drilled_hole_fails_when_the_t_map_states_the_point() {
    let (code, out) = run("point", DRILL, &map("point=118", "center-cut:flat"));
    assert_eq!(code, Some(2), "{out}");
    // A 118 degree point is 3.0 mm long on a 10 mm drill: the hole has its full diameter
    // down to Z-7.0 only, and an 8 mm tool is in the cone under Z-7.6.
    let fails = [
        "FAIL        stock: line 17: the rapid runs T3 through material at X0.000 Y0.000 Z-9.000",
        "FAIL        stock: line 18: the rapid runs T3 through material at X0.000 Y0.000 Z-9.500",
    ];
    assert_eq!(lines_of(&out, "stock: "), fails, "{out}");
    assert!(out.lines().any(|l| l == CONE), "{out}");
    assert!(!out.contains("states no cutter end"), "each tool states its end:\n{out}");
}

#[test]
fn the_t_map_and_a_sim_job_cut_the_same_drill_and_the_same_bull_nose() {
    let drill = as_job([10.0, 8.0], 0.0, r#""kind":"drill","tip_angle_deg":118,"#, r#""kind":"end_mill","#);
    let bull = as_job([6.0, 1.0], 2.0, r#""kind":"bull_nose","#, r#""kind":"end_mill","#);
    let bull_map = format!("T2=6:{BODY}:corner=2,T3=1:{BODY}:flat");
    for (name, body, dir, tools) in [("drill", DRILL, &drill, map("point=118", "flat")), ("bull", SLOT, &bull, bull_map)] {
        let (code, by_job) = run_job(dir, body, &["--start", "0,0,100"]);
        assert_eq!(code, Some(2), "{name}: {by_job}");
        let (code, by_map) = run(&format!("as-job-{name}"), body, &tools);
        assert_eq!(code, Some(2), "{name}: {by_map}");
        for check in ["stock: ", "holder law: ", "spindle: "] {
            assert_eq!(lines_of(&by_map, check), lines_of(&by_job, check), "{name}, {check}\n{by_map}\n{by_job}");
        }
        // The rapid down into the material and the rapid up out of it.
        assert_eq!(lines_of(&by_map, "stock: ").len(), 2, "{name}: {by_map}");
    }
}

#[test]
fn a_rapid_into_the_corner_that_a_bull_nose_leaves_fails_when_the_t_map_states_the_corner() {
    // The corner circle of T2 (radius 2 on a 6 mm tool) leaves 0.57 mm of material at Y2.4,
    // and more at the wall. A flat end leaves none: the slot is 3 mm wide each side of Y0.
    let tools = |end: &str| format!("T2=6:{BODY}:{end},T3=1:{BODY}:flat");
    let (code, out) = run("corner", SLOT, &tools("corner=2"));
    assert_eq!(code, Some(2), "{out}");
    let [down, up] = lines_of(&out, "stock: ")[..] else { panic!("the rapid down and the rapid up:\n{out}") };
    assert!(down.starts_with("FAIL        stock: line 12: the rapid runs T3 through material at X-20.000 Y2.400 Z-"), "{out}");
    assert_eq!(up, "FAIL        stock: line 13: the rapid runs T3 through material at X-20.000 Y2.400 Z-3.900", "{out}");
    let (_, out) = run("corner-flat", SLOT, &tools("flat"));
    let [pass] = lines_of(&out, "stock: ")[..] else { panic!("one line of the stock check:\n{out}") };
    assert!(pass.starts_with("PASS        stock: ") && !out.contains("FAIL"), "{out}");
}

#[test]
fn a_chamfer_mill_with_a_sharp_point_is_cut_with_its_cone() {
    // The cone of a 90 degree point is at Z-2 on the edge of the stock, 3 mm from the axis,
    // and at the top of the stock 5 mm from the axis. Under the chamfer the stock is whole.
    let tools = |end: &str| format!("T2=10:{BODY}:{end},T3=4:{BODY}:flat");
    let (code, out) = run("chamfer", CHAMFER, &tools("point=90"));
    assert_eq!(code, Some(2), "{out}");
    let [down, up] = lines_of(&out, "stock: ")[..] else { panic!("the rapid down and the rapid up:\n{out}") };
    assert!(down.starts_with("FAIL        stock: line 12: the rapid runs T3 through material at X0.000 Y-20.500 Z-"), "{out}");
    assert_eq!(up, "FAIL        stock: line 13: the rapid runs T3 through material at X0.000 Y-20.500 Z-3.000", "{out}");
    // A flat end of 10 mm removes the stock under the chamfer, and the rapid reads air.
    let (_, out) = run("chamfer-flat", CHAMFER, &tools("flat"));
    let [pass] = lines_of(&out, "stock: ")[..] else { panic!("one line of the stock check:\n{out}") };
    assert!(pass.starts_with("PASS        stock: ") && !out.contains("FAIL"), "{out}");
}

#[test]
fn a_tool_with_no_end_word_is_cut_as_a_flat_end_as_before_and_a_note_names_it() {
    let (code, out) = run("unstated", DRILL, &map("center-cut", "center-cut"));
    // The flat end of T2 removes the cone, so the rapid of T3 reads air: the result of #9519.
    assert_eq!(lines_of(&out, "stock: "), ["PASS        stock: 6 moves cut, 5 rapids clear of material (cell 0.5000 mm)"], "{out}");
    assert!(out.lines().any(|l| l == UNSTATED), "{out}");
    assert_eq!(out.lines().filter(|l| l.contains("states no cutter end")).count(), 1, "{out}");
    // The note judges nothing: with each end stated as flat, the exit code and each line but the note are the same.
    // (The same file name: the first line of a report names the program.)
    let (flat_code, flat) = run("unstated", DRILL, &map("center-cut:flat", "center-cut:flat"));
    assert_eq!(code, flat_code, "{out}\n{flat}");
    let but_the_note = |o: &str| o.lines().filter(|l| *l != UNSTATED).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(but_the_note(&out), but_the_note(&flat));
    assert!(!flat.contains("states no cutter end"), "{flat}");
}

#[test]
fn the_note_names_the_tools_that_the_program_uses_and_that_cut() {
    // T9 is not in the program, and T2 states its end.
    let (_, out) = run("named", DRILL, &format!("T9=6,{}", map("ball", "center-cut")));
    assert!(out.lines().any(|l| l == UNSTATED.replace("T2, T3", "T3")), "{out}");
    // A touch probe cuts nothing.
    let (_, out) = run("probe", DRILL, &map("center-cut", "probe"));
    assert!(out.lines().any(|l| l == UNSTATED.replace("T2, T3", "T2")), "{out}");
    for end in ["flat", "ball", "corner=2", "point=90"] {
        let (_, out) = run("stated", DRILL, &map(end, end));
        assert!(!out.contains("states no cutter end"), "{end}: {out}");
        assert_eq!(out.contains(": a drill with a 90 degree point"), end == "point=90", "{end}: {out}");
    }
}

#[test]
fn a_drill_of_the_t_map_cuts_at_its_centre_and_the_word_of_the_caller_stands() {
    let (_, out) = run("entry", DRILL, &map("point=118", "flat"));
    assert!(out.contains("PASS        entry: each straight plunge into material (1) is by a centre-cutting tool and inside its flute"), "{out}");
    let (code, out) = run("entry-word", DRILL, &map("point=118:no-center-cut", "flat"));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        entry: line 10: T2 plunges straight into material at X0.000 Y0.000 Z-10.000, and it does not cut at its centre"), "{out}");
}

fn parsed(tools: &str) -> Result<Args, String> {
    let raw: Vec<String> = ["drill.nc", "--dialect", "fanuc", "--stock", STOCK, "--tools", tools].iter().map(|s| (*s).to_owned()).collect();
    match parse(&raw)? {
        Parsed::Run(a) => Ok(*a),
        Parsed::Help => Err("the help text".to_owned()),
    }
}

#[test]
fn the_t_map_refuses_an_end_that_no_cutter_has() {
    for (tools, why) in [
        ("T2=10:point=0", "--tools: T2: point must be an angle over 0 and under 180 degrees (a twist drill has 118), not \"0\""),
        ("T2=10:point=180", "--tools: T2: point must be an angle over 0 and under 180 degrees (a twist drill has 118), not \"180\""),
        ("T2=10:point=-90", "--tools: T2: point must be an angle"),
        ("T2=10:point=sharp", "--tools: T2: point must be an angle"),
        // Half of the first angle rounds to 0. The cotangent of the second is not finite. That
        // of the third is, and the length of its cone on this tool is not. The last tool is so
        // small that the length of its cone rounds to 0.
        ("T2=10:point=5e-324", "--tools: T2 states a point angle of 5e-324 degrees, which draws no cone"),
        ("T2=10:point=1e-310", "--tools: T2 states a point angle of 1e-310 degrees, which draws no cone"),
        ("T2=10:point=1e-306", "--tools: T2 states a point angle of 1e-306 degrees, which draws no cone"),
        ("T2=1e-320:point=179.99999999999997", "--tools: T2 states a point angle of 179.99999999999997 degrees, which draws no cone"),
        ("T2=10:corner=0", "--tools: corner must be a positive length, not \"0\""),
        ("T2=10:corner=5", "--tools: T2: the corner radius 5 is not under half the diameter (a ball end has the word ball)"),
        ("T2=10:corner=6", "--tools: T2: the corner radius 6 is not under half the diameter"),
        ("T2=10:flat:ball", "--tools: T2 states more than one end (flat, ball, corner=, point=, form): a cutter has one"),
        ("T2=10:ball:corner=2", "--tools: T2 states more than one end"),
        ("T2=10:corner=2:point=118", "--tools: T2 states more than one end"),
        ("T2=10:point=118:flat", "--tools: T2 states more than one end"),
        ("T2=10:taper", "--tools: T2: unknown word \"taper\" (flat, ball, corner=, point=, form, probe, flute=, shank=, holder=, center-cut, no-center-cut)"),
    ] {
        let refused = parsed(tools).expect_err(tools);
        assert!(refused.starts_with(why), "{tools}: {refused}");
    }
    // The command says it with exit code 1, and no check runs.
    let (code, out) = run("refused", DRILL, "T2=10:flat:ball,T3=8");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("camcraft-sim: --tools: T2 states more than one end") && !out.contains("stock"), "{out}");
    // An angle that is a little larger draws a cone that has a length, and the T map keeps it.
    assert_eq!(parsed("T2=10:point=1e-305").map(|a| a.tools[&2].point), Ok(Some(1e-305)));
    // The command refuses the small angle before the stock engine sees it, and a sim job
    // with such a drill is refused in the same way.
    let (code, out) = run("no-cone", DRILL, &map("point=5e-324", "flat"));
    assert_eq!(code, Some(1), "{out}");
    assert_eq!(out.trim_end(), "camcraft-sim: --tools: T2 states a point angle of 5e-324 degrees, which draws no cone");
    let dir = as_job([10.0, 8.0], 0.0, r#""kind":"drill","tip_angle_deg":1e-306,"#, r#""kind":"end_mill","#);
    let (code, out) = run_job(&dir, DRILL, &["--start", "0,0,100"]);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("tools.json: T2 states a point angle of ") && out.contains(" degrees, which draws no cone") && !out.contains("stock"), "{out}");
}

#[test]
fn the_t_map_keeps_each_end_that_a_cutter_has() {
    let a = parsed("T1=10,T2=10:flat,T3=10:ball,T4=10:corner=4.999,T5=10:point=1,T6=10:point=179.9:no-center-cut").expect("each end is good");
    let ends: Vec<_> = a.tools.values().map(|t| (t.flat, t.ball, t.corner, t.point, t.center_cut, t.end_stated())).collect();
    let want = [
        (false, false, None, None, None, false),
        (true, false, None, None, None, true),
        (false, true, None, None, Some(true), true),
        (false, false, Some(4.999), None, None, true),
        (false, false, None, Some(1.0), Some(true), true),
        (false, false, None, Some(179.9), Some(false), true),
    ];
    assert_eq!(ends, want);
    // The cone is the cotangent of half the angle: 1 for a 90 degree point.
    let cone = parsed("T1=10:point=90").expect("a spot drill").tools[&1].cone().expect("a drill");
    assert!((cone - 1.0).abs() < 1e-12, "{cone}");
    assert_eq!(a.tools[&1].cone(), None);
}

#[test]
fn the_play_seed_cuts_the_ends_of_the_t_map() {
    let seeded = |tools: &str| {
        let a = Args { program: tmp("tmap-seed.nc", DRILL), start: Some([0.0, 0.0, 100.0]), ..parsed(tools).expect("the arguments parse") };
        let played = seed(&a).expect("a box stock plays");
        played.inputs.ops.iter().map(|o| (o.drill, o.cone, o.corner, o.ball)).collect::<Vec<_>>()
    };
    let ends = seeded("T2=10:point=118,T3=8:corner=1.5");
    let [(true, Some(cone), None, false), (false, None, Some(corner), false)] = ends[..] else { panic!("{ends:?}") };
    assert!((cone - 1.0 / 59.0_f64.to_radians().tan()).abs() < 1e-12 && (corner - 1.5).abs() < 1e-12, "{ends:?}");
    // With no end word, and with the word `flat`, the seed plays a flat end.
    for tools in ["T2=10,T3=8", "T2=10:flat,T3=8:flat"] {
        assert_eq!(seeded(tools), [(false, None, None, false); 2], "{tools}");
    }
}

#[test]
fn a_ball_end_of_a_sim_job_states_no_corner_and_a_bull_nose_keeps_its_corner() {
    let seeded = |corner: f64, kind: &str| {
        let dir = as_job([6.0, 1.0], corner, kind, r#""kind":"end_mill","#);
        let file = tmp("tmap-seed-job.nc", SLOT);
        let raw: Vec<String> = [file.as_str(), "--job", &dir, "--dialect", "fanuc"].iter().map(|s| (*s).to_owned()).collect();
        let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
        let played = seed(&a).expect("a box stock plays");
        played.inputs.ops.iter().map(|o| (o.ball, o.corner)).collect::<Vec<_>>()
    };
    // A corner radius of half the diameter is a ball end: the tool record has no corner then.
    assert_eq!(seeded(3.0, r#""kind":"ball_nose","#), [(true, None), (false, None)]);
    assert_eq!(seeded(2.0, r#""kind":"bull_nose","#), [(false, Some(2.0)), (false, None)]);
}

#[test]
fn check_help_names_the_words_of_the_end() {
    let o = check(&["--help"]);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    for want in [
        "the end of the cutter is one of `flat`, `ball`, `corner=<radius>` (a bull",
        "nose) and `point=<angle>` (a drill: the angle of its point in degrees; it",
        "A tool that states no end is cut as a flat",
        "a note names each such tool that the",
    ] {
        assert!(out.contains(want), "{want:?} is not in the help:\n{out}");
    }
}
