//! Pins of the multi-axis Deburr on convex outer loops and mixed loops
//! (#5943): turns away from the tool join at their mitre when the two
//! segments share one axis, excuse only material inside the joined
//! chamfers (never an obstacle beside the corner or past a free end),
//! and bound sharp reversals.
use super::{params, run};
use crate::cl::{MoveKind, Toolpath};
use crate::finishing3d::DeburrEdges;
use crate::geometry::{cube, Point3, Triangle};
use crate::multiaxis::{multiaxis_deburr, AxisDeburrParams, DeburrAxisMode};

const TOP: f64 = 20.0;
const WIDTH: f64 = std::f64::consts::SQRT_2;
const TOOL_R: f64 = 3.0;

fn mouth(arc: usize) -> Vec<(f64, f64)> {
    let (hx, hy, r) = (15.0, 10.0, 4.0);
    if arc == 0 {
        return vec![(hx, hy), (-hx, hy), (-hx, -hy), (hx, -hy)];
    }
    let mut out = Vec::new();
    for (k, (cx, cy)) in [(hx - r, hy - r), (r - hx, hy - r), (r - hx, r - hy), (hx - r, r - hy)].into_iter().enumerate() {
        for i in 0..=arc {
            let th = (k as f64 + i as f64 / arc as f64) * std::f64::consts::FRAC_PI_2;
            out.push((cx + r * th.cos(), cy + r * th.sin()));
        }
    }
    out
}

fn outline(arc: usize) -> Vec<(f64, f64)> {
    mouth(arc).into_iter().map(|(x, y)| (x * 2.5, y * 2.5)).collect()
}

fn window_block(arc: usize) -> Vec<Triangle> {
    let inner = mouth(arc);
    let n = inner.len();
    let at = |(x, y): (f64, f64), k: f64, z: f64| Point3::new(x * k, y * k, z);
    let mut f = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        let (it0, it1, ot0, ot1) = (at(inner[i], 1.0, TOP), at(inner[j], 1.0, TOP), at(inner[i], 2.5, TOP), at(inner[j], 2.5, TOP));
        let (ib0, ib1, ob0, ob1) = (at(inner[i], 1.0, 0.0), at(inner[j], 1.0, 0.0), at(inner[i], 2.5, 0.0), at(inner[j], 2.5, 0.0));
        for (a, b, c) in [
            (it0, ot0, ot1),
            (it0, ot1, it1),
            (ib0, ob1, ob0),
            (ib0, ib1, ob1),
            (ob0, ob1, ot1),
            (ob0, ot1, ot0),
            (ib0, it1, ib1),
            (ib0, it0, it1),
        ] {
            f.push(Triangle { a, b, c });
        }
    }
    f
}

fn loop_params(mode: DeburrAxisMode, tilt: f64) -> AxisDeburrParams {
    let mut p = params(mode, tilt);
    p.base.width = WIDTH;
    p.base.top_z = TOP;
    p.base.bottom_z = 10.0;
    p.base.clearance_z = 60.0;
    p.base.min_edge_angle_deg = 30.0;
    p
}

fn len(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

fn seg_dist((x, y): (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let u = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - u * dx).hypot(y - a.1 - u * dy)
}

fn round(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len();
    (0..n).map(|i| (pts[i].0 - pts[(i + 1) % n].0).hypot(pts[i].1 - pts[(i + 1) % n].1)).sum()
}

fn on_outline(p: &Point3) -> bool {
    (p.x.abs() > 16.0 || p.y.abs() > 11.0) && (p.z - TOP).abs() < 1e-6
}

fn outline_breaks(path: &Toolpath) -> Vec<&[Point3]> {
    path.breaks.iter().map(|b| b.edge.as_slice()).filter(|e| e.iter().all(on_outline)).collect()
}

fn outline_cut(path: &Toolpath) -> f64 {
    outline_breaks(path).iter().flat_map(|e| e.windows(2)).map(|w| len(w[0], w[1])).sum()
}

fn outer_cut_tips(path: &Toolpath) -> Vec<Point3> {
    let mut out = Vec::new();
    let mut at: Option<Point3> = None;
    for m in &path.moves {
        if let Some(from) = at.filter(|f| {
            m.kind == MoveKind::Feed && (f.z - m.to.z).abs() < 1e-9 && m.to.z < TOP && (m.to.x.abs() > 16.0 || m.to.y.abs() > 11.0)
        }) {
            assert!(m.axis.is_some_and(|a| (a[2] - 1.0).abs() < 1e-9), "the outline is cut upright, got {:?}", m.axis);
            for i in 0..=8 {
                let u = f64::from(i) / 8.0;
                out.push(Point3::new(from.x + (m.to.x - from.x) * u, from.y + (m.to.y - from.y) * u, m.to.z));
            }
        }
        at = Some(m.to);
    }
    out
}

fn wall_dist(pts: &[(f64, f64)], tip: &Point3) -> f64 {
    let n = pts.len();
    (0..n).map(|i| seg_dist((tip.x, tip.y), pts[i], pts[(i + 1) % n])).fold(f64::INFINITY, f64::min)
}

fn assert_whole_outline(path: &Toolpath, pts: &[(f64, f64)], spread: f64, what: &str) {
    let breaks = outline_breaks(path);
    assert_eq!(breaks.len(), 1, "{what}: one closed piece round the outline; notes: {:?}", path.notes);
    let edge = breaks[0];
    assert!(len(edge[0], edge[edge.len() - 1]) < 1e-9, "{what}: the outline piece closes on its start");
    let (cut, all) = (outline_cut(path), round(pts));
    assert!((cut - all).abs() < 1e-6, "{what}: breaks {cut:.3} mm of the {all:.3} mm outline; notes: {:?}", path.notes);
    assert!(path.breaks.iter().all(|b| b.is_sane() && b.volume.is_some()), "{what}: each break is framed and sane");
    let tips = outer_cut_tips(path);
    assert!(tips.len() > 8 * pts.len(), "{what}: each outer wall is ridden");
    let rise = TOP - tips[0].z;
    let setback = WIDTH / (2.0 * 45f64.to_radians().sin());
    let d = TOOL_R - rise;
    assert!((rise - d - setback).abs() < 1e-9, "{what}: setback {setback}, got {}", rise - d);
    for tip in &tips {
        let w = wall_dist(pts, tip);
        assert!(w >= d - 1e-9, "{what}: tip {tip:?} stands {w} from an outer wall, the break allows {d}");
        assert!(w <= d * spread + 1e-9, "{what}: tip {tip:?} stands {w} off the walls, more than a mitre ({})", d * spread);
    }
}

#[test]
fn a_rounded_convex_outline_is_broken_all_the_way_round() {
    let pts = outline(6);
    for (mode, tilt) in [(DeburrAxisMode::Axis5, 30.0), (DeburrAxisMode::Axis5, 85.0), (DeburrAxisMode::Axis4, 85.0)] {
        let path = run(&window_block(6), &loop_params(mode, tilt)).expect("the rounded block breaks");
        assert!(
            !path.notes.iter().any(|n| n.contains("unsafe entry/exit sweep")),
            "{mode:?} at {tilt} deg skipped stretches: {:?}",
            path.notes
        );
        assert_whole_outline(&path, &pts, 1.0 / 7.5f64.to_radians().cos(), &format!("{mode:?} at {tilt} deg"));
    }
}

#[test]
fn a_sharp_convex_outline_rides_in_one_mitred_piece() {
    let pts = outline(0);
    let facets = window_block(0);
    // Picking the sharp outer outline excludes the four degree-3 vertical
    // corner creases, so the outline chains into one closed mitred piece.
    let mut chain: Vec<Point3> = pts.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let picked = multiaxis_deburr(&facets, &loop_params(DeburrAxisMode::Axis5, 30.0), &DeburrEdges { include: &[chain], exclude: &[] })
        .expect("picked sharp outline breaks");
    assert_whole_outline(&picked, &pts, std::f64::consts::SQRT_2, "picked sharp outer outline");
    // Unpicked automatic deburr on the same sharp block cuts the entire
    // outer perimeter too (no skipped segments), even though degree-3
    // vertical corner creases split the graph before riding.
    let auto = run(&facets, &loop_params(DeburrAxisMode::Axis5, 30.0)).expect("automatic sharp block breaks");
    assert!(auto.notes.is_empty(), "sharp block skipped stretches: {:?}", auto.notes);
    let (cut, all) = (outline_cut(&auto), round(&pts));
    assert!((cut - all).abs() < 1e-6, "auto breaks {cut:.3} mm of {all:.3} mm");
}

/// Extrude a simple CCW polygon in XY from `z = 0` to `z = TOP` with an
/// outward wall draft (`flare` mm wider along the outward normal at `z = 0`).
fn extrude_ccw(top_pts: &[(f64, f64)], bot_pts: &[(f64, f64)], triangles_top: &[[usize; 3]]) -> Vec<Triangle> {
    let n = top_pts.len();
    let t = |i: usize| Point3::new(top_pts[i].0, top_pts[i].1, TOP);
    let b = |i: usize| Point3::new(bot_pts[i].0, bot_pts[i].1, 0.0);
    let mut f = Vec::new();
    for &[i, j, k] in triangles_top {
        f.push(Triangle { a: t(i), b: t(j), c: t(k) });
        f.push(Triangle { a: b(i), b: b(k), c: b(j) });
    }
    for i in 0..n {
        let j = (i + 1) % n;
        f.push(Triangle { a: b(i), b: b(j), c: t(j) });
        f.push(Triangle { a: b(i), b: t(j), c: t(i) });
    }
    f
}

/// An L-shaped plate in XY (5 sharp 90-deg convex outer corners and
/// 1 sharp 90-deg concave inner corner in one closed loop).
fn l_plate() -> (Vec<Triangle>, Vec<(f64, f64)>) {
    let pts = vec![(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (20.0, 20.0), (20.0, 40.0), (0.0, 40.0)];
    let tris = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    (extrude_ccw(&pts, &pts, &tris), pts)
}

#[test]
fn a_mixed_concave_and_convex_loop_rides_all_the_way_round_in_one_piece() {
    let (facets, pts) = l_plate();
    let mut chain: Vec<Point3> = pts.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let edges = DeburrEdges { include: &[chain], exclude: &[] };
    let path = multiaxis_deburr(&facets, &loop_params(DeburrAxisMode::Axis5, 30.0), &edges).expect("L-plate breaks");
    assert_eq!(path.breaks.len(), 1, "one closed piece round the mixed L-plate; notes: {:?}", path.notes);
    let edge = &path.breaks[0].edge;
    assert!(len(edge[0], edge[edge.len() - 1]) < 1e-9, "L-plate piece closes on its start");
    let cut: f64 = edge.windows(2).map(|w| len(w[0], w[1])).sum();
    let all = round(&pts);
    assert!((cut - all).abs() < 1e-6, "breaks {cut:.3} mm of {all:.3} mm; notes: {:?}", path.notes);
    let mut tips = Vec::new();
    let mut at: Option<Point3> = None;
    for m in &path.moves {
        if let Some(from) = at.filter(|f| m.kind == MoveKind::Feed && (f.z - m.to.z).abs() < 1e-9 && m.to.z < TOP) {
            for i in 0..=8 {
                let u = f64::from(i) / 8.0;
                tips.push(Point3::new(from.x + (m.to.x - from.x) * u, from.y + (m.to.y - from.y) * u, m.to.z));
            }
        }
        at = Some(m.to);
    }
    assert!(!tips.is_empty());
    let d = TOOL_R - (TOP - tips[0].z);
    for tip in &tips {
        let w = wall_dist(&pts, tip);
        assert!(w >= d - 1e-9, "tip {tip:?} stands {w} from an L-plate wall, the break allows {d}");
        assert!(w <= d * std::f64::consts::SQRT_2 + 1e-9, "tip {tip:?} stands {w} off L-plate walls");
    }
}

#[test]
fn an_obstacle_beside_a_convex_corner_or_past_a_free_run_end_is_refused() {
    // 1. A low step/post right outside a 60-deg acute convex corner, below TOP:
    //    must never be excused by the corner's chamfer union.
    let acute_pts = vec![(-30.0, -30.0), (0.0, 0.0), (-30.0, 0.0)];
    // Make CCW: (-30, -30), (0, 0), (-30, 0) has positive signed area.
    let mut acute = extrude_ccw(&acute_pts, &acute_pts, &[[0, 1, 2]]);
    // Obstacle just past the acute vertex (0, 0) at x in [0.2, 2.0], y in [-1.5, 0.5], z in [0, 19.8].
    let obs_lo = (0.2, -1.5);
    let obs_hi = (2.0, 0.5);
    acute.extend(cube(Point3::new(obs_lo.0, obs_lo.1, 0.0), Point3::new(obs_hi.0, obs_hi.1, TOP - 0.2)).facets.iter().copied());
    let mut chain: Vec<Point3> = acute_pts.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let edges = DeburrEdges { include: &[chain], exclude: &[] };
    let path = multiaxis_deburr(&acute, &loop_params(DeburrAxisMode::Axis5, 0.0), &edges).expect("clear stretches still cut");
    assert!(path.notes.iter().any(|n| n.contains("were skipped")), "obstacle at acute corner must skip: {:?}", path.notes);
    let mut at: Option<Point3> = None;
    for m in &path.moves {
        if let Some(from) = at.filter(|f| m.kind == MoveKind::Feed && (f.z - m.to.z).abs() < 1e-9 && m.to.z < TOP) {
            for i in 0..=8 {
                let u = f64::from(i) / 8.0;
                let tip = Point3::new(from.x + (m.to.x - from.x) * u, from.y + (m.to.y - from.y) * u, m.to.z);
                let cone_r = (TOP - 0.2 - tip.z).max(0.0);
                let dist = (obs_lo.0 - tip.x).max(tip.x - obs_hi.0).max(0.0).hypot((obs_lo.1 - tip.y).max(tip.y - obs_hi.1).max(0.0));
                assert!(dist >= cone_r - 1e-6, "tip {tip:?} gouges acute-corner obstacle (dist {dist} < cone_r {cone_r})");
            }
        }
        at = Some(m.to);
    }

    // 2. An obstacle past the free end of a picked open segment on the outer
    //    outline stays refused (the open run end is closed).
    let mut open_facets = window_block(6);
    let block_lo = (27.6, 23.0);
    let block_hi = (32.0, 26.0);
    open_facets.extend(cube(Point3::new(block_lo.0, block_lo.1, TOP - 0.3), Point3::new(block_hi.0, block_hi.1, TOP + 2.0)).facets.iter().copied());
    // Pick only the top straight edge ending at (27.5, 25.0, TOP): open end at (27.5, 25.0).
    let open_chain = [vec![Point3::new(-27.5, 25.0, TOP), Point3::new(27.5, 25.0, TOP)]];
    let open_edges = DeburrEdges { include: &open_chain, exclude: &[] };
    let open_path = multiaxis_deburr(&open_facets, &loop_params(DeburrAxisMode::Axis5, 0.0), &open_edges).expect("clear part of open run cuts");
    assert!(open_path.notes.iter().any(|n| n.contains("were skipped")), "obstacle past free end must skip: {:?}", open_path.notes);
    for tip in outer_cut_tips(&open_path) {
        let rise = TOP - tip.z;
        let dist = (block_lo.0 - tip.x).max(tip.x - block_hi.0).max(0.0).hypot((block_lo.1 - tip.y).max(tip.y - block_hi.1).max(0.0));
        assert!(dist >= rise - 1e-6, "tip {tip:?} touches obstacle past free end (dist {dist} < {rise})");
    }
}

#[test]
fn a_convex_block_over_one_corner_keeps_the_neighbour_uncut_and_cuts_the_rest_in_one_piece() {
    let pts = outline(6);
    let mut facets = window_block(6);
    // Block over the upper half of the (+X, +Y) R10 corner of the outline.
    let (lo, hi) = ((30.0, 22.0), (42.0, 30.0));
    facets.extend(cube(Point3::new(lo.0, lo.1, TOP + 0.5), Point3::new(hi.0, hi.1, TOP + 4.0)).facets.iter().copied());
    let path = run(&facets, &loop_params(DeburrAxisMode::Axis5, 30.0)).expect("clear outline still cuts");
    assert!(path.notes.iter().any(|n| n.contains("were skipped")), "blocked corner must skip: {:?}", path.notes);
    assert_eq!(outline_breaks(&path).len(), 1, "clear part of convex outline stays one piece across the seam");
    let (cut, all) = (outline_cut(&path), round(&pts));
    assert!(cut > 0.7 * all && cut < all - 4.0, "breaks {cut:.2} mm of {all:.2} mm");
    let tips = outer_cut_tips(&path);
    let rise = TOP - tips[0].z;
    let cut_mids: Vec<(f64, f64)> = outline_breaks(&path)
        .iter()
        .flat_map(|e| e.windows(2))
        .map(|w| (0.5 * (w[0].x + w[1].x), 0.5 * (w[0].y + w[1].y)))
        .collect();
    let uncut: Vec<_> = (0..pts.len())
        .map(|i| (pts[i], pts[(i + 1) % pts.len()]))
        .filter(|&(a, b)| cut_mids.iter().all(|&m| seg_dist(m, a, b) > 1e-6))
        .collect();
    assert!(!uncut.is_empty());
    for tip in &tips {
        let bdist = (lo.0 - tip.x).max(tip.x - hi.0).max(0.0).hypot((lo.1 - tip.y).max(tip.y - hi.1).max(0.0));
        assert!(bdist >= rise + 0.5 - 1e-9, "tip {tip:?} touches block");
        assert!(wall_dist(&pts, tip) >= TOOL_R - rise - 1e-9, "tip {tip:?} is too near an outer wall");
        for &(a, b) in &uncut {
            let w = seg_dist((tip.x, tip.y), a, b);
            assert!(w >= rise - 1e-9, "tip {tip:?} cuts {} mm into uncut outer wall", rise - w);
        }
    }
}

#[test]
fn a_drafted_convex_plate_cuts_all_the_way_round() {
    // A 30 x 20 x 20 frustum with 10-deg outward wall draft (100-deg top edge
    // wedge) cut by a matching 100-deg cone so all four edges share the
    // upright +Z axis: the corner ridge flares outward past both segment end
    // planes and needs the wedge-bounded outward corner in BreakRegion.
    let flare = TOP * 10f64.to_radians().tan();
    let top_pts = vec![(-15.0, -10.0), (15.0, -10.0), (15.0, 10.0), (-15.0, 10.0)];
    let bot_pts = vec![(-15.0 - flare, -10.0 - flare), (15.0 + flare, -10.0 - flare), (15.0 + flare, 10.0 + flare), (-15.0 - flare, 10.0 + flare)];
    let facets = extrude_ccw(&top_pts, &bot_pts, &[[0, 1, 2], [0, 2, 3]]);
    let mut chain: Vec<Point3> = top_pts.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let edges = DeburrEdges { include: &[chain], exclude: &[] };
    let mut p = loop_params(DeburrAxisMode::Axis5, 30.0);
    p.base.tip_angle_deg = 100.0;
    let path = multiaxis_deburr(&facets, &p, &edges).expect("drafted convex plate breaks");
    assert!(path.notes.is_empty(), "drafted convex plate skipped stretches: {:?}", path.notes);
    assert_eq!(path.breaks.len(), 1, "one closed piece round drafted plate; notes: {:?}", path.notes);
    let edge = &path.breaks[0].edge;
    assert!(len(edge[0], edge[edge.len() - 1]) < 1e-9, "drafted plate piece closes");
    let cut: f64 = edge.windows(2).map(|w| len(w[0], w[1])).sum();
    assert!((cut - round(&top_pts)).abs() < 1e-6, "breaks {cut:.3} mm of {:.3} mm", round(&top_pts));
}

#[test]
fn a_needle_convex_reversal_breaks_instead_of_flying_past_the_mitre_cap() {
    // A thin 10-deg triangular blade (170-deg convex turn at the tip):
    // extending the tip lines to a mitre would fly ~11.4 * d past the vertex.
    let half_y = 40.0 * 5f64.to_radians().tan();
    let pts = vec![(-40.0, -half_y), (0.0, 0.0), (-40.0, half_y)];
    let facets = extrude_ccw(&pts, &pts, &[[0, 1, 2]]);
    let mut chain: Vec<Point3> = pts.iter().map(|&(x, y)| Point3::new(x, y, TOP)).collect();
    chain.push(chain[0]);
    let edges = DeburrEdges { include: &[chain], exclude: &[] };
    let p = loop_params(DeburrAxisMode::Axis5, 30.0);
    let path = multiaxis_deburr(&facets, &p, &edges).expect("needle blade breaks");
    assert!(!path.breaks.is_empty());
    for m in &path.moves {
        if m.kind == MoveKind::Feed && m.to.z < TOP {
            assert!(
                m.to.x <= p.tool_diameter + 1e-6,
                "tip {m:?} flew past the convex mitre cap beyond x = {}",
                p.tool_diameter
            );
        }
    }
}
