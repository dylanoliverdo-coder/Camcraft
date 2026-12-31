//! #6144 acceptance: the rectangular boss and pocket probe modes on the
//! Tormach PathPilot post. Two opposite touches on each probed axis give
//! the centre (the mean, as for a bore) and the size through #6143's
//! `SIZE` record: the `#19n` after the deviations hold the found size less
//! the nominal, shown as `(DEBUG, PROBE <axis> DIA ERROR ..)` in the
//! program run only, and reported only (no tolerance test). The trips are
//! planted: the posted program runs in the LinuxCNC controller model
//! (`linuxcnc_probe`) against a feature that is shifted and sized off its
//! nominal.
//!
//! Provenance: the LinuxCNC G-code reference (G38.2, G10 L20, numbered
//! parameters #5061-#5063 / #5420-#5422, O-code conditionals, `#<_task>`,
//! (MSG,...) and (DEBUG,...)); general touch-probe practice (a width is
//! the distance of opposite trips, the ball cancels out); our own fixtures.
//!
//! The streams are recorded (`recorded/inputs/probe_t99_rect_*`,
//! `probe_t99_slot_y_g55.cnc`), written and guarded by app's
//! `recorded_post_streams` (`RECTS`).
//!
//! Gate map (M4.4): covers assets/posts/tormach.cps (the size report of a
//! rectangle), post::probe_rec and post::probe_size (`found_sizes` on a
//! rectangle's touches, the `SIZE` text form), post::invert (the size
//! pair on an inverted axis).

use crate::linuxcnc_probe::{self, Config, Pt, Stop};
use crate::recorded;

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{cnc, engine, invert, machine};
use serde_json::{json, Value};
use std::collections::HashMap;

const TORMACH: &str = include_str!("../../../../assets/posts/tormach.cps");
const MX770: &str = include_str!("../../../../assets/machines/tormach-770mx.mch");

const G54: Pt = [100.0, 50.0, -405.0];
const G55: Pt = [250.0, -80.0, -350.0];
const SHIFT: Pt = [0.37, -0.21, -0.13];
const TLO: f64 = 45.0;
const BALL_R: f64 = 2.0;
/// The recorded feature centre (`BORE` of recorded_post_streams).
const AT: Pt = [30.0, 30.0, 20.0];
/// The controller model's trip resolution, plus the 4-decimal inch
/// rounding of the nominal span (0.00005 in).
const TOL_MM: f64 = 0.005;

/// The real feature, in the model frame before the shift: a box boss or
/// a box pocket with these half sizes.
enum Rect {
    Boss([f64; 2]),
    Pocket([f64; 2]),
}

impl Rect {
    fn holds(&self, c: Pt) -> bool {
        let (dx, dy, dz) = ((c[0] - AT[0]).abs(), (c[1] - AT[1]).abs(), c[2] - AT[2]);
        match self {
            Rect::Boss(h) => {
                let (ex, ey, ez) = ((dx - h[0]).max(0.0), (dy - h[1]).max(0.0), dz.max(0.0));
                (ex * ex + ey * ey + ez * ez).sqrt() < BALL_R
            }
            Rect::Pocket(h) => dz < BALL_R && !(dx < h[0] - BALL_R && dy < h[1] - BALL_R),
        }
    }
}

struct Case {
    input: &'static str,
    /// The planted size error on X and Y, mm (the real size less the nominal).
    delta: [f64; 2],
    /// The probed axes, in the order of the deviations and of the sizes.
    axes: &'static [usize],
    shape: Rect,
}

fn cases() -> Vec<Case> {
    let boss = [19.05, 17.78];
    let pocket = [20.0, 12.0];
    let half = |n: [f64; 2], d: [f64; 2]| [(n[0] + d[0]) * 0.5, (n[1] + d[1]) * 0.5];
    vec![
        Case { input: "probe_t99_rect_boss_g55.cnc", delta: [0.08, -0.05], axes: &[0, 1], shape: Rect::Boss(half(boss, [0.08, -0.05])) },
        Case { input: "probe_t99_rect_pocket_g55.cnc", delta: [-0.06, 0.04], axes: &[0, 1], shape: Rect::Pocket(half(pocket, [-0.06, 0.04])) },
        // A slot open far along X, probed across its width in Y only.
        Case { input: "probe_t99_slot_y_g55.cnc", delta: [0.0, 0.07], axes: &[1], shape: Rect::Pocket([100.0, (12.0 + 0.07) * 0.5]) },
    ]
}

fn mx770() -> Value {
    machine::mirror(&parse_mch(MX770).expect("770MX parses"))
}

fn post(machine: &Value, stream: &str, units: &str) -> String {
    let out = engine::run_with(TORMACH, machine, stream, &json!({ "Units": units })).expect("post");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    out.program
}

fn config(task: bool) -> Config {
    let mut offsets = [[0.0; 3]; 9];
    offsets[0] = G54;
    offsets[1] = G55;
    let mut tool_tlo = HashMap::new();
    tool_tlo.insert(99, TLO);
    Config { offsets, rotations: [0.0; 9], tool_tlo, g92: [0.0; 3], task }
}

fn eval(program: &str, shape: &Rect, task: bool) -> linuxcnc_probe::Run {
    let material = |tip: Pt| {
        shape.holds([tip[0] - G54[0] - SHIFT[0], tip[1] - G54[1] - SHIFT[1], tip[2] - G54[2] - SHIFT[2] + BALL_R])
    };
    linuxcnc_probe::run(program, config(task), &material).unwrap_or_else(|e| panic!("{e}\n{program}"))
}

/// The sizes of a stream's FOUND record: (axis, low, high, span).
fn sizes(recs: &[cnc::Record]) -> Vec<(usize, u32, u32, f64)> {
    recs.iter()
        .find_map(|r| match r {
            cnc::Record::Found(f) => Some(f.sizes.iter().map(|s| (s.axis, s.low, s.high, s.span)).collect()),
            _ => None,
        })
        .expect("a FOUND record")
}

#[test]
fn the_rectangle_streams_carry_a_size_for_each_probed_axis() {
    // The nominal trip spans: the feature size plus the 4 mm ball for a
    // boss, less it for a pocket. The plus-side touch is `high`.
    let boss = sizes(&recorded::input_records("probe_t99_rect_boss_g55.cnc"));
    assert_eq!(boss, vec![(0, 1, 0, 23.05), (1, 3, 2, 21.78)]);
    let pocket = sizes(&recorded::input_records("probe_t99_rect_pocket_g55.cnc"));
    assert_eq!(pocket.iter().map(|s| (s.0, s.3)).collect::<Vec<_>>(), vec![(0, 16.0), (1, 8.0)]);
    let slot = sizes(&recorded::input_records("probe_t99_slot_y_g55.cnc"));
    assert_eq!(slot.iter().map(|s| (s.0, s.3)).collect::<Vec<_>>(), vec![(1, 8.0)], "a slot is sized in Y only");
}

#[test]
fn rect_boss_posts_its_centre_and_size_on_the_770mx() {
    let prog = post(&mx770(), &recorded::input("probe_t99_rect_boss_g55.cnc"), "inch");
    assert_eq!(prog.lines().filter(|l| l.starts_with("G38.2 ")).count(), 8, "four touches, seek + measure");
    // The nominal trip distance: 19.05 + 4 mm ball = 0.9075 in; 17.78 + 4 = 0.8575 in.
    assert!(prog.contains("#192=[[#100-#103]-0.9075]\n"), "X size from trips 0 and 1:\n{prog}");
    assert!(prog.contains("#193=[[#107-#110]-0.8575]\n"), "Y size from trips 2 and 3:\n{prog}");
    assert!(prog.contains("(DEBUG, PROBE X DIA ERROR #192 IN)\n(DEBUG, PROBE Y DIA ERROR #193 IN)\n"), "{prog}");
    assert!(prog.contains("#190=[[[#100+#103]/2]-1.1811]\n"), "the centre stays the mean:\n{prog}");
    assert!(prog.contains("G10 L20 P2 X[#5420-#190] Y[#5421-#191]\n"), "the centre sets G55:\n{prog}");
    recorded::app_golden("nc/tormach/probe_rect_boss.nc", &prog);
}

#[test]
fn rect_pocket_size_is_the_trip_distance_less_the_ball_in_mm() {
    let prog = post(&Value::Null, &recorded::input("probe_t99_rect_pocket_g55.cnc"), "mm");
    assert!(prog.contains("#192=[[#100-#103]-16]\n"), "20 mm less the 4 mm ball:\n{prog}");
    assert!(prog.contains("#193=[[#107-#110]-8]\n"), "12 mm less the 4 mm ball:\n{prog}");
    assert!(prog.contains("(DEBUG, PROBE X DIA ERROR #192 MM)\n"), "{prog}");
    recorded::app_golden("nc/tormach/probe_rect_pocket_mm.nc", &prog);
}

#[test]
fn planted_trips_give_the_centre_and_the_size_in_mm_and_inch() {
    for units in ["mm", "inch"] {
        let scale = if units == "inch" { 25.4 } else { 1.0 };
        for c in cases() {
            let label = format!("{units} {}", c.input);
            let prog = post(&Value::Null, &recorded::input(c.input), units);
            let run = eval(&prog, &c.shape, true);
            assert_eq!(run.stop, Stop::M30, "{label}:\n{prog}");
            // The sizes follow the deviations (#190.., one per probed axis).
            let first = 190 + c.axes.len() as u32;
            for (i, a) in c.axes.iter().enumerate() {
                let got = run.vars.get(&(first + i as u32)).copied().unwrap_or(f64::NAN) * scale;
                assert!((got - c.delta[*a]).abs() <= TOL_MM, "{label} axis {a}: size error {got} mm, planted {}", c.delta[*a]);
                let found = run.offsets[1][*a];
                let want = G54[*a] + SHIFT[*a];
                assert!((found - want).abs() <= TOL_MM, "{label} axis {a}: G55 {found}, want {want} (G54 + shift)");
            }
            assert_eq!(run.offsets[1][2], G55[2], "{label}: Z is not probed");
            assert_eq!(run.debug_lines.len(), 2 * c.axes.len(), "{label}: a centre and a size line per axis: {:?}", run.debug_lines);
        }
    }
}

#[test]
fn a_size_past_the_tolerance_is_reported_and_the_centre_is_still_set() {
    let prog = post(&Value::Null, &recorded::input("probe_t99_rect_boss_g55.cnc"), "mm");
    // 0.6 mm oversize in X, past the 0.5 mm tolerance; the centre is in
    // tolerance. The size is reported only (#6143): no stop.
    let run = eval(&prog, &Rect::Boss([(19.05 + 0.6) * 0.5, 17.78 * 0.5]), true);
    assert_eq!(run.stop, Stop::M30, "{prog}");
    let got = run.vars.get(&192).copied().unwrap_or(f64::NAN);
    assert!((got - 0.6).abs() <= TOL_MM, "X size error {got}");
    for a in 0..2 {
        assert!((run.offsets[1][a] - (G54[a] + SHIFT[a])).abs() <= TOL_MM, "axis {a}: {:?}", run.offsets[1]);
    }
}

#[test]
fn the_preview_interpreter_neither_stops_nor_reports_a_size() {
    let prog = post(&Value::Null, &recorded::input("probe_t99_rect_boss_g55.cnc"), "mm");
    let run = eval(&prog, &Rect::Boss([(19.05 + 0.6) * 0.5, 17.78 * 0.5]), false);
    assert_eq!(run.stop, Stop::M30, "{prog}");
    assert!(run.debug_lines.is_empty(), "{:?}", run.debug_lines);
    assert_eq!(run.offsets[1], G55);
}

#[test]
fn a_measure_only_rectangle_reports_its_size_and_runs_on() {
    let prog = post(&mx770(), &recorded::input("probe_t99_rect_boss_none.cnc"), "inch");
    assert!(!prog.contains("G10"), "nothing is set:\n{prog}");
    assert!(prog.contains("(DEBUG, PROBE X DIA ERROR #192 IN)\n"), "{prog}");
    assert!(prog.contains("(DEBUG, PROBE Y DIA ERROR #193 IN)\n"), "{prog}");
    // #7106: in tolerance it runs on; the values are on the DEBUG lines.
    assert!(!prog.lines().any(|l| l == "M0"), "{prog}");
}

#[test]
fn a_size_that_names_a_foreign_measurement_is_refused() {
    let good = recorded::input("probe_t99_rect_boss_g55.cnc");
    assert!(good.contains(" SIZE X 23050 1 0"), "{good}");
    assert!(cnc::parse(&good).is_ok());
    for bad in ["SIZE X 23050 1 2", "SIZE X 23050 1 1", "SIZE X -5 1 0", "SIZE X 23050 1", "SIZE Z 23050 1 0"] {
        let text = good.replace("SIZE X 23050 1 0", bad);
        assert!(cnc::parse(&text).is_err(), "{bad} must be refused");
    }
}

/// On an inverted X the trip that is higher in the world is the lower
/// one on the controller: the pair swaps, the span stays.
#[test]
fn an_inverted_axis_swaps_the_size_pair() {
    let recs = recorded::input_records("probe_t99_rect_boss_g55.cnc");
    let flip = invert::Flip { x: true, y: false, z: false };
    let out = invert::translate_with(recs.clone(), flip, true).expect("probing mirrors");
    assert_eq!(sizes(&recs), vec![(0, 1, 0, 23.05), (1, 3, 2, 21.78)]);
    assert_eq!(sizes(&out), vec![(0, 0, 1, 23.05), (1, 3, 2, 21.78)]);
}
