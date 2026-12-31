//! Small 3-vector helpers of the thread detector (#6374). Provenance:
//! ordinary vector algebra.

use crate::P3;

pub fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn norm(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// `a / |a|`; the caller has checked that `|a|` is not zero.
pub fn unit(a: P3) -> P3 {
    let n = norm(a);
    if n > 0.0 { scale(a, 1.0 / n) } else { a }
}

/// A line in canonical form: the unit direction with its largest component
/// positive, and the point of the line nearest the origin.
pub fn canonical_line(origin: P3, dir: P3) -> (P3, P3) {
    let mut d = unit(dir);
    let big = (0..3).fold(0, |m, i| if d[i].abs() > d[m].abs() { i } else { m });
    if d[big] < 0.0 {
        d = scale(d, -1.0);
    }
    let o = sub(origin, scale(d, dot(origin, d)));
    (o, d)
}

/// The distance of `p` from the line `(o, d)` (unit `d`), and the axial
/// coordinate of `p` along it.
pub fn radial(p: P3, o: P3, d: P3) -> (f64, f64) {
    let v = sub(p, o);
    let s = dot(v, d);
    (norm(sub(v, scale(d, s))), s)
}

/// A unit vector square to the unit `d`, and `d x e1`: a right-handed frame
/// `(e1, e2, d)`.
pub fn frame(d: P3) -> (P3, P3) {
    let small = (0..3).fold(0, |m, i| if d[i].abs() < d[m].abs() { i } else { m });
    let mut pick = [0.0; 3];
    pick[small] = 1.0;
    let e1 = unit(cross(d, pick));
    (e1, cross(d, e1))
}
