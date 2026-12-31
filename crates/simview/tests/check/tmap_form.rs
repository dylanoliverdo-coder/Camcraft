//! #9577: the T map states a tool that is no cylinder (`form`): a chamfer mill with a flat
//! tip, a tapered mill, a T-slot cutter. The stock check does not cut the stock with it, names
//! its feeds as not judged, and reads all their material in each later move.
//!
//! Gate map: covers camcraft-simview src/check/args.rs, src/check/tmap.rs, src/check/cutter.rs,
//! src/check/stock.rs and src/play_seed.rs.
//!
//! Provenance: the chamfer program is the one of issue #9577; the other programs are ours. The
//! shape of a T-slot cutter (a head that is wider than its neck) is handbook geometry.

use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::play_seed::seed;

use super::{check, text, tmp};

const STOCK: &str = "-40,-20,-20,40,20,0";
const T3: &str = "T3=4:flute=20:holder=40x50:flat";

/// The program of the issue: T2 cuts a chamfer on the front edge (line 7), and T3 goes down in
/// rapid at `x3` to Z-3 (line 12). `m3` starts the spindle for T2.
fn chamfer(m3: &str, x3: &str) -> String {
    format!(
        "G21 G90 G17\nG54\nT2 M6\n{m3}\nG0 X-50. Y-23. Z10.\nG0 Z-5.\nG1 X50. F300.\nG0 Z10.\n\
         T3 M6\nS8000 M3\nG0 {x3}\nG0 Z-3.\nG0 Z10.\nM30\n"
    )
}

fn run(name: &str, body: &str, t2: &str) -> (Option<i32>, String) {
    let nc = tmp(&format!("form-{name}.nc"), body);
    let tools = format!("T2=10:flute=20:holder=40x50:{t2},{T3}");
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", &tools, "--start", "0,0,100", "--no-fixture"]);
    (o.status.code(), text(&o))
}

/// The lines of the report that the check `name` speaks.
fn lines_of<'a>(out: &'a str, name: &str) -> Vec<&'a str> {
    out.lines().filter(|l| l.get(12..).is_some_and(|rest| rest.starts_with(name))).collect()
}

fn unjudged(at: &str) -> String {
    format!("NOT JUDGED  stock: {at}: T2 is stated as a form tool (form), so what its feeds cut is not known: they are not judged, and no material is removed")
}

#[test]
fn a_rapid_into_the_material_that_a_form_tool_leaves_fails_and_the_cut_is_not_judged() {
    let body = chamfer("S3000 M3", "X0. Y-20.5");
    let (code, out) = run("chamfer", &body, "form");
    assert_eq!(code, Some(2), "{out}");
    let [cut, down, up] = lines_of(&out, "stock: ")[..] else { panic!("the cut of T2 and two rapids of T3:\n{out}") };
    assert_eq!(cut, unjudged("line 7"), "{out}");
    assert!(down.starts_with("FAIL        stock: line 12: the rapid runs T3 through material at X0.000 Y-20.500 Z-"), "{out}");
    assert_eq!(up, "FAIL        stock: line 13: the rapid runs T3 through material at X0.000 Y-20.500 Z-3.000", "{out}");
    let note = "note        T2: a form tool (form), which cuts no stock here: ";
    assert_eq!(out.lines().filter(|l| l.starts_with(note)).count(), 1, "{out}");
    assert!(!out.contains("states no cutter end"), "{out}");
    // The false pass of the issue: as a cylinder of 10 mm, T2 removes that material.
    let (_, out) = run("chamfer-flat", &body, "flat");
    let [pass] = lines_of(&out, "stock: ")[..] else { panic!("one line of the stock check:\n{out}") };
    assert!(pass.starts_with("PASS        stock: "), "{out}");
}

#[test]
fn a_cut_of_a_form_tool_is_never_a_pass_of_the_stock_check() {
    // T3 stays in front of the stock: no finding, and the cut of T2 is still not judged.
    let (code, out) = run("clear", &chamfer("S3000 M3", "X0. Y-30."), "form");
    assert_eq!(code, Some(3), "{out}");
    assert_eq!(lines_of(&out, "stock: "), [unjudged("line 7")], "{out}");
    assert!(!out.contains("FAIL"), "{out}");
    // Two feeds and a rapid between them: the first and the last line of the feeds.
    let two = "G21 G90 G17\nG54\nT2 M6\nS3000 M3\nG0 X-50. Y-23. Z10.\nG0 Z-5.\nG1 X50. F300.\nG0 Y-24.\nG1 X-50.\nG0 Z10.\nM30\n";
    let (code, out) = run("two", two, "form");
    assert_eq!(code, Some(3), "{out}");
    assert_eq!(lines_of(&out, "stock: "), [unjudged("lines 7-9")], "{out}");
}

#[test]
fn a_form_tool_that_only_moves_in_rapid_is_judged() {
    let rapid = |z: &str| format!("G21 G90 G17\nG54\nT2 M6\nS3000 M3\nG0 X0. Y0. Z10.\nG0 Z{z}\nG0 Z10.\nM30\n");
    let (code, out) = run("rapid-air", &rapid("2."), "form");
    assert_eq!(code, Some(3), "no --post is given:\n{out}");
    let [pass] = lines_of(&out, "stock: ")[..] else { panic!("one line of the stock check:\n{out}") };
    assert!(pass.starts_with("PASS        stock: "), "{out}");
    let (code, out) = run("rapid-in", &rapid("-4."), "form");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 6: the rapid runs T2 through material"), "{out}");
}

#[test]
fn the_ledge_over_a_t_slot_stays_for_the_next_tool() {
    // T2 cuts under the top of the stock at Z-10 (line 7). The steel over its head stays, and
    // T3 goes down into it in rapid (line 12).
    let body = "G21 G90 G17\nG54\nT2 M6\nS3000 M3\nG0 X-60. Y0. Z10.\nG0 Z-10.\nG1 X60. F100.\nG0 Z10.\n\
                T3 M6\nS8000 M3\nG0 X0. Y0.\nG0 Z-8.\nG0 Z10.\nM30\n";
    let (code, out) = run("t-slot", body, "shank=5x10:form");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 12: the rapid runs T3 through material at X0.000 Y0.000 Z-"), "{out}");
    let (_, out) = run("t-slot-flat", body, "shank=5x10:flat");
    assert!(out.contains("PASS        stock: "), "a cylinder takes the ledge away:\n{out}");
}

#[test]
fn a_stopped_spindle_is_a_finding_at_the_centre_of_a_form_tool_only() {
    // The axis of T2 is 3 mm in front of the stock: only its largest diameter reaches the
    // stock, and the shape at the tip is not known.
    let (_, out) = run("stopped-rim", &chamfer("(NO SPINDLE)", "X0. Y-30."), "form");
    let [near] = lines_of(&out, "spindle: ")[..] else { panic!("one line of the spindle check:\n{out}") };
    assert!(near.starts_with("NOT JUDGED  spindle: line 7: "), "{out}");
    let (_, out) = run("stopped-flat", &chamfer("(NO SPINDLE)", "X0. Y-30."), "flat");
    assert!(out.contains("FAIL        spindle: line 7: "), "{out}");
    // With its axis in the stock, each tool cuts.
    let centre = "G21 G90 G17\nG54\nT2 M6\n(NO SPINDLE)\nG0 X-60. Y0. Z10.\nG0 Z-4.\nG1 X60. F300.\nG0 Z10.\nM30\n";
    let (_, out) = run("stopped-centre", centre, "form");
    assert!(out.contains("FAIL        spindle: line 7: the spindle is stopped while T2 cuts stock"), "{out}");
}

fn parsed(tools: &str) -> Result<Args, String> {
    let raw: Vec<String> = ["part.nc", "--dialect", "fanuc", "--stock", STOCK, "--tools", tools].iter().map(|s| (*s).to_owned()).collect();
    match parse(&raw)? {
        Parsed::Run(a) => Ok(*a),
        Parsed::Help => Err("the help text".to_owned()),
    }
}

#[test]
fn form_is_one_end_of_a_tool_and_takes_no_value() {
    let a = parsed("T1=10:form,T2=10:form:center-cut,T3=10:flat").expect("each end is good");
    let got: Vec<_> = a.tools.values().map(|t| (t.form, t.end_stated(), t.center_cut)).collect();
    assert_eq!(got, [(true, true, None), (true, true, Some(true)), (false, true, None)]);
    for other in ["flat", "ball", "corner=2", "point=90"] {
        for tools in [format!("T2=10:form:{other}"), format!("T2=10:{other}:form")] {
            let why = parsed(&tools).expect_err(&tools);
            assert_eq!(why, "--tools: T2 states more than one end (flat, ball, corner=, point=, form): a cutter has one", "{tools}");
        }
    }
    let why = parsed("T2=10:form=3").expect_err("form has no value");
    assert!(why.starts_with("--tools: T2: unknown word \"form=3\" ("), "{why}");
}

#[test]
fn the_play_seed_refuses_a_form_tool_by_its_lines() {
    let body = chamfer("S3000 M3", "X0. Y-20.5");
    let of = |tools: &str| {
        let a = Args { program: tmp("form-seed.nc", &body), start: Some([0.0, 0.0, 100.0]), ..parsed(tools).expect("the arguments parse") };
        seed(&a).map(|_| ())
    };
    let why = of("T2=10:form,T3=4:flat").expect_err("no shape to play");
    assert!(why.ends_with("form-seed.nc: lines 5-8: T2 is stated as a form tool (form), and the playback has no shape to cut with it"), "{why}");
    assert_eq!(of("T2=10:flat,T3=4:flat"), Ok(()));
}

#[test]
fn check_help_names_the_word_form() {
    let out = text(&check(&["--help"]));
    assert!(out.contains("`form` states a tool that is none of these"), "{out}");
}
