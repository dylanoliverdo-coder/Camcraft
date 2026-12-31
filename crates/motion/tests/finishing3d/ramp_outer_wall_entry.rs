//! #8417: 3D Finish Ramp enters a vertical outer wall via a certified ring ramp
//! instead of refusing a plain rectangular block, while genuinely blocked or
//! downward-facing entries still refuse by name.
//! Gate map: covers camcraft_motion::finishing3d (rings, rings_ramp, center_cut).
//! Provenance: synthetic prisms matching the issue #8417 public dimensions.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::finishing3d::{
    Finish3DParams, FinishPattern, GapLink, center_cut_guard_shaped, parallel, swarf,
};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::plunge_law::{Solid, first_solid_plunge_as};
use camcraft_motion::stock_sim::dist_seg_tri;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// Closed prism: counter-clockwise `(y, z)` profile extruded along `x in [0, length]`.
pub(crate) fn prism(profile: &[(f64, f64)], length: f64) -> Vec<Triangle> {
    let mut tris = Vec::new();
    let ear_fan = |x: f64, flip: bool, out: &mut Vec<Triangle>| {
        let mut idx: Vec<usize> = (0..profile.len()).collect();
        let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        while idx.len() > 2 {
            let mut cut = false;
            for k in 0..idx.len() {
                let i = idx[(k + idx.len() - 1) % idx.len()];
                let j = idx[k];
                let l = idx[(k + 1) % idx.len()];
                let (a, b, c) = (profile[i], profile[j], profile[l]);
                let inside_any = idx.iter().any(|&m| {
                    m != i
                        && m != j
                        && m != l
                        && cross(a, b, profile[m])
                            .min(cross(b, c, profile[m]))
                            .min(cross(c, a, profile[m]))
                            >= 0.0
                });
                if cross(a, b, c) > 1e-12 && !inside_any {
                    let (pa, pb, pc) = (p3(x, a.0, a.1), p3(x, b.0, b.1), p3(x, c.0, c.1));
                    if flip {
                        out.push(Triangle::new(pc, pb, pa));
                    } else {
                        out.push(Triangle::new(pa, pb, pc));
                    }
                    idx.remove(k);
                    cut = true;
                    break;
                }
            }
            assert!(cut, "invalid prism profile");
        }
    };
    ear_fan(length, false, &mut tris);
    ear_fan(0.0, true, &mut tris);
    for k in 0..profile.len() {
        let a = profile[k];
        let b = profile[(k + 1) % profile.len()];
        let (p, q, r, s) = (p3(0.0, a.0, a.1), p3(0.0, b.0, b.1), p3(length, b.0, b.1), p3(length, a.0, a.1));
        tris.push(Triangle::new(p, q, r));
        tris.push(Triangle::new(p, r, s));
    }
    tris
}

pub(crate) fn ramp_params(top_z: f64, bottom_z: f64) -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: Some(0.5),
        tool_diameter: 3.175,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: top_z + 10.0,
        retract_z: Some(top_z + 5.0),
        top_z,
        bottom_z,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: true,
        entry_ramp: true,
        min_step: None,
        ramp_angle: 15.0,
        steep_stepover: None,
        pencil_reference: None,
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

/// Exact swept-ball clearance check for every move against every model facet.
fn assert_no_gouge(path: &Toolpath, facets: &[Triangle], r: f64, tol: f64) {
    let limit = r - tol - 1e-4;
    for (idx, m) in path.moves.iter().enumerate() {
        for (a, b) in m.segments3(0.01) {
            let ca = p3(a.x, a.y, a.z + r);
            let cb = p3(b.x, b.y, b.z + r);
            for f in facets {
                let d = dist_seg_tri(ca, cb, f);
                assert!(
                    d >= limit,
                    "move {idx} ({:?} {:?} -> {:?}) gouged by {:.4} mm (dist {d:.4} < {limit:.4})",
                    m.kind,
                    a,
                    b,
                    r - d
                );
            }
        }
    }
}

#[test]
fn ramp_finishes_plain_rectangular_block_with_waterlines_on() {
    let facets = prism(&[(0.0, 0.0), (14.0, 0.0), (14.0, 3.0), (0.0, 3.0)], 20.0);
    let p = ramp_params(3.0, 0.0);
    let r = p.tool_diameter * 0.5;
    let path = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |q| parallel(&facets, q),
    )
    .expect("plain rectangular block must generate with Ramp and waterlines on");

    assert!(
        !path.notes.iter().any(|n| n.contains("ramp entry") && n.contains("refused")),
        "unexpected refused ramp note: {:?}",
        path.notes
    );
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < 1.4),
        "expected vertical-wall waterline rings below z = 1.4"
    );
    // Tight stock matching the 20 x 14 x 3 block (`fit_stock(sides=[0]*6)`).
    let stock_fp = Region::new(vec![Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(20.0, 0.0),
        Point2::new(20.0, 14.0),
        Point2::new(0.0, 14.0),
    ])
    .expect("stock loop")])
    .expect("stock footprint");
    assert_eq!(
        first_solid_plunge_as(&path, r, &Solid { top: 3.0, footprint: Some(&stock_fp) }, true),
        None,
        "ring ramp entry must not plunge axially into stock"
    );
    assert_no_gouge(&path, &facets, r, p.tolerance);
}

#[test]
fn ramp_finishes_stepped_block_with_waterlines_on() {
    let facets = prism(
        &[(0.0, 0.0), (14.0, 0.0), (14.0, 2.0), (9.0, 2.0), (9.0, 5.0), (5.0, 5.0), (5.0, 2.0), (0.0, 2.0)],
        20.0,
    );
    let p = ramp_params(5.0, 0.0);
    let r = p.tool_diameter * 0.5;
    let path = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |q| parallel(&facets, q),
    )
    .expect("stepped block must generate with Ramp and waterlines on");

    assert!(
        !path.notes.iter().any(|n| n.contains("ramp entry") && n.contains("refused")),
        "unexpected refused ramp note: {:?}",
        path.notes
    );
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < 3.4 && m.to.z > 2.0),
        "expected upper-boss wall ring"
    );
    assert!(
        path.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < 1.0),
        "expected lower-base wall ring"
    );
    assert_no_gouge(&path, &facets, r, p.tolerance);
}

/// Closed solid of revolution around +Z for a `(radius, z)` profile starting
/// and ending on the Z axis (`r = 0`).
pub(crate) fn revolved_solid(profile: &[(f64, f64)], sides: usize) -> Vec<Triangle> {
    let mut tris = Vec::new();
    let ring_pt = |r: f64, z: f64, i: usize| {
        let a = std::f64::consts::TAU * (i % sides) as f64 / sides as f64;
        p3(r * a.cos(), r * a.sin(), z)
    };
    for w in profile.windows(2) {
        let ((r0, z0), (r1, z1)) = (w[0], w[1]);
        for i in 0..sides {
            let (a0, a1) = (ring_pt(r0, z0, i), ring_pt(r0, z0, i + 1));
            let (b0, b1) = (ring_pt(r1, z1, i), ring_pt(r1, z1, i + 1));
            if r0 > 1e-12 && r1 > 1e-12 {
                tris.push(Triangle::new(a0, a1, b1));
                tris.push(Triangle::new(a0, b1, b0));
            } else if r0 <= 1e-12 && r1 > 1e-12 {
                tris.push(Triangle::new(p3(0.0, 0.0, z0), b1, b0));
            } else if r0 > 1e-12 && r1 <= 1e-12 {
                tris.push(Triangle::new(p3(0.0, 0.0, z1), a0, a1));
            }
        }
    }
    tris
}

#[test]
fn overhang_blocks_both_downward_contact_and_colliding_ring_ramp() {
    // Mushroom solid of revolution: radius-6 stem (z = 0..12) beneath a
    // radius-12 cap (z = 12..14). Calling `swarf` (`trim_columns = false`)
    // sends the under-cap rings directly to `rings_ramp::plan_entry`, pinning
    // both the downward-facing normal guard (`DOWNWARD_NZ`) and the exact
    // swept-ball clearance guard (`seg_clears_exact`).
    let facets = revolved_solid(
        &[(0.0, 0.0), (6.0, 0.0), (6.0, 12.0), (12.0, 12.0), (12.0, 14.0), (0.0, 14.0)],
        24,
    );
    let mut p = ramp_params(10.0, 2.0);
    p.tool_diameter = 4.0;
    p.clearance_z = 20.0;
    p.retract_z = Some(15.0);

    let path = swarf(&facets, &p, 1.0, 0.0).expect("swarf generates path with refusal notes");
    assert!(
        path.notes.iter().any(|n| n.contains("the contact faces down")),
        "expected downward-facing overhang refusal note; got {:?}",
        path.notes
    );
    assert!(
        path.notes.iter().any(|n| n.contains("the ring ramp bites the wall")),
        "expected exact swept-ball ring-ramp collision refusal note; got {:?}",
        path.notes
    );
    assert_no_gouge(&path, &facets, p.tool_diameter * 0.5, p.tolerance);
}

fn drafted_block(deg: f64, w: f64, h: f64) -> Vec<Triangle> {
    let draft = h * deg.to_radians().tan();
    let bot = w * 0.5;
    let top = bot + draft;
    let v = [
        p3(-bot, -bot, 0.0), p3(bot, -bot, 0.0), p3(bot, bot, 0.0), p3(-bot, bot, 0.0),
        p3(-top, -top, h), p3(top, -top, h), p3(top, top, h), p3(-top, top, h),
    ];
    let q = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v[a], v[b], v[c]), Triangle::new(v[a], v[c], v[d])];
    let mut facets = Vec::new();
    facets.extend(q(0, 3, 2, 1));
    facets.extend(q(4, 5, 6, 7));
    facets.extend(q(0, 1, 5, 4));
    facets.extend(q(1, 2, 6, 5));
    facets.extend(q(2, 3, 7, 6));
    facets.extend(q(3, 0, 4, 7));
    facets
}

fn waterline_params(top: f64, bottom: f64, ramp_angle: f64) -> Finish3DParams {
    let mut p = ramp_params(top, bottom);
    p.pattern = FinishPattern::Waterline;
    p.tool_diameter = 4.0;
    p.tolerance = 0.03;
    p.clearance_z = 20.0;
    p.retract_z = Some(15.0);
    p.ramp_angle = ramp_angle;
    p.stepover = Some(0.5);
    p
}

#[test]
fn drafted_block_short_open_run_does_not_abort_whole_waterline_finish() {
    // #8584 (post-#8583): 20x20x10 mm block with 0.1 deg outward draft, 4 mm
    // ball, tol 0.03, clearance 10 mm above top, ramp 1 deg still fails at
    // z 5.5909 on main due to a short trimmed open run hitting the lap cap.
    use camcraft_motion::finishing3d::waterline;
    let facets = drafted_block(0.1, 20.0, 10.0);
    let p = waterline_params(10.0, 0.0, 1.0);
    let path = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| waterline(&facets, cfg),
    )
    .expect("short open run must not refuse whole finish");
    assert!(!path.moves.is_empty(), "finish must produce moves");
    assert!(
        path.lost.iter().any(|n| n.contains("short open ring runs skipped")
            && n.contains("z 5.5909")
            && n.contains("ramp angle 1.0 deg")
            && n.contains("steeper ramp")),
        "expected skipped-short note in path.lost naming level & ramp angle; got {:?}",
        path.lost
    );
    // Skipped runs must never fall back to an unproved straight plunge:
    // every plunge must end on an earlier cut or above the skipped level.
    let plunges: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).collect();
    let below_skipped = plunges.iter().filter(|m| (m.to.z - 5.5909).abs() < 1e-3).count();
    assert_eq!(below_skipped, 0, "no plunge may land at skipped level z 5.5909: {plunges:?}");
    assert_no_gouge(&path, &facets, 2.0, p.tolerance);
}

#[test]
fn all_skipped_short_runs_refuse_with_lap_cap_reason() {
    use camcraft_motion::finishing3d::waterline;
    let facets = drafted_block(0.1, 20.0, 10.0);
    let p = waterline_params(5.6, 5.5, 1.0);
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| waterline(&facets, cfg),
    )
    .expect_err("all-skipped range must still refuse");
    let msg = err.to_string();
    assert!(
        msg.contains("lap cap") && msg.contains("ramp angle") && msg.contains("lower clearance plane"),
        "expected lap-cap refusal naming remedies, got: {msg}"
    );
}

#[test]
fn small_closed_ring_exceeding_lap_cap_is_still_refused_by_name() {
    use camcraft_motion::finishing3d::waterline;
    let facets = drafted_block(0.0, 2.0, 10.0);
    // Ramp 0.1 deg starting mid-wall (top_z 5.0, no cut above) on a closed
    // 2x2 ring exceeds MAX_RAMP_LAPS (64) and must still refuse by name.
    let p = waterline_params(5.0, 0.0, 0.1);
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |cfg| waterline(&facets, cfg),
    )
    .expect_err("closed ring exceeding lap cap must refuse by name");
    let msg = err.to_string();
    assert!(
        msg.contains("ramp entry at z") && msg.contains("the ring ramp exceeds the lap cap"),
        "expected closed-ring lap-cap refusal, got: {msg}"
    );
}

#[test]
fn zero_ramp_angle_vertical_wall_entry_is_still_refused_by_name() {
    // Safety guardrail: when the ring ramp cannot be built (zero ramp angle),
    // the operation refuses by name instead of silently plunging into stock.
    let facets = prism(&[(0.0, 0.0), (14.0, 0.0), (14.0, 3.0), (0.0, 3.0)], 20.0);
    let mut p = ramp_params(3.0, 0.0);
    p.ramp_angle = 0.0;
    let err = center_cut_guard_shaped(
        "3D Finish",
        true,
        &Solid { top: f64::INFINITY, footprint: None },
        true,
        &p,
        |q| parallel(&facets, q),
    )
    .expect_err("zero ramp angle on a vertical wall must refuse by name");
    let msg = err.to_string();
    assert!(
        msg.contains("ramp entry at z") && msg.contains("refused"),
        "expected named ramp entry refusal: {msg}"
    );
}
