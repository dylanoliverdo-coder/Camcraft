//! #6595 R0: the position check (`check_path`, the `travel` band) and the
//! span check (`check_span`, the `stroke`) of every shipped machine file,
//! pinned exactly for one fixed set of probe programs per axis, before any
//! change to how a file states its range. The expected texts are written by
//! hand in `shipped_checks_table.rs`; nothing rewrites them. A changed
//! result is a red test that names the file, the axis and the probe.
//!
//! Probes, per axis X, Y, Z that the file has (every other axis stands at
//! the centre of its band, or 0 without one; one tool of length 50 mm):
//! `in` a 2 mm move about the centre; `lo` / `hi` one point 0.5 mm beyond
//! the band (beyond the stroke without one, 500 mm without either); `under`
//! / `at` / `over` a move about the centre that spans the stroke less
//! 0.0001, the stroke, the stroke plus 0.0001 (the band width, else 100 mm,
//! without a stroke); `arc` a half circle whose endpoints are inside and
//! whose bulge reaches 0.5 mm beyond `hi`.
//!
//! To keep a row short, the fixed tail of the span note reads `<preset>`, the
//! labels `program: move 0 reaches ` and `set-up: ` read `reaches ` and
//! nothing, and the note "<axis> spans 0.000 of the .. slide" of an axis that
//! the probe does not move is left out; every other problem and note is kept
//! as often as the check states it (a point probe reaches its position twice).
//!
//! Gate map: covers post::machine (check, span).
//! Provenance: our own probes; the numbers are those of the shipped files.

use camcraft_app::cl::{ArcMove, ArcPlane, Move, MoveKind, Toolpath};
use camcraft_app::geometry::Point3;
use camcraft_app::geometry::geo2d::Point2;
use camcraft_app::machine::{Extent, Machine, MachineCheck, parse_mch};

use super::shipped_checks_table::EXPECTED;

const PRESET: &str = "the machine file does not state where the preset stands, so check at the control that the preset leaves the whole span on the slide";
const AXES: [&str; 3] = ["X", "Y", "Z"];
const TOOL_LENGTH: f64 = 50.0;

fn centre(m: &Machine, k: usize) -> f64 {
    m.axis(k).and_then(|a| a.travel).map_or(0.0, |(lo, hi)| 0.5 * (lo + hi))
}

fn at(m: &Machine, k: usize, v: f64) -> Point3 {
    let mut p = [centre(m, 0), centre(m, 1), centre(m, 2)];
    p[k] = v;
    Point3::new(p[0], p[1], p[2])
}

fn line(a: Point3, b: Point3) -> Move {
    Move::new(MoveKind::Feed, a, b, None)
}

/// A half circle whose bulge on axis `k` reaches `top`; its endpoints stand
/// 1 mm inside `top`, 1.5 mm to each side on the other axis of the plane.
fn arc(m: &Machine, k: usize, top: f64) -> Move {
    let c = top - 0.5 - 1.0;
    let (side, plane) = if k == 0 { (1, ArcPlane::Xy) } else if k == 1 { (0, ArcPlane::Xy) } else { (0, ArcPlane::Xz) };
    let mut a = at(m, k, c);
    let mut b = a;
    let s = centre(m, side);
    // XY: -90 to 90 degrees about +X, or 0 to 180 about +Y; XZ (u = Z,
    // v = X): -90 to 90 degrees about +Z. All counter-clockwise.
    let (from, to) = if k == 1 { (s + 1.5, s - 1.5) } else { (s - 1.5, s + 1.5) };
    if side == 0 {
        a.x = from;
        b.x = to;
    } else {
        a.y = from;
        b.y = to;
    }
    let mut mv = line(a, b);
    let center = match plane {
        ArcPlane::Xz => Point2::new(s, c),
        _ if k == 0 => Point2::new(c, s),
        _ => Point2::new(s, c),
    };
    mv.arc = Some(ArcMove { center, ccw: true, plane });
    mv
}

/// A finding with its fixed words shortened (see the module note).
fn short(text: &str) -> String {
    text.replace(PRESET, "<preset>").replace("program: move 0 reaches ", "reaches ").replace("set-up: ", "")
}

/// The problems and notes of one probe program, as one bracketed text.
fn judged(m: &Machine, k: usize, moves: Vec<Move>) -> String {
    let path = Toolpath::new(moves);
    let mut c = MachineCheck::default();
    c.check_path(m, None, &path, [0.0; 3], [false; 3], true);
    let mut e = Extent::new();
    e.add_path(&path, "T1", TOOL_LENGTH);
    c.check_span(m, "set-up", &e);
    let quiet = |n: &String| AXES.iter().enumerate().any(|(j, a)| j != k && n.starts_with(&format!("set-up: {a} spans 0.000 of the ")));
    let notes: Vec<String> = c.notes.iter().filter(|n| !quiet(n)).map(|n| short(n)).collect();
    let problems: Vec<String> = c.problems.iter().map(|p| short(p)).collect();
    format!("[P: {} | N: {}]", problems.join("; "), notes.join("; "))
}

fn axis_row(m: &Machine, k: usize) -> String {
    let Some(ax) = m.axis(k) else { return format!("{}: no axis", AXES[k]) };
    let base = ax.stroke.unwrap_or(500.0);
    let (lo, hi) = ax.travel.unwrap_or((-base, base));
    let reach = ax.stroke.or(ax.travel.map(|(l, h)| h - l)).unwrap_or(100.0);
    let c = centre(m, k);
    let point = |v: f64| vec![line(at(m, k, v), at(m, k, v))];
    let span = |s: f64| vec![line(at(m, k, c - 0.5 * s), at(m, k, c + 0.5 * s))];
    let probes = [
        ("in", vec![line(at(m, k, c - 1.0), at(m, k, c + 1.0))]),
        ("lo", point(lo - 0.5)),
        ("hi", point(hi + 0.5)),
        ("under", span(reach - 1e-4)),
        ("at", span(reach)),
        ("over", span(reach + 1e-4)),
        ("arc", vec![arc(m, k, hi + 0.5)]),
    ];
    let cells: Vec<String> = probes.into_iter().map(|(n, mv)| format!("{n} {}", judged(m, k, mv))).collect();
    format!("{}: {}", AXES[k], cells.join(" "))
}

/// One row per shipped file and axis, sorted by file name.
fn actual() -> Vec<String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("the shipped machine folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "mch"))
        .collect();
    files.sort();
    let mut rows = Vec::new();
    for f in files {
        let name = f.file_stem().and_then(|s| s.to_str()).expect("a file name").to_owned();
        let text = std::fs::read_to_string(&f).expect("a readable file");
        match parse_mch(&text) {
            Ok(m) => rows.extend((0..3).map(|k| format!("{name} {}", axis_row(&m, k)))),
            Err(e) => rows.push(format!("{name} refused: {e}")),
        }
    }
    rows
}

fn expected() -> Vec<&'static str> {
    EXPECTED.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
}

#[test]
fn every_shipped_machine_file_keeps_its_position_and_span_check_results() {
    let (got, want) = (actual(), expected());
    let changed: Vec<String> = got
        .iter()
        .filter(|g| !want.contains(&g.as_str()))
        .map(|g| format!("now:  {g}"))
        .chain(want.iter().filter(|w| !got.iter().any(|g| g == *w)).map(|w| format!("was:  {w}")))
        .collect();
    assert!(changed.is_empty(), "{} rows changed (edit the table by hand, say why in the PR):\n{}", changed.len(), changed.join("\n"));
    assert_eq!(got.len(), want.len(), "one row per file and axis");
}

fn row(file: &str, axis: &str) -> String {
    let head = format!("{file} {axis}: ");
    actual().into_iter().find(|r| r.starts_with(&head)).unwrap_or_else(|| panic!("no row {head}"))
}

#[test]
fn the_sodick_files_judge_their_band_and_their_stroke_by_name() {
    for (file, x) in [("sodick-alc400g", 400.0), ("sodick-aq600l", 600.0)] {
        let r = row(file, "X");
        assert!(r.contains(&format!("hi [P: reaches {:.3} in X, the stroke is -{x:.3}..{x:.3}", x + 0.5)), "{r}");
        assert!(r.contains(&format!("over [P: the program spans {:.3} mm in X, the slide is {x:.3} mm long", x + 1e-4)), "{r}");
        assert!(r.contains("at [P:  | N: X spans"), "a span of the whole stroke fits: {r}");
    }
}

#[test]
fn the_agiecut_has_a_stroke_and_no_band_so_no_position_is_refused() {
    for (axis, stroke) in [("X", 350.0), ("Y", 250.0)] {
        let r = row("agiecut-classic-2s", axis);
        assert!(r.contains("lo [P:  |") && r.contains("hi [P:  |") && r.contains("arc [P:  |"), "{r}");
        assert!(r.contains(&format!("the slide is {stroke:.3} mm long")), "{r}");
        assert!(!r.contains("the stroke is"), "no band, no position finding: {r}");
    }
}
