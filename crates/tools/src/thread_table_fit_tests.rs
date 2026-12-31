//! Issue #6374 S1: pins of the standard-name match - the thirteen worked rows of the plan (6.4), each in a millimetre model and in an inch model, the ambiguity case, and the refusals.

use crate::thread_table::*;

fn m(pitch: f64, major: f64, minor: f64, turns: f64, hand: ThreadHand) -> Measured {
    Measured { pitch_mm: pitch, major_mm: major, minor_mm: minor, turns, hand }
}

/// The same measurement as a model in inches gives it: each length goes to inches and back through the one conversion.
fn via_inches(x: &Measured) -> Measured {
    let r = |v: f64| (v / MM_PER_INCH) * MM_PER_INCH;
    Measured { pitch_mm: r(x.pitch_mm), major_mm: r(x.major_mm), minor_mm: r(x.minor_mm), ..*x }
}

fn named(f: &Fit) -> Option<String> {
    match f {
        Fit::Recognized(s) | Fit::LeftHand(s) => Some(label(s)),
        _ => None,
    }
}

fn ambiguous(f: &Fit) -> Vec<&'static str> {
    match f {
        Fit::Ambiguous(v) => v.iter().map(|n| n.designation()).collect(),
        _ => Vec::new(),
    }
}

use ThreadHand::{Left, Right};

/// The thirteen rows of plan 6.4, in order; each runs as a millimetre and as an inch model with the same result.
#[test]
fn the_thirteen_worked_rows() {
    // (measurement, recognised callout, ambiguous names) - recognised None and ambiguous empty is "no standard".
    let cases: Vec<(Measured, Option<&str>, Vec<&str>)> = vec![
        (m(0.800, 5.00, 4.134, 6.0, Right), Some("M5x0.8"), vec![]),
        (m(0.800, 5.00, 4.134, 3.0, Right), None, vec!["M5x0.8", "No.10-32 UNF"]),
        (m(0.797, 5.00, 4.134, 6.0, Right), None, vec!["M5x0.8", "No.10-32 UNF"]),
        (m(0.797, 4.95, 4.134, 6.0, Right), Some("No.10-32 UNF"), vec![]),
        (m(0.79375, 4.826, 3.967, 6.0, Right), Some("No.10-32 UNF"), vec![]),
        (m(0.79375, 4.996, 3.967, 6.0, Right), Some("No.10-32 UNF"), vec![]),
        (m(0.79375, 4.826, 3.967, 3.0, Right), Some("No.10-32 UNF"), vec![]),
        (m(0.700, 4.17, 3.242, 6.0, Right), Some("M4x0.7"), vec![]),
        (m(0.700, 4.17, 3.242, 3.0, Right), Some("M4x0.7"), vec![]),
        (m(1.270, 6.350, 4.975, 6.0, Right), Some("1/4-20 UNC"), vec![]),
        (m(1.270, 6.52, 4.975, 6.0, Right), Some("1/4-20 UNC"), vec![]),
        (m(1.270, 6.350, 4.975, 6.0, Left), Some("1/4-20 UNC LH"), vec![]),
        (m(1.250, 6.35, 4.975, 6.0, Right), None, vec![]),
    ];
    assert_eq!(cases.len(), 13);
    for (i, (x, want, amb)) in cases.iter().enumerate() {
        for (model, meas) in [("mm", *x), ("inch", via_inches(x))] {
            let f = fit(&meas);
            assert_eq!(named(&f).as_deref(), *want, "row {} ({model}): {f:?}", i + 1);
            assert_eq!(ambiguous(&f), *amb, "row {} ({model}): {f:?}", i + 1);
            if want.is_none() && amb.is_empty() {
                assert_eq!(f, Fit::NoStandard, "row {} ({model})", i + 1);
            }
        }
    }
}

#[test]
fn the_hand_selects_the_fit_arm_and_the_spec_keeps_it() {
    match fit(&m(1.270, 6.350, 4.975, 6.0, Left)) {
        Fit::LeftHand(s) => assert_eq!((s.hand, label(&s)), (Left, "1/4-20 UNC LH".to_owned())),
        f => panic!("{f:?}"),
    }
    match fit(&m(1.270, 6.350, 4.975, 6.0, Right)) {
        Fit::Recognized(s) => assert_eq!((s.hand, label(&s)), (Right, "1/4-20 UNC".to_owned())),
        f => panic!("{f:?}"),
    }
}

/// The ambiguous result gives no name and no tie-break, in either hand.
#[test]
fn two_agreeing_rows_give_no_name() {
    for hand in [Right, Left] {
        let f = fit(&m(0.797, 5.00, 4.134, 6.0, hand));
        assert_eq!(ambiguous(&f), vec!["M5x0.8", "No.10-32 UNF"], "{hand:?}");
        assert_eq!(named(&f), None);
    }
}

/// A name needs the pitch, the major and the minor to agree: each one alone failing gives no name.
#[test]
fn a_name_needs_pitch_major_and_minor_to_agree() {
    // M8x1.25 exact: 1.25, 8.0, 6.647.
    assert_eq!(named(&fit(&m(1.25, 8.0, 6.647, 6.0, Right))).as_deref(), Some("M8x1.25"));
    assert_eq!(fit(&m(1.26, 8.0, 6.647, 6.0, Right)), Fit::NoStandard, "pitch");
    assert_eq!(fit(&m(1.25, 8.4, 6.647, 6.0, Right)), Fit::NoStandard, "major over");
    assert_eq!(fit(&m(1.25, 7.9, 6.647, 6.0, Right)), Fit::NoStandard, "major under");
    assert_eq!(fit(&m(1.25, 8.0, 6.3, 6.0, Right)), Fit::NoStandard, "minor under");
    assert_eq!(fit(&m(1.25, 8.0, 7.1, 6.0, Right)), Fit::NoStandard, "minor over");
}

/// The plate model's thread: pitch 1.250 over 12 turns, major 8.17, minor 6.78 reads M8x1.25.
#[test]
fn a_metric_thread_with_a_clearance_reads_as_its_row() {
    assert_eq!(named(&fit(&m(1.25, 8.17, 6.78, 12.0, Right))).as_deref(), Some("M8x1.25"));
}

#[test]
fn the_result_does_not_depend_on_the_unit_of_the_model() {
    for row in STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un)) {
        let (lo, hi) = row.band().unwrap();
        let x = m(row.pitch_mm(), row.major_mm(), (lo + hi) / 2.0, 8.0, Right);
        assert_eq!(fit(&x), fit(&via_inches(&x)), "{}", row.designation());
    }
}

/// Each exact row reads as itself or is ambiguous with a neighbour - never as a different single row.
#[test]
fn an_exact_row_never_reads_as_another_row() {
    for row in STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un)) {
        let (lo, hi) = row.band().unwrap();
        let x = m(row.pitch_mm(), row.major_mm(), (lo + hi) / 2.0, 8.0, Right);
        match fit(&x) {
            Fit::Recognized(s) => assert_eq!(s.name.map(StdName::designation), Some(row.designation())),
            Fit::Ambiguous(v) => assert!(v.iter().any(|n| n.designation() == row.designation()), "{}", row.designation()),
            f => panic!("{}: {f:?}", row.designation()),
        }
    }
}

#[test]
fn a_measurement_that_is_not_a_size_has_no_standard() {
    assert_eq!(fit(&m(f64::NAN, 8.0, 6.6, 6.0, Right)), Fit::NoStandard);
    assert_eq!(fit(&m(1.25, f64::INFINITY, 6.6, 6.0, Right)), Fit::NoStandard);
    assert_eq!(fit(&m(1.25, 8.0, f64::NAN, 6.0, Right)), Fit::NoStandard);
    assert_eq!(fit(&m(1.25, 8.0, 6.647, f64::NAN, Right)), Fit::NoStandard);
    assert_eq!(fit(&m(0.0, 8.0, 6.6, 6.0, Right)), Fit::NoStandard);
    assert_eq!(fit(&m(-1.25, 8.0, 6.6, 6.0, Right)), Fit::NoStandard);
}
