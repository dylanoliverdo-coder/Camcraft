//! #5960: unit tests of the tool points grid glue (`tool_points_grid.rs`).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;

const MM: Unit = Unit::Millimeters;

#[test]
fn a_length_reads_with_or_without_its_unit_and_bad_text_is_refused_by_name() {
    assert_eq!(parse(2, "height", "12.5 mm", MM), Ok(12.5));
    assert_eq!(parse(2, "height", " -7 ", MM), Ok(-7.0), "main's range: any finite length");
    assert_eq!(shown(12.5, MM), "12.5");
    assert_eq!(shown(-0.0001, MM), "0");
    // The edges of main's range (`UNBOUNDED`, finite): the largest
    // finite lengths land, one step past them is refused by name.
    assert_eq!(parse(2, "arc", "1.7976931348623157e308", MM), Ok(f64::MAX));
    assert_eq!(parse(2, "arc", "-1.7976931348623157e308", MM), Ok(f64::MIN));
    for bad in ["abc", "", " mm", "1e309", "-1e309", "NaN", "inf", "-inf", "1,5"] {
        let e = parse(2, "radius", bad, MM).err().unwrap_or_default();
        assert!(e.starts_with("Point 2 radius"), "{bad:?} -> {e:?}");
    }
}

#[test]
fn an_inch_length_lands_in_mm_and_one_past_the_largest_is_refused() {
    let inch = Unit::Inches;
    assert_eq!(parse(1, "height", "1 in", inch), Ok(25.4));
    assert_eq!(shown(25.4, inch), "1");
    let e = parse(1, "height", "1e307", inch).err().unwrap_or_default();
    assert!(e.starts_with("Point 1 height must be a finite length in in"), "{e}");
}

fn set(k: usize, col: usize, text: &str) -> Edit {
    Edit::Set { row: RowRef::Existing(row_key(k)), col, text: text.to_owned() }
}

#[test]
fn one_gesture_lands_whole_or_not_at_all() {
    let mut pts = vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(0.0, 10.0), SpunPoint::line(40.0, 10.0)];
    let before = pts.clone();
    let e = apply(&mut pts, &[set(2, RADIUS, "12"), set(3, ARC, "x")], MM).err().unwrap_or_default();
    assert!(e.starts_with("Point 3 arc"), "{e}");
    assert_eq!(pts, before, "a refused paste changes nothing");
    assert_eq!(apply(&mut pts, &[set(2, RADIUS, "12 mm"), set(3, HEIGHT, "45"), set(3, ARC, "5")], MM), Ok(()));
    assert_eq!((pts[1].r, pts[2].z, pts[2].arc), (12.0, 45.0, 5.0));
    let new = Edit::Set { row: RowRef::New(0), col: HEIGHT, text: "1".into() };
    assert!(apply(&mut pts, &[new], MM).is_err(), "a paste below the last point adds none");
    assert_eq!(apply(&mut pts, &[set(9, HEIGHT, "1")], MM).err().unwrap_or_default(), "Point 9 is gone");
    assert_eq!(apply(&mut pts, &[set(2, ACTIONS, "1")], MM).err().unwrap_or_default(), "Point 2 cannot change here");
}

#[test]
fn a_commit_of_the_shown_text_keeps_the_exact_value() {
    let mut pts = vec![SpunPoint::line(1.234_567, 2.0)];
    assert_eq!(apply(&mut pts, &[set(1, HEIGHT, "1.235 mm"), set(1, HEIGHT, "1.235")], MM), Ok(()));
    assert_eq!(pts[0].z, 1.234_567, "no rounding by a commit that changed nothing");
    assert_eq!(apply(&mut pts, &[set(1, HEIGHT, "1.236")], MM), Ok(()));
    assert_eq!(pts[0].z, 1.236);
}

#[test]
fn parametric_rows_are_read_only() {
    let pts = vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(5.0, 3.0)];
    let mut src = Points { pts: &pts, u: MM, editable: false, ctl: 0.0, insert: None, remove: None };
    assert_eq!(src.set_cell(1, HEIGHT, "1").err().unwrap_or_default(), "Point 2 changes in Custom only");
    let mut src = Points { editable: true, ..src };
    assert_eq!(src.set_cell(1, HEIGHT, "1"), Ok(()));
    assert!(src.set_cell(1, 0, "1").is_err() && src.set_cell(1, ACTIONS, "1").is_err());
}
