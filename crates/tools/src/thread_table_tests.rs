//! Issue #6374 S1: pins of the thread tables, the minor band, the label and the one tap-drill rule.

use crate::thread_table::*;

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn metric(name: &str) -> StdName {
    StdName::Metric(STD_METRIC.iter().find(|r| r.name == name).expect("row"))
}

fn un(name: &str) -> StdName {
    StdName::Un(STD_UN.iter().find(|r| r.name == name).expect("row"))
}

#[test]
fn td1_6h_reads_an_exact_row() {
    assert_eq!(td1_6h(1.25), Some(0.265));
    assert_eq!(td1_6h(0.2), Some(0.038));
    assert_eq!(td1_6h(6.0), Some(0.8));
}

#[test]
fn td1_6h_between_rows_uses_the_narrower_row() {
    assert_eq!(td1_6h(1.1), Some(0.236));
    assert_eq!(td1_6h(1.249), Some(0.236));
}

#[test]
fn td1_6h_above_the_table_uses_the_last_row() {
    assert_eq!(td1_6h(8.0), Some(0.8));
}

#[test]
fn td1_6h_under_the_finest_pitch_is_refused() {
    assert_eq!(td1_6h(0.19), None);
    assert_eq!(td1_6h(0.15), None);
}

/// The seven coarse sizes M3 to M12 give the tap drills of the catalog (ISO 2306).
#[test]
fn iso_2306_coarse_tap_drills_m3_to_m12() {
    for (name, drill) in [("M3x0.5", 2.5), ("M4x0.7", 3.3), ("M5x0.8", 4.2), ("M6x1", 5.0), ("M8x1.25", 6.8), ("M10x1.5", 8.5), ("M12x1.75", 10.2)] {
        let spec = ThreadSpec::standard(metric(name), ThreadHand::Right);
        assert_eq!(tap_drill(&spec), Ok(drill), "{name}");
    }
}

/// Every table row: a drill inside the band (6H or 2B), within 0.06 mm of D - P for a metric row, and the table is not empty.
#[test]
fn every_standard_tap_drill_lies_inside_its_band() {
    assert!(STD_METRIC.len() >= 50 && STD_UN.len() == 44);
    for n in STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un)) {
        let spec = ThreadSpec::standard(n, ThreadHand::Right);
        let (lo, hi) = minor_band(&spec).expect("band");
        let drill = tap_drill(&spec).expect("a table drill");
        assert!(drill >= lo - 1e-9 && drill <= hi + 1e-9, "{}: {drill} not in {lo}..{hi}", n.designation());
        assert!(near(drill, n.drill_mm(), 1e-12), "{}", n.designation());
        if let StdName::Metric(r) = n {
            assert!(near(drill, r.major - r.pitch, 0.06), "{}: {drill} vs D - P", r.name);
        }
    }
}

/// Each inch row's millimetre values are its inch values x 25.4, and its inch minor limits sit on the ISO/ASME basic minor (D - 1.0825 P).
#[test]
fn inch_rows_convert_once_and_agree_with_the_basic_minor() {
    for r in &STD_UN {
        assert_eq!(r.major_mm(), r.major_in * 25.4, "{}", r.name);
        assert_eq!(r.minor_min_mm(), r.minor_min_in * 25.4, "{}", r.name);
        assert_eq!(r.minor_max_mm(), r.minor_max_in * 25.4, "{}", r.name);
        assert!(near(r.pitch_mm() * r.tpi, 25.4, 1e-12), "{}", r.name);
        let basic_in = r.major_in - BASIC_MINOR_PER_PITCH / r.tpi;
        assert!(near(r.minor_min_in, basic_in, 0.0006), "{}: {} vs basic {basic_in}", r.name, r.minor_min_in);
        assert!(r.minor_max_in > r.minor_min_in, "{}", r.name);
        match r.drill {
            Drill::In(d) => assert_eq!(r.drill_mm(), d * 25.4, "{}", r.name),
            Drill::Mm(d) => assert_eq!(r.drill_mm(), d, "{}", r.name),
        }
    }
}

#[test]
fn the_inch_families_are_all_there() {
    let count = |s: UnSeries| STD_UN.iter().filter(|r| r.series == s).count();
    assert_eq!((count(UnSeries::Unc), count(UnSeries::Unf)), (23, 21));
    for name in ["No.0-80 UNF", "No.4-40 UNC", "No.6-32 UNC", "No.8-36 UNF", "5/16-18 UNC", "7/16-20 UNF", "1-8 UNC", "No.1-64 UNC", "1 1/8-7 UNC", "1 1/2-12 UNF"] {
        assert!(STD_UN.iter().any(|r| r.name == name), "{name}");
    }
}

#[test]
fn quarter_twenty_unc_gives_drill_no_7_and_the_2b_band() {
    let spec = ThreadSpec::standard(un("1/4-20 UNC"), ThreadHand::Right);
    assert!(near(spec.major_mm, 6.35, 1e-12) && near(spec.pitch_mm, 1.27, 1e-12));
    assert!(near(tap_drill(&spec).unwrap(), 5.105, 1e-3));
    let (lo, hi) = minor_band(&spec).unwrap();
    assert!(near(lo, 4.978, 1e-3) && near(hi, 5.258, 1e-3), "{lo} {hi}");
}

#[test]
fn no_10_32_unf_gives_drill_no_21_and_the_2b_band() {
    let spec = ThreadSpec::standard(un("No.10-32 UNF"), ThreadHand::Right);
    assert!(near(tap_drill(&spec).unwrap(), 4.039, 1e-3));
    let (lo, hi) = minor_band(&spec).unwrap();
    assert!(near(lo, 3.962, 1e-3) && near(hi, 4.166, 1e-3), "{lo} {hi}");
}

#[test]
fn the_two_printed_drills_above_the_2b_maximum_name_a_metric_drill() {
    assert_eq!(tap_drill(&ThreadSpec::standard(un("9/16-18 UNF"), ThreadHand::Right)), Ok(13.0));
    assert_eq!(tap_drill(&ThreadSpec::standard(un("5/8-18 UNF"), ThreadHand::Right)), Ok(14.5));
}

#[test]
fn m8x1_25_has_the_6h_band_and_the_table_drill() {
    let spec = ThreadSpec::standard(metric("M8x1.25"), ThreadHand::Right);
    let (lo, hi) = minor_band(&spec).unwrap();
    assert!(near(lo, 6.646875, 1e-9) && near(hi, 6.646875 + 0.265, 1e-9), "{lo} {hi}");
    assert!(near(basic_minor(&spec), 6.646875, 1e-9));
    assert_eq!(tap_drill(&spec), Ok(6.8));
}

#[test]
fn the_labels_are_the_callouts() {
    assert_eq!(label(&ThreadSpec::standard(un("1/4-20 UNC"), ThreadHand::Right)), "1/4-20 UNC");
    assert_eq!(label(&ThreadSpec::standard(un("No.10-32 UNF"), ThreadHand::Right)), "No.10-32 UNF");
    assert_eq!(label(&ThreadSpec::standard(un("1/4-20 UNC"), ThreadHand::Left)), "1/4-20 UNC LH");
    assert_eq!(label(&ThreadSpec::standard(metric("M8x1.25"), ThreadHand::Right)), "M8x1.25");
    assert_eq!(label(&ThreadSpec::standard(metric("M8x1.25"), ThreadHand::Left)), "M8x1.25 LH");
    assert_eq!(label(&ThreadSpec::custom(7.0, 1.0, ThreadHand::Right)), "Ø7x1");
    assert_eq!(label(&ThreadSpec::custom(7.0, 1.0, ThreadHand::Left)), "Ø7x1 LH");
}

/// The single rule for a custom thread: the table value when the size is a row, else D - P rounded down to 0.05 and not under D1.
#[test]
fn the_rule_for_a_custom_thread() {
    let tap = |d: f64, p: f64| tap_drill(&ThreadSpec::custom(d, p, ThreadHand::Right));
    assert_eq!(tap(2.04, 0.4), Ok(1.65)); // D - P = 1.64 rounds down to 1.60, under D1 1.607, so up to 1.65
    assert_eq!(tap(8.0, 1.25), Ok(6.8)); // a custom row gets the table value, not D - P = 6.75
    assert!(near(tap(6.35, 1.27).unwrap(), 5.105, 1e-3)); // the inch row
    assert_eq!(tap(7.0, 1.0), Ok(6.0)); // D - P, no row
    assert_eq!(tap(9.0, 1.25), Ok(7.75)); // rounded down to 0.05: 7.75
    assert_eq!(tap(10.0, 1.3), Ok(8.7));
}

#[test]
fn a_custom_thread_that_is_a_row_gets_the_band_of_that_row() {
    let inch = ThreadSpec::custom(6.35, 1.27, ThreadHand::Right);
    let (lo, hi) = minor_band(&inch).unwrap();
    assert!(near(lo, 4.978, 1e-3) && near(hi, 5.258, 1e-3));
    let custom = ThreadSpec::custom(7.0, 1.0, ThreadHand::Right);
    let (lo, hi) = minor_band(&custom).unwrap();
    assert!(near(lo, 7.0 - 1.0825, 1e-9) && near(hi, 7.0 - 1.0825 + 0.236, 1e-9));
}

/// The rule's result lies in the band, or the thread is refused: never a drill outside it.
#[test]
fn the_rule_never_returns_a_drill_outside_the_band() {
    let mut ok = 0;
    let mut d = 1.0;
    while d < 60.0 {
        let mut p = 0.2;
        while p <= 6.0 && p < d {
            let spec = ThreadSpec::custom(d, p, ThreadHand::Right);
            if let Ok(v) = tap_drill(&spec) {
                let (lo, hi) = minor_band(&spec).unwrap();
                assert!(v >= lo - 1e-9 && v <= hi + 1e-9, "D {d} P {p}: {v} not in {lo}..{hi}");
                ok += 1;
            }
            p += 0.05;
        }
        d += 0.37;
    }
    assert!(ok > 1000);
}

#[test]
fn a_pitch_under_0_2_or_over_6_0_is_refused_by_name() {
    let low = tap_drill(&ThreadSpec::custom(3.0, 0.19, ThreadHand::Right)).unwrap_err();
    assert!(low.contains("0.19") && low.contains("0.2 to 6.0"), "{low}");
    let high = tap_drill(&ThreadSpec::custom(60.0, 6.1, ThreadHand::Right)).unwrap_err();
    assert!(high.contains("6.1") && high.contains("0.2 to 6.0"), "{high}");
}

/// The band of a pitch under the TD1 table is refused by name (reached without `tap_drill`).
#[test]
fn a_band_under_the_td1_table_is_refused_by_name() {
    let err = minor_band(&ThreadSpec::custom(3.0, 0.19, ThreadHand::Right)).unwrap_err();
    assert!(err.contains("0.19") && err.contains("0.2 mm"), "{err}");
}

#[test]
fn the_ends_of_the_pitch_range_are_sized() {
    assert!(tap_drill(&ThreadSpec::custom(10.0, 0.2, ThreadHand::Right)).is_ok());
    assert!(tap_drill(&ThreadSpec::custom(60.0, 6.0, ThreadHand::Right)).is_ok());
}

#[test]
fn a_size_that_is_not_a_thread_is_refused() {
    for (d, p) in [(f64::NAN, 1.0), (8.0, f64::NAN), (8.0, f64::INFINITY), (0.0, 1.0), (-8.0, 1.0), (8.0, 0.0), (8.0, -1.0), (1.0, 1.5)] {
        let spec = ThreadSpec::custom(d, p, ThreadHand::Right);
        assert!(tap_drill(&spec).unwrap_err().contains("is not a size"), "{d} {p}");
        assert!(minor_band(&spec).is_err(), "{d} {p}");
    }
}

/// A drill that the rule rounds above the band is refused, not returned: D 1.2666, P 0.2 has D1 1.0501, and 1.05 is under it, so the next step 1.10 is above the band top 1.0881.
#[test]
fn a_rounded_drill_that_leaves_the_band_is_refused() {
    let err = tap_drill(&ThreadSpec::custom(1.2666, 0.2, ThreadHand::Right)).unwrap_err();
    assert!(err.contains("outside the minor band"), "{err}");
}
