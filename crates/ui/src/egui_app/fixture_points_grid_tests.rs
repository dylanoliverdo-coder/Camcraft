//! #5960: unit tests of the fixture vertex grid glue (`fixture_points_grid.rs`).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;

const MM: Unit = Unit::Millimeters;

fn set(k: usize, col: usize, text: &str) -> Edit {
    Edit::Set { row: RowRef::Existing(row_key(k)), col, text: text.to_owned() }
}

fn spun() -> Vec<SpunPoint> {
    vec![SpunPoint::line(0.0, 0.0), SpunPoint::line(0.0, 10.0), SpunPoint::line(40.0, 10.0)]
}

fn tick(ctx: &Context) {
    // The textures delta must be taken (egui panics when it is dropped).
    ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
}

#[test]
fn a_bulge_reads_as_a_plain_number_and_bad_text_is_refused_by_name() {
    assert_eq!(parse_plain(2, " 0.4142 "), Ok(0.4142));
    assert_eq!(parse_plain(2, "-1"), Ok(-1.0));
    // The edges of main's range (a plain field, any finite number).
    assert_eq!(parse_plain(2, "1.7976931348623157e308"), Ok(f64::MAX));
    assert_eq!(parse_plain(2, "-1.7976931348623157e308"), Ok(f64::MIN));
    for bad in ["abc", "", "1e309", "-1e309", "NaN", "inf", "1,5"] {
        let e = parse_plain(2, bad).err().unwrap_or_default();
        assert!(e.starts_with("Point 2 bulge"), "{bad:?} -> {e:?}");
    }
    assert_eq!(shown_plain(0.41421), "0.4142");
    assert_eq!(shown_plain(-0.00001), "0");
}

#[test]
fn a_length_cell_is_refused_by_its_column_name() {
    assert_eq!(read(2, A, "12.5 mm", MM, SpunPoint::WHATS), Ok(12.5));
    assert_eq!(read(2, B, "-7", MM, ProfilePoint::WHATS), Ok(-7.0));
    assert_eq!(read(3, A, "1.7976931348623157e308", MM, SpunPoint::WHATS), Ok(f64::MAX));
    let e = read(3, B, "1e309", MM, SpunPoint::WHATS).err().unwrap_or_default();
    assert!(e.starts_with("Point 3 r must be a finite length in mm"), "{e}");
    let e = read(3, A, "abc", MM, ProfilePoint::WHATS).err().unwrap_or_default();
    assert!(e.starts_with("Point 3 u: \"abc\""), "{e}");
    assert!(read(3, 0, "1", MM, SpunPoint::WHATS).is_err() && read(3, ACTIONS, "1", MM, SpunPoint::WHATS).is_err());
}

#[test]
fn one_gesture_lands_whole_or_not_at_all() {
    let mut pts = spun();
    let before = pts.clone();
    let e = apply(&mut pts, &[set(2, B, "12"), set(3, BULGE, "x")], MM).err().unwrap_or_default();
    assert!(e.starts_with("Point 3 bulge"), "{e}");
    assert_eq!(pts, before, "a refused paste changes nothing");
    assert_eq!(apply(&mut pts, &[set(2, B, "12 mm"), set(3, A, "45"), set(3, BULGE, "0.5")], MM), Ok(()));
    assert_eq!((pts[1].r, pts[2].z, pts[2].bulge), (12.0, 45.0, 0.5));
    let new = Edit::Set { row: RowRef::New(0), col: A, text: "1".into() };
    assert!(apply(&mut pts, &[new], MM).is_err(), "a paste below the last point adds none");
    assert_eq!(apply(&mut pts, &[set(9, A, "1")], MM).err().unwrap_or_default(), "Point 9 is gone");
    assert_eq!(apply(&mut pts, &[set(2, ACTIONS, "1")], MM).err().unwrap_or_default(), "Point 2 cannot change here");
}

#[test]
fn an_extruded_vertex_lands_through_the_same_path() {
    let mut pts = vec![ProfilePoint::line(0.0, 0.0), ProfilePoint::line(40.0, 0.0), ProfilePoint::line(40.0, 20.0)];
    assert_eq!(apply(&mut pts, &[set(3, B, "25"), set(2, BULGE, "-0.25")], MM), Ok(()));
    assert_eq!((pts[2].v, pts[1].bulge), (25.0, -0.25));
}

#[test]
fn a_commit_of_the_shown_text_keeps_the_exact_value() {
    let mut pts = vec![SpunPoint { z: 1.234_567, r: 2.0, bulge: 0.123_456 }];
    assert_eq!(apply(&mut pts, &[set(1, A, "1.235 mm"), set(1, BULGE, "0.1235")], MM), Ok(()));
    assert_eq!((pts[0].z, pts[0].bulge), (1.234_567, 0.123_456), "no rounding by a commit that changed nothing");
    assert_eq!(apply(&mut pts, &[set(1, BULGE, "0.2")], MM), Ok(()));
    assert_eq!(pts[0].bulge, 0.2);
}

#[test]
fn the_registry_keeps_only_the_grids_drawn_in_the_last_frame() {
    let ctx = Context::default();
    let pts = spun();
    tick(&ctx);
    assert!(seen(&ctx, "a", &pts), "a new grid counts as moved");
    assert!(!seen(&ctx, "a", &pts), "the same draft is not");
    let mut next = pts.clone();
    next[1].r = 3.0;
    assert!(seen(&ctx, "a", &next), "a changed draft is");
    tick(&ctx);
    seen(&ctx, "b", &next);
    assert_eq!(registry_len(&ctx), 2);
    for _ in 0..3 {
        tick(&ctx);
        seen(&ctx, "b", &next);
    }
    assert_eq!(registry_len(&ctx), 1, "a was not drawn for two frames: gone");
    // A grid that missed a frame starts clean: its refusal is gone.
    set_refused(&ctx, "b", Some("x".into()));
    tick(&ctx);
    tick(&ctx);
    tick(&ctx);
    assert!(seen(&ctx, "b", &next), "b starts again");
    assert_eq!(refused(&ctx, "b"), None, "and its old refusal is dropped");
    assert_eq!(registry_len(&ctx), 1);
}
