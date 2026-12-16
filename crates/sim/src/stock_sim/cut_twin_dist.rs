//! Swept-solid distance evaluators for [`super::cut_twin`] (#2626, #2628),
//! in IEEE-754 single precision on tile-relative coordinates.
//!
//! Provenance: the swept-solid distance laws of `field_cut` /
//! `field_sweep` (capsule closed form, shanked parallelogram via
//! `field_solid::dist_pt_para`, upright revolved profiles in the (rho, z)
//! half-plane, and 1-D golden section on a convex minimum), re-stated
//! in f32. Our own design notes; nothing from vendor binaries.

use super::cut_twin::{TileChord, KIND_BULL, KIND_DRILL, KIND_FLAT, KIND_TAPER};

/// Golden-section iterations of the f32 search (the f64 count).
const GS_ITERS: u32 = 32;

/// (sqrt(5) - 1) / 2 in f32.
const PHI: f32 = 0.618_034;

/// The capsule: distance to the center segment, less `r`.
pub(crate) fn ball_dist(tc: &TileChord, q: [f32; 3]) -> f32 {
    let d = sub(tc.b, tc.a);
    let v = sub(q, tc.a);
    let dd = dot(d, d);
    let t = if dd > 0.0 { (dot(v, d) / dd).clamp(0.0, 1.0) } else { 0.0 };
    let w = [v[0] - t * d[0], v[1] - t * d[1], v[2] - t * d[2]];
    dot(w, w).sqrt() - tc.r
}

/// The shanked ball: its center swept along the chord and up the
/// shank is a parallelogram; the solid is that, dilated by `r`
/// (`field_solid::dist_pt_para`, in f32). Because `e2` is +Z only,
/// projecting onto the XY chord direction avoids small-XY cancellation
/// on near-vertical plunges.
pub(crate) fn shanked_dist(tc: &TileChord, q: [f32; 3]) -> f32 {
    let e1 = sub(tc.b, tc.a);
    let e2 = [0.0, 0.0, tc.shank];
    let w = sub(q, tc.a);
    let e1_xy2 = e1[0] * e1[0] + e1[1] * e1[1];
    if tc.shank > 0.0 && e1_xy2 > 1e-6 * dot(e1, e1) {
        let len_xy = e1_xy2.sqrt();
        let (hx, hy) = (e1[0] / len_xy, e1[1] / len_xy);
        let s = (w[0] * hx + w[1] * hy) / len_xy;
        let t = (w[2] - s * e1[2]) / tc.shank;
        if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
            return (w[0] * hy - w[1] * hx).abs() - tc.r;
        }
    }
    let seg = |a: [f32; 3], d: [f32; 3]| {
        let dd = dot(d, d);
        let v = sub(q, a);
        let t = if dd > 0.0 { (dot(v, d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let r = [v[0] - t * d[0], v[1] - t * d[1], v[2] - t * d[2]];
        dot(r, r).sqrt()
    };
    let (o1, o2) = (add(tc.a, e1), add(tc.a, e2));
    seg(tc.a, e1).min(seg(tc.a, e2)).min(seg(o1, e2)).min(seg(o2, e1)) - tc.r
}

/// A tool of revolution swept along the tip chord: the paths of
/// `field_sweep::Sweep::dist`, in f32. The flat and the bull have
/// closed forms on a level move and a plunge; every other move, and
/// every move of the taper and the drill, takes the golden section.
pub(crate) fn swept_dist(tc: &TileChord, q: [f32; 3]) -> f32 {
    let d = sub(tc.b, tc.a);
    let at = |t: f32, h: f32| pose(tc, [tc.a[0] + t * d[0], tc.a[1] + t * d[1], tc.a[2] + t * d[2]], q, h);
    if d == [0.0, 0.0, 0.0] {
        return at(0.0, tc.flank); // a station: one pose
    }
    match tc.kind {
        KIND_FLAT => {
            if d[2] == 0.0 {
                let dd = d[0] * d[0] + d[1] * d[1];
                let t = ((q[0] - tc.a[0]) * d[0] + (q[1] - tc.a[1]) * d[1]) / dd;
                return at(if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }, tc.flank);
            }
            if d[0] == 0.0 && d[1] == 0.0 {
                let t = (q[2] - tc.a[2] - 0.5 * tc.flank) / d[2];
                return at(if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }, tc.flank);
            }
        }
        KIND_BULL => {
            // `field_bull::bull_closed`: a level move's foot is the XY
            // projection; a plunge reads as one pose at its lowest tip
            // with the flank lengthened by the travel
            if d[2] == 0.0 {
                let dd = d[0] * d[0] + d[1] * d[1];
                let t = ((q[0] - tc.a[0]) * d[0] + (q[1] - tc.a[1]) * d[1]) / dd;
                if t.is_finite() {
                    return at(t.clamp(0.0, 1.0), tc.flank);
                }
            } else if d[0] == 0.0 && d[1] == 0.0 {
                let t = if d[2] < 0.0 { 1.0 } else { 0.0 };
                return at(t, tc.flank + d[2].abs());
            }
        }
        _ => {}
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    let mut c = hi - PHI * (hi - lo);
    let mut e = lo + PHI * (hi - lo);
    let mut fc = at(c, tc.flank);
    let mut fe = at(e, tc.flank);
    for _ in 0..GS_ITERS {
        if fc < fe {
            hi = e;
            e = c;
            fe = fc;
            c = hi - PHI * (hi - lo);
            fc = at(c, tc.flank);
        } else {
            lo = c;
            c = e;
            fc = fe;
            e = lo + PHI * (hi - lo);
            fe = at(e, tc.flank);
        }
    }
    fc.min(fe)
}

/// One upright pose with its tip at `t`, flank `h`: the distance in the
/// (rho, z) half-plane (`field_solid::pose_dist`, in f32).
fn pose(tc: &TileChord, t: [f32; 3], q: [f32; 3], h: f32) -> f32 {
    let (x, y, zl) = (q[0] - t[0], q[1] - t[1], q[2] - t[2]);
    let rho = (x * x + y * y).sqrt();
    match tc.kind {
        KIND_TAPER => taper_dist(rho, zl, tc.r, tc.cot),
        KIND_DRILL => drill_dist(rho, zl, tc.r, tc.cot, h),
        KIND_BULL => bull_dist(rho, zl, tc.r, tc.corner, h),
        _ => flat_pose(rho, zl, tc.r, h),
    }
}

/// The flat's box in the half-plane.
fn flat_pose(rho: f32, zl: f32, r: f32, flank: f32) -> f32 {
    let (e1, e2, e3) = (rho - r, -zl, zl - flank);
    let m = e1.max(e2).max(e3);
    if m > 0.0 {
        let (p1, p2, p3) = (e1.max(0.0), e2.max(0.0), e3.max(0.0));
        (p1 * p1 + p2 * p2 + p3 * p3).sqrt()
    } else {
        m
    }
}

/// The taper: a cone of top radius `r` on its apex at the tip.
fn taper_dist(rho: f32, zl: f32, r: f32, cot: f32) -> f32 {
    let h = r * cot;
    let g1 = (rho * cot - zl) / (cot * cot + 1.0).sqrt();
    if g1 <= 0.0 && zl <= h {
        -g1.abs().min(h - zl)
    } else {
        seg2(rho, zl, 0.0, 0.0, r, h).min(seg2(rho, zl, 0.0, h, r, h)).min(hyp(rho, zl - zl.clamp(0.0, h)))
    }
}

/// The drill: the cone to `r`, then the flute of `r` up to `flank`.
fn drill_dist(rho: f32, zl: f32, r: f32, cot: f32, flank: f32) -> f32 {
    let h = r * cot;
    let f = flank.max(h);
    let len = hyp(r, h);
    let d_cone = (rho * h - zl * r) / len;
    if rho <= r && zl <= f && d_cone <= 0.0 {
        return d_cone.max(rho - r).max(zl - f);
    }
    let l2 = r * r + h * h;
    let tc = if l2 > 0.0 { ((rho * r + zl * h) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let dist_cone = hyp(rho - tc * r, zl - tc * h);
    let dist_cyl = hyp((rho - r).max(0.0), zl - zl.clamp(h, f));
    dist_cone.min(dist_cyl)
}

/// The bull nose: floor to `r - c`, a quarter arc of `c`, the flank to
/// `h` (`field_bull::bull_dist`, in f32).
fn bull_dist(rho: f32, zl: f32, r: f32, c: f32, h: f32) -> f32 {
    let k = r - c;
    let in_corner = rho > k && zl < c;
    let arc = hyp(rho - k, zl - c);
    let inside = (0.0..=h).contains(&zl) && rho <= r && !(in_corner && arc > c);
    if !inside {
        if in_corner {
            return arc - c;
        }
        let (p1, p2, p3) = ((rho - r).max(0.0), (-zl).max(0.0), (zl - h).max(0.0));
        return (p1 * p1 + p2 * p2 + p3 * p3).sqrt();
    }
    let top = h - zl;
    let flank = if zl >= c { r - rho } else { hyp(r - rho, c - zl) };
    let floor = if rho <= k { zl } else { hyp(rho - k, zl) };
    let curve = if rho >= k && zl <= c { c - arc } else { f32::INFINITY };
    -top.min(flank).min(floor).min(curve)
}

/// Distance in the half-plane from `(px, py)` to the segment `a b`.
fn seg2(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 { (((px - ax) * dx + (py - ay) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    hyp(px - (ax + dx * t), py - (ay + dy * t))
}

/// `sqrt(a^2 + b^2)` written out (WGSL has no hypot).
fn hyp(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
