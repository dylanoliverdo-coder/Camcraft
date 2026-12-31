//! Tests of the straight way up of a tilted tool (#9847); our own shapes. The
//! last position and the undercut are those of the issue.

use super::*;
use crate::geometry::cube;
use crate::stock_sim::Dexel;
use crate::tools::ToolGeom;

/// The 16 mm end mill of the issue, with a 44 mm holder.
fn mill() -> Cutter {
    Cutter::flat(&ToolGeom { radius: 8.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 8.0, shank_len: 30.0, holder_radius: 22.0, holder_len: 35.0 })
}

/// At `tip`, the head at B `b_deg`.
fn at(tip: [f64; 3], b_deg: f64) -> WayOut {
    let (s, c) = b_deg.to_radians().sin_cos();
    WayOut { tip: Point3::new(tip[0], tip[1], tip[2]), axis: [s, 0.0, c], up: [0.0, 0.0, 1.0], nose: None }
}

/// [`at`] with the nose of the built-in tilting head, 90 x 110.
fn with_nose(tip: [f64; 3], b_deg: f64) -> WayOut {
    WayOut { nose: Some((45.0, 110.0)), ..at(tip, b_deg) }
}

/// The block of the issue with no pocket: X-20..20, Y-30..30, Z0..70, its +X
/// side undercut by 30 degrees from Z 50 down.
fn undercut() -> Vec<Triangle> {
    let foot = 20.0 - 50.0 * 30f64.to_radians().tan();
    let ring = [[-20.0, 0.0], [foot, 0.0], [20.0, 50.0], [20.0, 70.0], [-20.0, 70.0]];
    let p = |k: usize, y: f64| Point3::new(ring[k % 5][0], y, ring[k % 5][1]);
    let mut out = Vec::new();
    for k in 0..5 {
        out.push(Triangle::new(p(k, -30.0), p(k + 1, 30.0), p(k + 1, -30.0)));
        out.push(Triangle::new(p(k, -30.0), p(k, 30.0), p(k + 1, 30.0)));
    }
    for k in 1..4 {
        out.push(Triangle::new(p(0, -30.0), p(k, -30.0), p(k + 1, -30.0)));
        out.push(Triangle::new(p(0, 30.0), p(k + 1, 30.0), p(k, 30.0)));
    }
    out
}

fn block() -> Vec<Triangle> {
    cube(Point3::new(-20.0, -30.0, 0.0), Point3::new(20.0, 30.0, 70.0)).facets.to_vec()
}

/// How deep the tool goes in: the allowance that just clears it, mm.
fn depth(way: &WayOut, solid: &[Triangle]) -> f64 {
    let (mut lo, mut hi) = (0.0, 7.9);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if way.meets(solid, &mill(), mid) == Some(true) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// The last posted position of the issue goes into the block over it as deep
/// as the issue measured on the posted text: 4.72 mm by its first method.
#[test]
fn the_last_position_of_the_issue_goes_into_the_part() {
    let way = at([17.557, 6.0, -4.232], 120.0);
    let deep = depth(&way, &undercut());
    assert!((deep - 4.72).abs() < 0.05, "{deep}");
    assert_eq!(way.stands_in(&undercut(), &mill(), 0.01), Some(false), "it stands clear before it goes up");
    assert!((way.tilt_deg() - 120.0).abs() < 1e-9);
}

/// 15 mm further out along the tool the way up is clear, and so is each lean
/// up to the side: the clearance along the tool is then on the way up too.
#[test]
fn a_tool_that_is_out_or_not_past_upright_is_clear() {
    let (s, c) = 120f64.to_radians().sin_cos();
    let out = at([17.557 + 15.0 * s, 6.0, -4.232 + 15.0 * c], 120.0);
    assert_eq!(out.meets(&undercut(), &mill(), 0.01), Some(false));
    for b in [30.0, 60.0, 90.0] {
        let (s, c) = f64::to_radians(b).sin_cos();
        // 5 mm over the top corner, along the tool.
        let out = 20.0 * s + 70.0 * c + 5.0;
        assert_eq!(at([out * s, 0.0, out * c], b).meets(&block(), &mill(), 0.01), Some(false), "B{b}");
    }
}

/// The holder counts as the flute does.
#[test]
fn a_block_over_the_holder_alone_is_met() {
    let way = at([0.0, 0.0, 0.0], 120.0);
    // The holder starts 55 mm from the tip, at X 47.6.
    let over = cube(Point3::new(60.0, -5.0, 40.0), Point3::new(70.0, 5.0, 50.0)).facets.to_vec();
    assert_eq!(way.meets(&over, &mill(), 0.01), Some(true));
    let short = Cutter { shank_len: 5.0, holder_len: 5.0, ..mill() };
    assert_eq!(way.meets(&over, &short, 0.01), Some(false));
}

/// What cannot be read is not clear.
#[test]
fn an_unreadable_solid_or_direction_gives_no_verdict() {
    let way = at([17.557, 6.0, -4.232], 120.0);
    let mut bad = undercut();
    bad[0].a.x = f64::NAN;
    assert_eq!(way.meets(&bad, &mill(), 0.01), None);
    assert_eq!(WayOut { axis: [f64::NAN, 0.0, 1.0], ..way }.meets(&block(), &mill(), 0.01), None);
}

/// The height field agrees with the mesh, also for a tool on its side and one
/// that is upright.
#[test]
fn the_columns_agree_with_the_mesh() {
    let solid = block();
    let grid = Dexel::from_facets(&solid, 0.5).expect("grid");
    let cols = Columns::of_grid(&grid);
    let rows = [
        ([17.557, 6.0, -4.232], 120.0),
        ([40.0, 0.0, -10.0], 120.0),
        ([19.0, 0.0, 30.0], 90.0),
        ([25.0, 0.0, 30.0], 90.0),
        ([0.0, 0.0, 60.0], 0.0),
        ([0.0, 0.0, 75.0], 0.0),
        ([25.0, 0.0, 72.0], 30.0),
        ([22.0, 0.0, 40.0], 30.0),
    ];
    for (tip, b) in rows {
        let way = at(tip, b);
        assert_eq!(Some(way.meets_columns(&cols, 0.0, &mill(), 0.01)), way.meets(&solid, &mill(), 0.01), "{tip:?} B{b}");
    }
    // Cut down to its floor, the block is gone, also for a tool that is under it.
    let gone = Dexel::block(-20.0, -30.0, 20.0, 30.0, 0.0, 0.5).expect("grid");
    let from_below = at([17.557, 6.0, -4.232], 120.0);
    assert!(!from_below.meets_columns(&Columns::of_grid(&gone), 0.0, &mill(), 0.01));
    assert!(from_below.meets_columns(&Columns::of_grid(&gone), -1.0, &mill(), 0.01), "a skin of 1 mm stands");
}

/// #10026: the nose stands on the holder, 90 mm from the tip, and counts as the
/// holder does. Without a nose the same way up is clear.
#[test]
fn a_block_over_the_nose_alone_is_met() {
    // At 120 degrees the nose is from X 78 to X 173 along its axis.
    let over = cube(Point3::new(140.0, -5.0, 40.0), Point3::new(150.0, 5.0, 50.0)).facets.to_vec();
    let grid = Dexel::from_facets(&over, 0.5).expect("grid");
    let cols = Columns::of_grid(&grid);
    for (way, want) in [(with_nose([0.0; 3], 120.0), true), (at([0.0; 3], 120.0), false)] {
        assert_eq!(way.meets(&over, &mill(), 0.01), Some(want));
        assert_eq!(way.nose_meets(&over, &mill(), 0.01), Some(want));
        assert_eq!(way.meets_columns(&cols, 0.0, &mill(), 0.01), want);
    }
    // Beside the nose, 46 mm from its axis: clear.
    let beside = cube(Point3::new(140.0, 46.0, 40.0), Point3::new(150.0, 56.0, 50.0)).facets.to_vec();
    assert_eq!(with_nose([0.0; 3], 120.0).meets(&beside, &mill(), 0.01), Some(false));
}

/// The rise takes the end of the nose over the metal too: it is lower than the
/// tip by the whole length when the tool comes from below.
#[test]
fn the_rise_is_long_enough_for_the_nose() {
    let solid = block();
    let corners = || solid.iter().flat_map(|t| [t.a, t.b, t.c]);
    for b in [120.0, 160.0, 179.0] {
        let way = with_nose([0.0, 0.0, -10.0], b);
        let end = way.tip.z + 200.0 * way.axis[2] - 45.0 * way.axis[0];
        assert!(end + way.over(corners(), &mill()) > 70.0, "B{b}");
    }
}

/// A nose that is no size gives no verdict.
#[test]
fn a_nose_that_cannot_be_read_gives_no_verdict() {
    let way = WayOut { nose: Some((f64::NAN, 110.0)), ..at([500.0, 0.0, 0.0], 120.0) };
    assert_eq!(way.meets(&block(), &mill(), 0.01), None);
}
