//! A waterline rides the wall of an opening the ball fits into: the
//! wall of a pocket, the chamfer round its mouth. The ring ladder kept
//! the outer loops of each level's forbidden-center region and dropped
//! every hole, because a hole is usually a wavefront buried in the
//! solid's own material. A hole whose stations a ball reaches down a
//! clear column stands in open air: the waterline pattern rides it
//! where the ball rests on a wall or a chamfer. A void under a lid, and
//! the rim of a hole the ball cannot enter, are not ridden.
//!
//! Gate map: covers camcraft_motion::finishing3d (rings, rings_overhang).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::finishing3d::{waterline, Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};

const R: f64 = 3.0; // a 6 mm ball
const TOL: f64 = 0.05;
const TOP: f64 = 10.0;
const FLOOR: f64 = 2.0;
/// The pocket's outline: 20 x 12 in a 40 x 30 block.
const POCKET: ((f64, f64), (f64, f64)) = ((10.0, 30.0), (9.0, 21.0));

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(out: &mut Vec<Triangle>, p: [Point3; 4]) {
    out.push(Triangle::new(p[0], p[1], p[2]));
    out.push(Triangle::new(p[0], p[2], p[3]));
}

/// A stepped block on an XY grid of cells: each cell stands to its
/// height (`None` = through), with top, bottom and every wall where a
/// neighbour (or the outside) stands lower.
fn block(xs: &[f64], ys: &[f64], h: &dyn Fn(usize, usize) -> Option<f64>) -> Vec<Triangle> {
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    let at = |i: isize, j: isize| {
        if i < 0 || j < 0 || i >= nx as isize || j >= ny as isize {
            None
        } else {
            h(i as usize, j as usize)
        }
    };
    let mut f = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let Some(z) = h(i, j) else { continue };
            let (x0, x1, y0, y1) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
            quad(&mut f, [p3(x0, y0, z), p3(x1, y0, z), p3(x1, y1, z), p3(x0, y1, z)]);
            quad(&mut f, [p3(x0, y0, 0.0), p3(x0, y1, 0.0), p3(x1, y1, 0.0), p3(x1, y0, 0.0)]);
            let (ii, jj) = (i as isize, j as isize);
            let sides = [
                (at(ii - 1, jj), [p3(x0, y1, 0.0), p3(x0, y0, 0.0)]),
                (at(ii + 1, jj), [p3(x1, y0, 0.0), p3(x1, y1, 0.0)]),
                (at(ii, jj - 1), [p3(x0, y0, 0.0), p3(x1, y0, 0.0)]),
                (at(ii, jj + 1), [p3(x1, y1, 0.0), p3(x0, y1, 0.0)]),
            ];
            for (n, [a, b]) in sides {
                let lo = n.unwrap_or(0.0);
                if lo < z {
                    let (a0, b0) = (p3(a.x, a.y, lo), p3(b.x, b.y, lo));
                    quad(&mut f, [a0, b0, p3(b.x, b.y, z), p3(a.x, a.y, z)]);
                }
            }
        }
    }
    f
}

/// A 40 x 30 x 10 block with a pocket 20 x 12, 8 deep, in its top; `lid`
/// closes the pocket's mouth with a skin at the top face, so the pocket
/// is a void no tool reaches.
fn pocketed_block(lid: bool) -> Vec<Triangle> {
    let ((px0, px1), (py0, py1)) = POCKET;
    let xs = [0.0, px0, px1, 40.0];
    let ys = [0.0, py0, py1, 30.0];
    let mut f = block(&xs, &ys, &|i, j| Some(if i == 1 && j == 1 { FLOOR } else { TOP }));
    if lid {
        quad(&mut f, [p3(px0, py0, TOP), p3(px1, py0, TOP), p3(px1, py1, TOP), p3(px0, py1, TOP)]);
    }
    f
}

fn wp() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 2.0 * R,
        tolerance: TOL,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: None,
        gap_link: GapLink::Jump,
        top_z: TOP,
        bottom_z: FLOOR,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    }
}

/// Ericson's closest point on a triangle, distance only.
fn pt_tri(p: Point3, t: &Triangle) -> f64 {
    let (ab, ac, ap) = (t.b - t.a, t.c - t.a, p - t.a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    let n = |u: Point3| u.dot(u).sqrt();
    let ax = |o: Point3, u: Point3, s: f64| p3(o.x + u.x * s, o.y + u.y * s, o.z + u.z * s);
    if d1 <= 0.0 && d2 <= 0.0 {
        return n(ap);
    }
    let bp = p - t.b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return n(bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return n(p - ax(t.a, ab, d1 / (d1 - d3)));
    }
    let cp = p - t.c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return n(cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return n(p - ax(t.a, ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return n(p - ax(t.b, t.c - t.b, (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let den = 1.0 / (va + vb + vc);
    n(p - ax(ax(t.a, ab, vb * den), ac, vc * den))
}

/// The deepest bite of the ball into `model` along every straight
/// feed, sampled at 0.05 mm - a bridge is judged along its length, not
/// only at its ends.
fn deepest_bite(t: &Toolpath, model: &[Triangle]) -> f64 {
    let mut worst = f64::NEG_INFINITY;
    for m in t.moves.iter().filter(|m| matches!(m.kind, MoveKind::Feed)) {
        let len = (m.to - m.from).dot(m.to - m.from).sqrt();
        // An arc is judged at its ends only: its chord is not the path.
        let n = if m.arc.is_some() { 1 } else { ((len / 0.05).ceil() as usize).max(1) };
        for k in 0..=n {
            let s = k as f64 / n as f64;
            let q = p3(
                m.from.x + (m.to.x - m.from.x) * s,
                m.from.y + (m.to.y - m.from.y) * s,
                m.from.z + (m.to.z - m.from.z) * s + R,
            );
            let d = model.iter().map(|f| pt_tri(q, f)).fold(f64::INFINITY, f64::min);
            worst = worst.max(R - d);
        }
    }
    worst
}

/// The same block and pocket, a 1 x 45 chamfer round the pocket's mouth: the mouth is 22 x 14 at the top face and
/// the walls start 1 under it.
fn chamfered_pocket() -> Vec<Triangle> {
    let ((px0, px1), (py0, py1)) = POCKET;
    let (mx0, mx1, my0, my1) = (px0 - 1.0, px1 + 1.0, py0 - 1.0, py1 + 1.0);
    let (foot, mut f) = (TOP - 1.0, Vec::new());
    // The block's bottom and outside, and its top round the mouth.
    quad(&mut f, [p3(0.0, 0.0, 0.0), p3(0.0, 30.0, 0.0), p3(40.0, 30.0, 0.0), p3(40.0, 0.0, 0.0)]);
    for (a, b) in [((0.0, 0.0), (40.0, 0.0)), ((40.0, 0.0), (40.0, 30.0)), ((40.0, 30.0), (0.0, 30.0)), ((0.0, 30.0), (0.0, 0.0))] {
        quad(&mut f, [p3(a.0, a.1, 0.0), p3(b.0, b.1, 0.0), p3(b.0, b.1, TOP), p3(a.0, a.1, TOP)]);
    }
    quad(&mut f, [p3(0.0, 0.0, TOP), p3(40.0, 0.0, TOP), p3(40.0, my0, TOP), p3(0.0, my0, TOP)]);
    quad(&mut f, [p3(0.0, my1, TOP), p3(40.0, my1, TOP), p3(40.0, 30.0, TOP), p3(0.0, 30.0, TOP)]);
    quad(&mut f, [p3(0.0, my0, TOP), p3(mx0, my0, TOP), p3(mx0, my1, TOP), p3(0.0, my1, TOP)]);
    quad(&mut f, [p3(mx1, my0, TOP), p3(40.0, my0, TOP), p3(40.0, my1, TOP), p3(mx1, my1, TOP)]);
    // The chamfer, the walls under it, the floor.
    let rim = [(mx0, my0), (mx1, my0), (mx1, my1), (mx0, my1)];
    let wall = [(px0, py0), (px1, py0), (px1, py1), (px0, py1)];
    for i in 0..4 {
        let ((r0, r1), (w0, w1)) = ((rim[i], rim[(i + 1) % 4]), (wall[i], wall[(i + 1) % 4]));
        quad(&mut f, [p3(w0.0, w0.1, foot), p3(w1.0, w1.1, foot), p3(r1.0, r1.1, TOP), p3(r0.0, r0.1, TOP)]);
        quad(&mut f, [p3(w0.0, w0.1, FLOOR), p3(w1.0, w1.1, FLOOR), p3(w1.0, w1.1, foot), p3(w0.0, w0.1, foot)]);
    }
    quad(&mut f, [p3(px0, py0, FLOOR), p3(px1, py0, FLOOR), p3(px1, py1, FLOOR), p3(px0, py1, FLOOR)]);
    f
}

/// A 40 x 30 x 10 block with a square through hole of side `w` at its middle.
fn holed_block(w: f64) -> Vec<Triangle> {
    let h = 0.5 * w;
    let xs = [0.0, 20.0 - h, 20.0 + h, 40.0];
    let ys = [0.0, 15.0 - h, 15.0 + h, 30.0];
    block(&xs, &ys, &|i, j| (!(i == 1 && j == 1)).then_some(TOP))
}

/// The level feeds that run inside the outline `x` by `y`.
fn inside(t: &Toolpath, (x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Vec<(Point3, Point3)> {
    let within = |p: Point3| p.x > x0 && p.x < x1 && p.y > y0 && p.y < y1;
    t.moves
        .iter()
        .filter(|m| matches!(m.kind, MoveKind::Feed))
        .filter(|m| within(m.from) && within(m.to) && (m.from.z - m.to.z).abs() < 1e-9)
        .map(|m| (m.from, m.to))
        .collect()
}

/// The span of the rings' ends in X and in Y.
fn span(rings: &[(Point3, Point3)]) -> ((f64, f64), (f64, f64)) {
    let over = |f: &dyn Fn(&Point3) -> f64| {
        rings.iter().flat_map(|(a, b)| [f(a), f(b)]).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
    };
    (over(&|p| p.x), over(&|p| p.y))
}

#[test]
fn a_pocket_the_ball_fits_into_is_ridden_on_its_walls() {
    let model = pocketed_block(false);
    let path = waterline(&model, &wp()).expect("waterline");
    let rings = inside(&path, POCKET.0, POCKET.1);
    assert!(!rings.is_empty(), "no ring inside a 20 x 12 pocket a 6 mm ball fits into");
    // Where the whole ball is under the top face the ring is the pocket
    // shrunk by the ball's radius: x 13..27, y 12..18.
    let deep: Vec<(Point3, Point3)> = rings.iter().copied().filter(|(a, _)| a.z > FLOOR + 0.5 && a.z < TOP - R - 0.5).collect();
    assert!(!deep.is_empty(), "no ring on the pocket's walls between the mouth and the floor");
    let ((xlo, xhi), (ylo, yhi)) = span(&deep);
    for (got, want) in [(xlo, 13.0), (xhi, 27.0), (ylo, 12.0), (yhi, 18.0)] {
        assert!((got - want).abs() <= TOL, "the wall ring spans x {xlo}..{xhi} y {ylo}..{yhi}, not the pocket less the ball");
    }
    // Over the mouth the ball only leans on the pocket's lip: nothing to finish, no ring.
    assert!(!rings.iter().any(|(a, _)| a.z > TOP - R + 0.05), "a ring on the lip of the pocket");
    let bite = deepest_bite(&path, &model);
    assert!(bite <= TOL, "the rings bite the block by {bite}");
}

#[test]
fn a_chamfer_round_a_pockets_mouth_is_ridden() {
    // A ball touches a 45 degree face R(1 - cos 45) above its tip: these levels all touch the chamfer.
    let lift = R * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    let model = chamfered_pocket();
    let p = Finish3DParams { top_z: TOP - lift - 0.1, bottom_z: TOP - 1.0 - lift + 0.1, ..wp() };
    let path = waterline(&model, &p).expect("waterline");
    let rings = inside(&path, POCKET.0, POCKET.1);
    assert!(!rings.is_empty(), "no ring on the chamfer round the pocket's mouth");
    // The ball stands R sin 45 = 2.12 in from where it touches, and it touches between the walls and 1 outside
    // them: every ring is wider than the wall ring (x 13..27) and inside the walls.
    let ((xlo, xhi), (ylo, yhi)) = span(&rings);
    assert!(xlo > 10.0 && xlo < 13.0 - TOL && xhi < 30.0 && xhi > 27.0 + TOL && ylo > 9.0 && ylo < 12.0 - TOL && yhi < 21.0 && yhi > 18.0 + TOL,
        "the chamfer rings span x {xlo}..{xhi} y {ylo}..{yhi}");
    let bite = deepest_bite(&path, &model);
    assert!(bite <= TOL, "the rings bite the block by {bite}");
}

/// A 60 x 30 x 10 block with a pocket 40 x 12, 8 deep, whose two ends are under lids: the top
/// skin is closed over the pocket but for a mouth across it from `m0` to `m1` in X.
fn pocket_with_a_mouth(m0: f64, m1: f64) -> Vec<Triangle> {
    let (xs, ys) = ([0.0, 10.0, 50.0, 60.0], [0.0, 9.0, 21.0, 30.0]);
    let mut f = block(&xs, &ys, &|i, j| Some(if i == 1 && j == 1 { FLOOR } else { TOP }));
    for (x0, x1) in [(10.0, m0), (m1, 50.0)] {
        quad(&mut f, [p3(x0, 9.0, TOP), p3(x1, 9.0, TOP), p3(x1, 21.0, TOP), p3(x0, 21.0, TOP)]);
    }
    f
}

#[test]
fn a_pocket_under_lids_is_ridden_through_its_mouth_wherever_the_mouth_is() {
    // The ring of the pocket's walls has its four corners under the lids. Its open part is the
    // two stretches under the mouth, where the ball stands its radius clear of each lid's edge:
    // 2 mm of each wall under a mouth 8 wide. Each station of the ring answers the column law
    // for itself (the trim). A sample of the ring's stations found the open part of the mouth at
    // X 26..34 and missed it at X 24..32 and at X 28..36: no ring there at all.
    for m0 in [24.0, 26.0, 28.0] {
        let m1 = m0 + 8.0;
        let model = pocket_with_a_mouth(m0, m1);
        let path = waterline(&model, &wp()).expect("waterline");
        let rings = inside(&path, (10.0, 50.0), (9.0, 21.0));
        let deep: Vec<(Point3, Point3)> = rings.iter().copied().filter(|(a, _)| a.z > FLOOR + 0.5 && a.z < TOP - R - 0.5).collect();
        assert!(!deep.is_empty(), "mouth x {m0}..{m1}: no ring on the walls under it");
        let ((xlo, xhi), _) = span(&deep);
        assert!(xlo >= m0 + R - 0.2 && xhi <= m1 - R + 0.2, "mouth x {m0}..{m1}: the rings span x {xlo}..{xhi}, under a lid");
        assert!(xhi - xlo > 1.0, "mouth x {m0}..{m1}: the rings span x {xlo}..{xhi}, not the walls under it");
        let bite = deepest_bite(&path, &model);
        assert!(bite <= TOL, "mouth x {m0}..{m1}: the rings bite the block by {bite}");
    }
}

#[test]
fn a_hole_the_ball_cannot_enter_is_not_ridden() {
    // 4 mm against a 6 mm ball: over the hole the ball leans on its rim and goes no further.
    let model = holed_block(4.0);
    let path = waterline(&model, &Finish3DParams { bottom_z: 0.0, ..wp() }).expect("waterline");
    let over = inside(&path, (18.0 - R, 22.0 + R), (13.0 - R, 17.0 + R));
    assert!(over.is_empty(), "{} level feeds over a hole the ball cannot enter", over.len());
}

#[test]
fn a_void_under_a_lid_is_never_ridden() {
    let model = pocketed_block(true);
    let path = waterline(&model, &wp()).expect("waterline");
    let ((x0, x1), (y0, y1)) = POCKET;
    let under = path
        .moves
        .iter()
        .filter(|m| !matches!(m.kind, MoveKind::Rapid))
        .filter(|m| m.to.x > x0 && m.to.x < x1 && m.to.y > y0 && m.to.y < y1)
        .filter(|m| m.to.z < TOP - 1e-6)
        .count();
    assert_eq!(under, 0, "a tool was sent into a void under the top skin");
    let bite = deepest_bite(&path, &model);
    assert!(bite <= TOL, "the rings bite the block by {bite}");
}
