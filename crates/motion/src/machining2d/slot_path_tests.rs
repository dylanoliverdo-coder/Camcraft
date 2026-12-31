//! Pins of the curved slot centerline (#2912): its corner and gap
//! refusals, its bend law and its offset rows.

use super::*;

/// (0, 0) -> (10, 0), a quarter arc R 5 about (10, 5) to (15, 5), on to (15, 20).
fn hook() -> Vec<CenterPiece> {
    vec![
        CenterPiece::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) },
        CenterPiece::Arc { c: Point2::new(10.0, 5.0), r: 5.0, start: -PI / 2.0, sweep: PI / 2.0 },
        CenterPiece::Line { a: Point2::new(15.0, 5.0), b: Point2::new(15.0, 20.0) },
    ]
}

fn near(p: Point2, x: f64, y: f64) -> bool {
    (p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9
}

/// The least distance from `p` to the polyline `pts`.
fn off(p: Point2, pts: &[Point2]) -> f64 {
    pts.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_tangent_line_arc_chain_is_a_centerline() {
    let Ok(path) = CenterPath::new(hook()) else { panic!("a tangent chain is a centerline") };
    let (a, b) = path.ends();
    assert!(near(a, 0.0, 0.0) && near(b, 15.0, 20.0), "{a:?} {b:?}");
    assert!((path.length() - (10.0 + 2.5 * PI + 15.0)).abs() < 1e-9, "{}", path.length());
    assert_eq!(path.tightest().map(|t| t.0), Some(5.0));
    let rev = path.reversed();
    assert_eq!(rev.ends(), (b, a));
    let t = rev.tangent(false);
    assert!(near(t, 0.0, -1.0), "the reversed walk starts down: {t:?}");
    let rot = path.rotated(Point2::new(0.0, 0.0), PI / 2.0);
    let (ra, rb) = rot.ends();
    assert!(near(ra, 0.0, 0.0) && (rb.x + 20.0).abs() < 1e-9 && (rb.y - 15.0).abs() < 1e-9, "{rb:?}");
}

#[test]
fn a_sharp_corner_and_a_gap_are_refused_by_name() {
    let corner = vec![
        CenterPiece::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) },
        CenterPiece::Line { a: Point2::new(10.0, 0.0), b: Point2::new(10.0, 10.0) },
    ];
    let e = CenterPath::new(corner).expect_err("a 90 degree corner").to_string();
    assert!(e.contains("sharp corner of 90.0 deg at (10.000, 0.000)"), "{e}");
    // Just over the tolerance is a corner; just under it is tangent.
    for (deg, ok) in [(0.49, true), (0.51, false)] {
        let t = f64::to_radians(deg);
        let pieces = vec![
            CenterPiece::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) },
            CenterPiece::Line { a: Point2::new(10.0, 0.0), b: Point2::new(10.0 + 10.0 * t.cos(), 10.0 * t.sin()) },
        ];
        assert_eq!(CenterPath::new(pieces).is_ok(), ok, "{deg} deg");
    }
    let gap = vec![
        CenterPiece::Line { a: Point2::new(0.0, 0.0), b: Point2::new(10.0, 0.0) },
        CenterPiece::Line { a: Point2::new(10.5, 0.0), b: Point2::new(20.0, 0.0) },
    ];
    let e = CenterPath::new(gap).expect_err("a gap").to_string();
    assert!(e.contains("0.500 mm gap"), "{e}");
    assert!(CenterPath::new(Vec::new()).is_err());
    let nan = vec![CenterPiece::Line { a: Point2::new(f64::NAN, 0.0), b: Point2::new(1.0, 0.0) }];
    assert!(CenterPath::new(nan).is_err());
}

#[test]
fn a_bend_tighter_than_the_half_width_is_refused_and_the_exact_one_passes() {
    let Ok(path) = CenterPath::new(hook()) else { panic!("centerline") };
    assert!(path.bend_law(10.0).is_ok(), "R 5 holds a 10 mm slot");
    assert!(path.bend_law(10.02).is_ok(), "inside the 0.01 mm tolerance");
    let e = path.bend_law(10.04).expect_err("R 5 under a 10.04 mm slot");
    assert!(e.contains("bends at a radius of 5.000 mm") && e.contains("10.000 mm wide or less"), "{e}");
    assert!(path.bend_law(f64::NAN).is_err(), "a NaN width never passes");
}

#[test]
fn each_row_point_lies_its_offset_off_the_walk() {
    let Ok(path) = CenterPath::new(hook()) else { panic!("centerline") };
    let walk = path.sample(1e-6);
    for d in [-3.0, -1.0, 0.0, 2.0, 3.0] {
        let row = path.row(d, PATH_SAG);
        assert!(row.len() > 4, "the arc is sampled: {}", row.len());
        for p in &row {
            let o = off(*p, &walk);
            assert!((o - d.abs()).abs() < 2.0 * PATH_SAG, "d = {d}: {p:?} lies {o} off the walk");
        }
        // Left of the walk: the first point is `d` above the start.
        assert!(near(row[0], 0.0, d), "{:?}", row[0]);
    }
}

#[test]
fn the_curved_room_judges_the_ends_and_the_bend_and_turns_with_the_frame() {
    use crate::machining2d::SlotBound;
    let Ok(path) = CenterPath::new(hook()) else { panic!("centerline") };
    let Ok(room) = SlotBound::from_path(path) else { panic!("a curved room") };
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(15.0, 20.0));
    assert_eq!(room.centerline(), Some((a, b)));
    assert!(room.judge(a, b, 10.0).is_ok() && room.judge(b, a, 10.0).is_ok(), "either order");
    let e = room.judge(a, Point2::new(15.0, 21.0), 10.0).expect_err("an end off the chain").to_string();
    assert!(e.contains("are not the ends of the picked centerline"), "{e}");
    let e = room.judge(a, b, 12.0).expect_err("R 5 under a 12 mm slot").to_string();
    assert!(e.contains("the slot does not fit the selection") && e.contains("bends at a radius of 5.000 mm"), "{e}");
    assert!(room.fit().is_err(), "a centerline seeds no width");
    let Ok(turned) = room.rotated_xy(Point2::new(0.0, 0.0), PI / 2.0) else { panic!("turned") };
    let Some((ta, tb)) = turned.centerline() else { panic!("still a centerline") };
    assert!(near(ta, 0.0, 0.0) && (tb.x + 20.0).abs() < 1e-9 && (tb.y - 15.0).abs() < 1e-9, "{tb:?}");
    assert!(turned.center_path().is_some_and(|p| p.pieces().len() == 3));
}
