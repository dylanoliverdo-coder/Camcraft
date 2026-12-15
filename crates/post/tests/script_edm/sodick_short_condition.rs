//! #4662 (#4357, #4358): both Sodick wire posts take a condition id of C
//! and one to three digits (`C1`, `C2`) as that C word, zero-padded to
//! three digits (`C001`, `C002`), and the LN2W post's offset header names
//! the control's "Approach Pattern" parameter.
//! Provenance: synthetic streams from our CNC intermediate contract and
//! synthetic machine mirrors. The short ids are the program example of
//! Sodick Inc., "Wire EDM Machine Operation Training, LN1W / LN2W Control"
//! (part number 6300015, January 2012; public at
//! fab.cba.mit.edu/content/tools/sodick_edm/sodick_user_manual_small.pdf),
//! p. 67 (`N0030 C1`, `G41 H1`); its word list (p. 56: C000
//! to C999, "C001 for the first cut, C002 for the second cut") gives the
//! three-digit word. "Recommended to use parameter "Approach Pattern =1""
//! stands in the notes of its GLOBAL OFFSET CHANGING / FLAG7D section,
//! p. 63; the post shows it on each offset program (our inference). No
//! other CAM product's post or output was read. Not run on a control.
//! Regenerate the goldens after an intentional change, then read the diff:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-post --test script_edm sodick_short_condition::`
//! Gate map: covers assets/posts/sodick-wire.cps, assets/posts/sodick-ln2w.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{ArcPlane, CompSide, MoveKind};
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

const MARK21: &str = include_str!("../../../../assets/posts/sodick-wire.cps");
const LN2W: &str = include_str!("../../../../assets/posts/sodick-ln2w.cps");

fn mv(kind: MoveKind, x: f64, y: f64) -> Record {
    Record::Move(MoveRec {
        kind,
        x,
        y,
        z: 0.0,
        feed: (kind == MoveKind::Feed).then_some(2.0),
        center: None,
        ccw: false,
        plane: ArcPlane::Xy,
        abc: None,
    })
}

fn param(name: &str, value: Value) -> Record {
    Record::Param {
        name: name.into(),
        value,
    }
}

fn comp(side: Option<CompSide>) -> Record {
    Record::Comp {
        side,
        radius_mm: if side.is_some() { 0.165 } else { 0.0 },
        wear: false,
    }
}

/// A machine whose condition table names its rows `C1` and `C2`, the
/// manual's short form: the kerf-gap note must still find each row.
fn machine() -> Value {
    json!({"kind": "wire_edm", "name": "Sodick short ids", "edm": {
        "awt": true, "tank": "submerged", "flushing": "high", "skim_flushing": "low",
        "conditions": [{"id": "C1", "gap": 0.02}, {"id": "C2", "gap": 0.01}]
    }})
}

/// A rough cut on `rough` out and back to the start point, then one skim
/// on `skim` out and back. With `offset`, each pass is on the control's
/// wire offset (a 3 mm straight lead-in, G40 on the straight lead-out).
fn stream(rough: &str, skim: &str, offset: bool) -> Vec<Record> {
    let pass = |r: &mut Vec<Record>| {
        if offset {
            r.push(comp(Some(CompSide::Right)));
        }
        r.extend([mv(MoveKind::Feed, -25.0, 10.0), mv(MoveKind::Feed, -25.0, -10.0)]);
        if offset {
            r.push(comp(None));
        }
        r.push(mv(MoveKind::Feed, -22.0, 10.0));
    };
    let mut r = vec![
        param("OperationName", json!("Punch1")),
        param("WorkOffset", json!("G54")),
        param("EdmCondition", json!(rough)),
        Record::Section { begin: true },
        mv(MoveKind::Rapid, -22.0, 10.0),
    ];
    pass(&mut r);
    r.push(param("EdmCondition", json!(skim)));
    pass(&mut r);
    r.push(Record::Section { begin: false });
    r
}

/// The same machine with the condition rows `rows` (id, gap).
fn machine_rows(rows: &[(&str, f64)]) -> Value {
    let mut m = machine();
    m["edm"]["conditions"] = rows.iter().map(|(id, gap)| json!({"id": id, "gap": gap})).collect();
    m
}

fn run(script: &str, records: &[Record]) -> engine::PostOutput {
    run_on(script, &machine(), records)
}

fn run_on(script: &str, machine: &Value, records: &[Record]) -> engine::PostOutput {
    engine::run(script, machine, &cnc::serialize(records)).expect("the synthetic stream runs")
}

fn c_words(out: &engine::PostOutput) -> Vec<&str> {
    out.program
        .lines()
        .filter(|l| !l.starts_with('('))
        .flat_map(str::split_whitespace)
        .filter(|w| w.starts_with('C'))
        .collect()
}

/// The program against its golden in `tests/golden/`; `WRITE_GOLDEN=1`
/// writes it instead.
fn golden(out: &engine::PostOutput, name: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name);
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &out.program).expect("write the golden");
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(out.program.trim_end(), want.trim_end(), "{} differs", path.display());
}

/// #4358 done means: on the Mark 21 post `C1` posts as `C001` (and the
/// skim's `C2` as `C002`), and the kerf note still finds the `C1` row.
#[test]
fn mark21_condition_c1_posts_as_c001() {
    let out = run(MARK21, &stream("C1", "C2", false));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(c_words(&out), ["C001", "C002"], "{}", out.program);
    assert!(out.program.contains("(CONDITION C001 KERF GAP 0.020 MM"), "{}", out.program);
    golden(&out, "sodick_wire_short_condition.nc");
}

/// #4357 done means: on the LN2W post `C1` posts as `C001` (`C2` as
/// `C002`), `C1` is the C001 that goes with `H001` on the control's
/// offset, and the offset header names "Approach Pattern = 1".
#[test]
fn ln2w_condition_c1_posts_as_c001_with_the_approach_pattern_note() {
    let out = run(LN2W, &stream("C1", "C2", true));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(c_words(&out), ["C001", "C002"], "{}", out.program);
    assert!(out.program.lines().any(|l| l.starts_with('(') && l.contains("APPROACH PATTERN = 1")), "{}", out.program);
    golden(&out, "sodick_ln2w_short_condition.nc");
}

/// #4357: the post shows the Approach Pattern note on offset programs
/// only, so a wire-centre program does not carry it.
#[test]
fn ln2w_wire_centre_program_has_no_approach_pattern_note() {
    let out = run(LN2W, &stream("C1", "C2", false));
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(c_words(&out), ["C001", "C002"], "{}", out.program);
    assert!(!out.program.contains("APPROACH PATTERN"), "{}", out.program);
}

/// The normaliser pads only C and one to three digits: every other id is
/// still refused by name, for the cut and for the skim, on both posts.
#[test]
fn other_condition_ids_are_still_refused_by_name() {
    for script in [MARK21, LN2W] {
        for bad in ["C", "C1000", "c1", "C01A", "C-1", "1"] {
            let out = run(script, &stream(bad, "C2", false));
            assert!(out.warnings.iter().any(|w| w.contains("Punch1") && w.contains("is not a Sodick condition word")), "{bad:?}: {:?}", out.warnings);
            let out = run(script, &stream("C1", bad, false));
            assert!(out.warnings.iter().any(|w| w.contains("skim condition id") && w.contains("is not a Sodick condition word")), "skim {bad:?}: {:?}", out.warnings);
        }
    }
}

/// Review of #6593: the machine file may hold `C1` and `C001` as two rows
/// (`edm_conditions.rs` `id_key`), the control one row `C001`. An
/// operation on `C1` would post `C001` and the control's other row, so it
/// is refused by name, for the cut and for the skim, on both posts.
#[test]
fn a_short_id_two_rows_pad_to_is_refused_by_name() {
    let m = machine_rows(&[("C001", 0.05), ("C1", 0.02), ("C2", 0.01)]);
    for script in [MARK21, LN2W] {
        let out = run_on(script, &m, &stream("C1", "C2", false));
        assert!(
            out.warnings.iter().any(|w| w.contains("Punch1") && w.contains(r#"condition ids "C001" and "C1""#) && w.contains("all post as C001")),
            "cut: {:?}\n{}",
            out.warnings,
            out.program
        );
        let out = run_on(script, &m, &stream("C2", "C1", false));
        assert!(
            out.warnings.iter().any(|w| w.contains(r#"skim condition ids "C001" and "C1""#) && w.contains("all post as C001")),
            "skim: {:?}\n{}",
            out.warnings,
            out.program
        );
    }
}

/// Review of #6593: an operation on `C001` itself is the `C001` row (the
/// app picks rows by exact id), even when a `C1` row stands before it:
/// it posts as before #4662 and its kerf note states the `C001` row's gap.
#[test]
fn an_operation_on_the_word_itself_takes_its_own_row() {
    let m = machine_rows(&[("C1", 0.02), ("C001", 0.05), ("C2", 0.01)]);
    for script in [MARK21, LN2W] {
        let out = run_on(script, &m, &stream("C001", "C2", false));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(c_words(&out), ["C001", "C002"], "{}", out.program);
        assert!(out.program.contains("(CONDITION C001 KERF GAP 0.050 MM"), "{}", out.program);
    }
}

/// Review of #6593: with no row named `C1`, an operation on `C1` takes the
/// row its padded word names (`C001`): it posts `C001` with no warning and
/// its kerf note states the `C001` row's gap, on both posts.
#[test]
fn a_short_id_takes_the_one_row_its_word_names() {
    let m = machine_rows(&[("C001", 0.05), ("C2", 0.01)]);
    for script in [MARK21, LN2W] {
        let out = run_on(script, &m, &stream("C1", "C2", false));
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(c_words(&out), ["C001", "C002"], "{}", out.program);
        assert!(out.program.contains("(CONDITION C001 KERF GAP 0.050 MM"), "{}", out.program);
    }
}
