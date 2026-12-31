//! The least-squares circle of a cylinder wall's points, projected square
//! to its axis (#5176, the Measure tool's diameter).
//!
//! Provenance: the algebraic circle fit of I. Kasa, "A circle fitting
//! procedure and its error analysis", IEEE Trans. Instrum. Meas. 1976 -
//! textbook least squares; Cramer's rule for the 3x3 solve. Our own code.

/// The algebraic least-squares circle (Kasa): minimise the sum of
/// (x² + y² + D x + E y + F)², a 3x3 linear solve. Points are centred on
/// their mean first so the solve stays well conditioned.
pub(super) fn fit_circle(pts: &[[f64; 2]]) -> Option<([f64; 2], f64)> {
    if pts.len() < 3 {
        return None;
    }
    let n = pts.len() as f64;
    let m = [pts.iter().map(|p| p[0]).sum::<f64>() / n, pts.iter().map(|p| p[1]).sum::<f64>() / n];
    let (mut sxx, mut sxy, mut syy, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut sxz, mut syz, mut sz) = (0.0, 0.0, 0.0);
    for p in pts {
        let (x, y) = (p[0] - m[0], p[1] - m[1]);
        let z = x * x + y * y;
        sxx += x * x;
        sxy += x * y;
        syy += y * y;
        sx += x;
        sy += y;
        sxz += x * z;
        syz += y * z;
        sz += z;
    }
    // [sxx sxy sx; sxy syy sy; sx sy n] [D E F]^T = -[sxz syz sz]^T
    let a = [[sxx, sxy, sx], [sxy, syy, sy], [sx, sy, n]];
    let b = [-sxz, -syz, -sz];
    let det = |a: &[[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(&a);
    if !(d.is_finite() && d.abs() > f64::EPSILON * (sxx + syy).powi(2).max(f64::MIN_POSITIVE)) {
        return None;
    }
    let solve = |k: usize| {
        let mut ak = a;
        for (row, bv) in ak.iter_mut().zip(b) {
            row[k] = bv;
        }
        det(&ak) / d
    };
    let (dd, ee, ff) = (solve(0), solve(1), solve(2));
    let c = [-dd / 2.0, -ee / 2.0];
    let r2 = c[0] * c[0] + c[1] * c[1] - ff;
    let r = r2.sqrt();
    (r.is_finite() && r > 0.0).then_some(([c[0] + m[0], c[1] + m[1]], r))
}
