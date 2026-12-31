//! Pins of the run-out credit (#5638): where a piece stops inside an
//! edge, the declared break covers what the round end of the cone cut,
//! and the reach law bounds every cone point inside the cap.
use super::{feeds, params, run};
use crate::geometry::{cube, Point3, Triangle};
use crate::multiaxis::deburr_pose::{add, dot, scale, sub, Cross, Lean, Pose};
use crate::multiaxis::deburr_runout::reach;
use crate::multiaxis::DeburrAxisMode;

/// A 40 x 40 x 10 brick and a floating block over the middle of its
/// front top edge (y = 0, z = 10): the vertical entry of the stretches
/// under the block is unsafe, so the edge is cut in two pieces that
/// stop inside the one mesh segment.
fn brick_with_bridge() -> Vec<Triangle> {
    let mut facets = cube(Point3::ZERO, Point3::new(40.0, 40.0, 10.0)).facets.to_vec();
    facets.extend(cube(Point3::new(18.0, -3.0, 21.0), Point3::new(22.0, 1.0, 23.0)).facets.iter().copied());
    facets
}

#[test]
fn the_round_end_of_a_piece_inside_an_edge_is_declared_as_its_break() {
    let p = params(DeburrAxisMode::Axis5, 0.0);
    let path = run(&brick_with_bridge(), &p).expect("the clear stretches still cut");
    assert!(path.notes.iter().any(|n| n.contains("skipped")), "the bridge must skip stretches: {:?}", path.notes);
    // The posed tips on the front top edge: the 90-degree cone stands upright there.
    let tips: Vec<Point3> = feeds(&path).filter(|(q, a)| q.y < 2.0 && q.z > 7.0 && a[2] > 0.999).map(|(q, _)| q).collect();
    let left = tips.iter().filter(|q| q.x < 18.0).map(|q| q.x).fold(f64::NEG_INFINITY, f64::max);
    let right = tips.iter().filter(|q| q.x > 22.0).map(|q| q.x).fold(f64::INFINITY, f64::min);
    assert!(left > 2.0 && right < 38.0, "both ends of the edge cut: {tips:?}");
    assert!(!tips.iter().any(|q| (18.0..=22.0).contains(&q.x)), "no tip under the bridge: {tips:?}");
    let (mut cut, mut past_end) = (0usize, 0usize);
    for i in 0..=720 {
        let x = 2.0 + 0.05 * f64::from(i);
        for j in 1..=40 {
            let y = 0.025 * f64::from(j);
            // The cone of 6 mm at 90 degrees: its surface rises one for one
            // from the tip, up to its 3 mm radius.
            let z = tips
                .iter()
                .filter(|t| (x - t.x).hypot(y - t.y) <= 3.0)
                .map(|t| t.z + (x - t.x).hypot(y - t.y))
                .fold(f64::INFINITY, f64::min);
            if z >= 10.0 - 1e-6 {
                continue;
            }
            cut += 1;
            past_end += usize::from(x > left && x < right);
            let floor = path.breaks.iter().filter_map(|b| b.floor_below(x, y, 10.0)).fold(f64::INFINITY, f64::min);
            assert!(floor <= z + 1e-6, "the cone cuts ({x:.3}, {y:.3}) to z {z:.4}, but the declared break reaches {floor}");
        }
    }
    assert!(cut > 0 && past_end > 0, "the fixture must cut columns past a piece end: {cut} cut, {past_end} past an end");
}

/// The top front edge of a brick along +X: faces up and to the front.
fn front_edge() -> Cross {
    let r = std::f64::consts::FRAC_1_SQRT_2;
    Cross { o1: Point3::new(0.0, 0.5, -0.5), c: Point3::new(0.0, -r, -r), n: Point3::new(0.0, -r, r), wedge_deg: 90.0 }
}

fn lean(tip_deg: f64) -> Lean {
    let half = 0.5 * tip_deg.to_radians();
    Lean { mode: DeburrAxisMode::Axis5, half, flank: 3.0 / half.sin(), lean: 0.0, max_tilt_deg: 45.0, rotary: Point3::new(1.0, 0.0, 0.0) }
}

/// The farthest a cone point of `pose` stands past the end (the origin,
/// travel +X) inside the cap of setback `s`, by dense sampling.
fn sampled(lean: &Lean, cr: &Cross, s: f64, pose: &Pose, limit: f64) -> f64 {
    let (half, depth) = (0.5 * cr.chord(s), cr.depth(s));
    let a = Point3::new(pose.a[0], pose.a[1], pose.a[2]);
    let tip = sub(scale(cr.o1, s), scale(pose.g, 0.5 * lean.flank));
    let (height, tan_h) = (lean.flank * lean.half.cos(), lean.half.tan());
    let mut far: f64 = 0.0;
    for i in 0..=200 {
        let lambda = limit * f64::from(i) / 200.0;
        for j in 0..=40 {
            let sigma = -half + 2.0 * half * f64::from(j) / 40.0;
            for k in 0..=40 {
                let iota = depth * f64::from(k) / 40.0;
                let x = sub(add(Point3::new(lambda, 0.0, 0.0), scale(cr.c, sigma)), scale(cr.n, iota));
                let d = sub(x, tip);
                let along = dot(d, a);
                let radial = (dot(d, d) - along * along).max(0.0).sqrt();
                if (0.0..=height).contains(&along) && radial <= along * tan_h {
                    far = far.max(lambda);
                }
            }
        }
    }
    far
}

#[test]
fn the_reach_bounds_every_cone_point_in_the_cap_and_is_near_tight_without_lean() {
    let cr = front_edge();
    let t = Point3::new(1.0, 0.0, 0.0);
    for tip_deg in [60.0, 90.0, 120.0] {
        let ln = lean(tip_deg);
        for s in [0.5, 1.0, 1.5] {
            for lean_deg in [-30.0_f64, -10.0, 0.0, 10.0, 30.0] {
                let l = lean_deg.to_radians();
                let g = add(scale(cr.c, l.cos()), scale(t, l.sin()));
                let a = add(scale(g, ln.half.cos()), scale(cr.n, ln.half.sin()));
                let pose = Pose { a: [a.x, a.y, a.z], g };
                let bound = reach(&ln, &cr, s, &pose, t).expect("a finite pose has a bound");
                let back = reach(&ln, &cr, s, &pose, scale(t, -1.0)).expect("both ends have a bound");
                assert!((bound - back).abs() <= 1e-12, "the bound does not depend on the end: {bound} {back}");
                let far = sampled(&ln, &cr, s, &pose, 2.0 * bound + 1.0);
                assert!(far <= bound + 1e-9, "tip {tip_deg}, s {s}, lean {lean_deg}: a cone point {far} past the end, bound {bound}");
                if lean_deg == 0.0 && tip_deg == 90.0 && s < 1.2 {
                    assert!(far >= 0.9 * bound, "s {s}: the bound {bound} is loose, the cone reaches {far}");
                }
            }
        }
    }
}
