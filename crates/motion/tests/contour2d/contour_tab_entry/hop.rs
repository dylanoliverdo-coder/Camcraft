//! 2D Contour tab hop height (#3685): a tab-to-tab hop rises to
//! `tab_top + 1` only where the whole rapid chord is proved clear, and never
//! below the plane its dive starts from. The oracle is the posted path: the
//! exact distance of each rapid chord below the stock top to the part
//! outline, and the direction of each plunge.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour_tab_hop).

use super::*;

/// The distance from `p` to the segment `a`-`b`.
fn point_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / ll).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

fn cross(o: Point2, a: Point2, b: Point2) -> f64 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// The exact distance between the segments `a`-`b` and `c`-`d` (0 where
/// they cross).
fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let (d1, d2) = (cross(c, d, a), cross(c, d, b));
    let (d3, d4) = (cross(a, b, c), cross(a, b, d));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    point_seg(a, c, d)
        .min(point_seg(b, c, d))
        .min(point_seg(c, a, b))
        .min(point_seg(d, a, b))
}

/// Each rapid with an XY chord below `top_z` stays out of the part and at
/// least `tool_radius` from its outline along the whole chord (exact
/// segment distance, no sampling).
fn assert_rapid_chords_outside_part(path: &Toolpath, part: &Region, top_z: f64, tool_radius: f64) {
    let verts = part.loops()[0].points();
    for m in &path.moves {
        let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
        if m.kind != MoveKind::Rapid || (a.x - b.x).hypot(a.y - b.y) <= 1e-6 {
            continue;
        }
        if m.from.z >= top_z - 1e-9 && m.to.z >= top_z - 1e-9 {
            continue;
        }
        assert!(
            !part.contains(a),
            "rapid below top_z starts inside the part: {m:?}"
        );
        let d = (0..verts.len())
            .map(|k| seg_seg(a, b, verts[k], verts[(k + 1) % verts.len()]))
            .fold(f64::INFINITY, f64::min);
        assert!(
            d >= tool_radius - 1e-6,
            "rapid chord below top_z comes {d:.4} < r={tool_radius} from the part: {m:?}"
        );
    }
}

/// No plunge moves up (#3685 review: a hop below `lead_top`).
fn assert_no_upward_plunge(path: &Toolpath) {
    for m in &path.moves {
        assert!(
            !(m.kind == MoveKind::Plunge && m.to.z > m.from.z + 1e-9),
            "plunge moves up: {m:?}"
        );
    }
}

/// #3685: a tab hop on a straight span rises to `tab_top + 1.0` (-14.3 on the
/// L-shape sheet) rather than `retract_z` (12.0), while a corner-spanning tab
/// whose rapid chord leaves the cleared kerf rises to `retract_z` (12.0).
#[test]
fn tab_hops_rise_to_tab_top_plus_clearance_and_keep_dive_depth_within_stepdown() {
    let tab_top = -18.3 + 3.0; // -15.3
    let want_hop = tab_top + 1.0; // -14.3
    let part = l_shape();

    // Lead::None: straight-span tab hops rise to -14.3; the corner-spanning
    // tab chord rises to retract_z (12.0) so it never crosses the part.
    let p_none = params(Lead::None, Links::PLANAR);
    let path_none = contour(&part, &p_none).unwrap();
    assert_rapid_chords_outside_part(&path_none, &part, p_none.top_z, R);
    assert_no_upward_plunge(&path_none);
    let none_rises: Vec<f64> = rises(&path_none)
        .into_iter()
        .filter(|&(from_z, _)| {
            (from_z - -18.0).abs() < 1e-9 || (from_z - p_none.bottom_z).abs() < 1e-9
        })
        .map(|(_, to_z)| to_z)
        .collect();
    assert_eq!(
        none_rises,
        vec![
            want_hop,
            want_hop,
            p_none.retract_z,
            want_hop,
            want_hop,
            p_none.retract_z
        ],
        "unexpected Lead::None tab hops: {none_rises:?}"
    );

    // Lead::Perpendicular: straight-span tab hops rise to -14.3, corner-spanning
    // tab hops stay at retract_z (12.0), and every descent stays within one
    // stepdown below the #3678 disc floor.
    let p = params(Lead::Perpendicular { length: 2.0 }, Links::PLANAR);
    let path = contour(&part, &p).unwrap();
    assert_rapid_chords_outside_part(&path, &part, p.top_z, R);
    assert_no_upward_plunge(&path);
    let final_rises: Vec<f64> = rises(&path)
        .into_iter()
        .filter(|&(from_z, _)| (from_z - p.bottom_z).abs() < 1e-9)
        .map(|(_, to_z)| to_z)
        .collect();
    assert!(
        !final_rises.is_empty(),
        "expected tab hops from Z {}",
        p.bottom_z
    );
    for z in &final_rises {
        assert!(
            (*z - want_hop).abs() < 1e-9 || (*z - p.retract_z).abs() < 1e-9,
            "tab hop rose to {z}, expected {want_hop} or {}",
            p.retract_z
        );
    }
    for d in descents(&path) {
        assert!(
            d.to_z >= d.floor_disc - STEP - 1e-6,
            "descent at {:?} from {} to {} exceeds one stepdown below disc floor {}",
            d.at,
            d.from_z,
            d.to_z,
            d.floor_disc
        );
    }
}

#[test]
fn single_level_tab_hops_clear_stock_top() {
    // Perpendicular lead with large stepdown: e2 sits outside the -15.3 kerf,
    // so disc_floor is stock top (0.0) and tab hops must stay at retract_z (12.0).
    let mut p = params(Lead::Perpendicular { length: 2.0 }, Links::PLANAR);
    p.stepdown = 30.0;
    let path = contour(&l_shape(), &p).unwrap();
    for m in &path.moves {
        if m.kind == MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6 {
            assert!(
                m.from.z >= p.top_z - 1e-9 && m.to.z >= p.top_z - 1e-9,
                "rapid XY move dropped below stock top {}: {:?}",
                p.top_z,
                m
            );
        }
    }

    // First-level tabbed pass (uncut_floor == None): Lead::None must also
    // stay above stock top rather than dropping to tab_top + 1.0.
    let mut p_first = params(Lead::None, Links::PLANAR);
    p_first.bottom_z = -2.0;
    p_first.tab_height = 2.0;
    p_first.stepdown = 30.0;
    let path_first = contour(&l_shape(), &p_first).unwrap();
    for m in &path_first.moves {
        if m.kind == MoveKind::Rapid && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) > 1e-6 {
            assert!(
                m.from.z >= p_first.top_z - 1e-9 && m.to.z >= p_first.top_z - 1e-9,
                "first-level tabbed rapid XY move dropped below stock top {}: {:?}",
                p_first.top_z,
                m
            );
        }
    }
}

/// #3685 review, probe A: a 1 x 2.5 mm ear on a straight edge stands
/// between the chord samples of a tab hop. The low hop must not carry the
/// rapid through it: the whole chord is proved clear, or the hop stays high.
#[test]
fn a_narrow_ear_between_tab_windows_keeps_the_hop_rapid_out_of_the_part() {
    let pts = [
        (0.0, 0.0),
        (120.0, 0.0),
        (120.0, 80.0),
        (46.0, 80.0),
        (46.0, 82.5),
        (45.0, 82.5),
        (45.0, 80.0),
        (0.0, 80.0),
    ];
    let part = Region::new(vec![
        Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap(),
    ])
    .unwrap();
    let mut p = params(Lead::None, Links::PLANAR);
    p.tool_diameter = 2.0;
    p.tab_count = 6;
    p.tab_width = 24.0;
    let path = contour(&part, &p).unwrap();
    assert_rapid_chords_outside_part(&path, &part, p.top_z, 1.0);
    assert_no_upward_plunge(&path);
}

/// #3685 review, probe B: a linear lead with a 5 mm lead height puts the
/// dive's start plane above `tab_top + 1`. The hop keeps the higher plane,
/// so no plunge moves up.
#[test]
fn a_lead_height_above_the_low_hop_keeps_every_plunge_going_down() {
    let mut p = params(Lead::Linear { length: 2.0 }, Links::PLANAR);
    p.links.approach.lead_height = 5.0;
    let part = l_shape();
    let path = contour(&part, &p).unwrap();
    assert_no_upward_plunge(&path);
    assert_rapid_chords_outside_part(&path, &part, p.top_z, R);
}
