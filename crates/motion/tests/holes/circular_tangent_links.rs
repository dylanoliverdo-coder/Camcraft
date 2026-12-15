//! #5872: tangent links in flat Circular - tight stepovers (no chord-secant
//! false crossings), opposite-sense helices (externally tangent and S-turn),
//! concentric wide-helix fallback, exact-integer rc/stepover with PassStart::Inside,
//! and smooth engagement ramp on Inside ring-to-ring links (avoiding the
//! full-stepover radial slot spike).
//!
//! Provenance: our own fixtures over the Circular kernel and verify crossing
//! law; no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (circular, circular_flat, descent), camcraft_sim::verify (crossing).

use std::f64::consts::PI;

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{CircularParams, PassStart, circular};
use camcraft_motion::verify::crossed_pairs;

fn dummy_region(c: Point2, r: f64) -> Region {
    let sq = |x: f64, y: f64| Point2::new(c.x + x, c.y + y);
    Region::new(vec![Loop::new(vec![sq(-r, -r), sq(r, -r), sq(r, r), sq(-r, r)]).unwrap()]).unwrap()
}

fn xy_tangent(m: &Move, at_start: bool) -> Option<Point2> {
    if let Some(arc) = m.arc {
        let p = if at_start { m.from } else { m.to };
        let (dx, dy) = (p.x - arc.center.x, p.y - arc.center.y);
        let r = dx.hypot(dy);
        if r <= 1e-12 {
            return None;
        }
        return Some(if arc.ccw {
            Point2::new(-dy / r, dx / r)
        } else {
            Point2::new(dy / r, -dx / r)
        });
    }
    let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
    let len = dx.hypot(dy);
    (len > 1e-12).then_some(Point2::new(dx / len, dy / len))
}

fn assert_level_tangent_and_crossing_free(path: &Toolpath, center: Point2, z: f64, label: &str) {
    assert!(crossed_pairs(path, 0.01).is_empty(), "{label}: crossings at 0.01");
    assert!(crossed_pairs(path, 0.001).is_empty(), "{label}: crossings at 0.001");
    let level_feeds: Vec<usize> = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            m.kind == MoveKind::Feed && (m.from.z - z).abs() < 1e-9 && (m.to.z - z).abs() < 1e-9
        })
        .map(|(i, _)| i)
        .collect();
    assert!(!level_feeds.is_empty(), "{label}: expected planar feeds at Z{z}");
    let last_ring_idx = level_feeds
        .iter()
        .copied()
        .rev()
        .find(|&i| {
            path.moves[i]
                .arc
                .is_some_and(|a| (a.center.x - center.x).hypot(a.center.y - center.y) < 1e-6)
        })
        .expect("last ring arc");
    for &i in &level_feeds {
        if i <= last_ring_idx {
            assert!(
                path.moves[i].arc.is_some(),
                "{label}: straight feed at move {i}: {:?}",
                path.moves[i]
            );
        }
    }
    let first_planar = level_feeds[0];
    assert!(first_planar > 0, "{label}: expected helix move before first planar move");
    for i in (first_planar - 1)..last_ring_idx {
        let (m0, m1) = (&path.moves[i], &path.moves[i + 1]);
        if m0.kind != MoveKind::Feed || m1.kind != MoveKind::Feed {
            continue;
        }
        let t0 = xy_tangent(m0, false).expect("t0");
        let t1 = xy_tangent(m1, true).expect("t1");
        let dot = t0.x * t1.x + t0.y * t1.y;
        assert!(
            dot > 0.9999,
            "{label}: corner at moves {i}->{}: dot={dot:.6} ({:.2} deg)\n  m0={m0:?}\n  m1={m1:?}",
            i + 1,
            dot.clamp(-1.0, 1.0).acos().to_degrees()
        );
    }
}

/// #5872: tight stepovers, opposite-sense helices (both climb/helix_cw
/// combinations), concentric wide-helix Inside fallback, and exact-integer
/// rc/stepover Inside pockets all stay tangent with zero crossings.
#[test]
fn circular_flat_tight_stepover_and_opposite_sense_helix_stay_tangent_and_crossing_free() {
    let cases = [
        // Tight stepovers on small and large radii (chord-secant crossing edge case).
        ("tight-R15-0.5-out", 15.0, 6.0, 0.5, 1.5, PassStart::Outside),
        ("tight-R15-0.25-in", 15.0, 6.0, 0.25, 1.0, PassStart::Inside),
        ("tight-R50-0.5-out", 50.0, 10.0, 0.5, 2.0, PassStart::Outside),
        // Exact integer rc/stepover with PassStart::Inside (rc = 6.0, stepover = 2.0).
        ("exact-int-in", 9.0, 6.0, 2.0, 1.5, PassStart::Inside),
        // Concentric wide-helix fallback on Inside (rc = 4.0, r0 = 1.0, r1 = 4.0, rh = 3.0 -> 2*rh - r0 = 5 > 4).
        ("wide-helix-concentric-in", 7.0, 6.0, 3.0, 3.0, PassStart::Inside),
    ];
    let centers = [
        Point2::new(14.0, -3.5),
        // #5572 off-grid center: sub-micron offset must still take the tangent helix cleanly.
        Point2::new(-20.000_001_5, 0.000_000_51),
    ];
    for center in centers {
        for (name, radius, tool_d, stepover, helix_r, pass_start) in cases {
            for climb in [true, false] {
                for helix_cw in [false, true] {
                    let mut links = Links::PLANAR;
                    links.approach.helix_cw = helix_cw;
                    let p = CircularParams {
                        pass_start,
                        links,
                        center,
                        radius,
                        vault: false,
                        bottom_z: 17.0,
                        top_z: 20.0,
                        tool_diameter: tool_d,
                        stock_to_leave: 0.0,
                        stepover,
                        stepdown: 3.0,
                        clearance_z: 30.0,
                        retract_z: Some(25.0),
                        feed: 1000.0,
                        plunge_feed: 300.0,
                        climb,
                        entry: Entry3D::Helix,
                        helix_radius: helix_r,
                    };
                    let label = format!("{name}/c=({:.7},{:.7})/climb={climb}/helix_cw={helix_cw}", center.x, center.y);
                    let path = circular(&dummy_region(center, radius + 5.0), &p)
                        .unwrap_or_else(|e| panic!("{label}: {e}"));
                    // Skip strict helix-to-ring tangency only if the wide-helix opposite-sense case
                    // legitimately stood down to a ramp (2*rh - r0 > rc leaves no opposite-sense room).
                    if path.notes.iter().any(|n| n.contains("stands down to a ramp")) {
                        assert!(crossed_pairs(&path, 0.01).is_empty(), "{label}: crossings after stand-down");
                        continue;
                    }
                    assert_level_tangent_and_crossing_free(&path, center, 17.0, &label);
                }
            }
        }
    }
}

/// #5872: on the issue's Inside pocket (R15, D12, stepover 4 -> rings 1, 5, 9),
/// the tangent arc from ring R5 to ring R9 ramps engagement smoothly from 0 deg
/// and stays well below the old 176 deg full-stepover radial slot spike.
#[test]
fn circular_flat_inside_tangent_link_avoids_full_width_stepover_spike() {
    let center = Point2::new(14.0, 0.0);
    let r_tool = 6.0;
    let p = CircularParams {
        pass_start: PassStart::Inside,
        links: Links::PLANAR,
        center,
        radius: 15.0,
        vault: false,
        bottom_z: 17.0,
        top_z: 20.0,
        tool_diameter: 2.0 * r_tool,
        stock_to_leave: 0.0,
        stepover: 4.0,
        stepdown: 3.0,
        clearance_z: 40.0,
        retract_z: Some(25.0),
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
    };
    let path = circular(&dummy_region(center, 20.0), &p).expect("legal inside circular");
    // Find the tangent link arc from ring R5 to ring R9 at Z17.
    let link = path
        .moves
        .iter()
        .find(|m| {
            m.kind == MoveKind::Feed
                && (m.from.z - 17.0).abs() < 1e-9
                && m.arc.is_some_and(|a| (a.center.x - center.x).hypot(a.center.y - center.y) >= 1e-6)
                && ((m.from.x - center.x).hypot(m.from.y - center.y) - 5.0).abs() < 1e-5
                && ((m.to.x - center.x).hypot(m.to.y - center.y) - 9.0).abs() < 1e-5
        })
        .expect("tangent link arc from ring R5 to R9");
    let arc = link.arc.expect("arc");
    let arc_r = (link.from.x - arc.center.x).hypot(link.from.y - arc.center.y);
    let start_ang = (link.from.y - arc.center.y).atan2(link.from.x - arc.center.x);
    let cleared_r = 5.0 + r_tool; // Ring R5 cleared the disk of radius 11.0 around `center`.
    let mut start_deg = 0.0;
    let mut peak_deg = 0.0f64;
    let steps = 180;
    for s in 0..=steps {
        let phi = start_ang + PI * (s as f64) / (steps as f64);
        let px = arc.center.x + arc_r * phi.cos();
        let py = arc.center.y + arc_r * phi.sin();
        let (tx, ty) = (-phi.sin(), phi.cos()); // CCW tangent
        let (nx, ny) = (-ty, tx);
        let mut engaged = 0usize;
        let rays = 180;
        for k in 0..rays {
            let a = -0.5 * PI + PI * (k as f64 + 0.5) / (rays as f64);
            let qx = px + r_tool * (a.cos() * tx + a.sin() * nx);
            let qy = py + r_tool * (a.cos() * ty + a.sin() * ny);
            if (qx - center.x).hypot(qy - center.y) > cleared_r + 1e-9 {
                engaged += 1;
            }
        }
        let deg = 180.0 * (engaged as f64) / (rays as f64);
        if s == 0 {
            start_deg = deg;
        }
        peak_deg = peak_deg.max(deg);
    }
    assert!(start_deg <= 2.0, "engagement must start smoothly near 0 deg, got {start_deg:.1} deg");
    assert!(
        peak_deg < 105.0,
        "tangent arc peak engagement must stay well under the old 176 deg full-stepover spike, got {peak_deg:.1} deg"
    );
}

/// #5872 quick-pass fix: on Outside multi-ring flat Circular when a lifted link
/// restarts onto an inner ring (`rho < rc`) with a wide helix radius (`2*r - rho > rc`),
/// the concentric fallback must stay inside `rho + stepover` so it never proposes
/// a helix/link crossing an already-cut outer ring.
#[test]
fn circular_flat_outside_inner_ring_restart_bounds_concentric_helix() {
    let center = Point2::new(0.0, 0.0);
    let mut links = Links::PLANAR;
    links.pass = Link::Retract;
    // tool_r = 10, rc = 6, stepover = 2 -> rings 6, 4, 2.
    // On inner ring rho = 2 with r = 5: 2*r - rho = 8 > rc = 6 (direct fails)
    // and r = 5 > rho + stepover = 4 (concentric fallback must not cross ring 4).
    let p = CircularParams {
        pass_start: PassStart::Outside,
        links,
        center,
        radius: 16.0,
        vault: false,
        bottom_z: 17.0,
        top_z: 20.0,
        tool_diameter: 20.0,
        stock_to_leave: 0.0,
        stepover: 2.0,
        stepdown: 3.0,
        clearance_z: 30.0,
        retract_z: Some(25.0),
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        entry: Entry3D::Helix,
        helix_radius: 5.0,
    };
    let path = circular(&dummy_region(center, 25.0), &p).expect("legal outside circular with retract links");
    assert!(crossed_pairs(&path, 0.01).is_empty(), "crossings at 0.01");
    assert!(crossed_pairs(&path, 0.001).is_empty(), "crossings at 0.001");
    // Every ring (6, 4, 2) must be entered cleanly without a crossing stand-down note.
    assert!(
        !path.notes.iter().any(|n| n.contains("stands down")),
        "bounded concentric fallback should pick a smaller valid helix instead of standing down: {:?}",
        path.notes
    );
}
