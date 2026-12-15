//! Input checks of the thread detector (#6374 S2): malformed input is a
//! clean `InvalidInput` error, never a panic. Provenance: our own checks.

use super::{FaceKind, ThreadInput, vec3};
use crate::{KernelError, P3};

fn invalid(detail: String) -> KernelError {
    KernelError::InvalidInput { op: "thread detection", detail }
}

pub(super) fn validate(input: &ThreadInput<'_>) -> Result<(), KernelError> {
    if input.tri_face.len() != input.triangles.len() {
        return Err(invalid(format!(
            "{} triangles but {} face indices",
            input.triangles.len(),
            input.tri_face.len()
        )));
    }
    let finite = |p: &P3| p.iter().all(|c| c.is_finite());
    if let Some(i) = input.positions.iter().position(|p| !finite(p)) {
        return Err(invalid(format!("position {i} is not finite")));
    }
    let n = input.positions.len();
    for (i, t) in input.triangles.iter().enumerate() {
        if t.iter().any(|&v| v as usize >= n) {
            return Err(invalid(format!("triangle {i} indexes past {n} positions")));
        }
        if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] {
            return Err(invalid(format!("triangle {i} repeats a vertex")));
        }
    }
    if let Some(i) = input.tri_face.iter().position(|&f| f as usize >= input.faces.len()) {
        return Err(invalid(format!("triangle {i} names a face past {}", input.faces.len())));
    }
    for (i, f) in input.faces.iter().enumerate() {
        let ok = match f {
            FaceKind::Plane { origin, normal } => finite(origin) && vec3::norm(*normal) > 1e-12,
            FaceKind::Cylinder { origin, axis, radius } => {
                finite(origin) && vec3::norm(*axis) > 1e-12 && radius.is_finite() && *radius > 0.0
            }
            FaceKind::Cone { origin, axis, radius_at_origin, half_angle } => {
                finite(origin)
                    && vec3::norm(*axis) > 1e-12
                    && radius_at_origin.is_finite()
                    && half_angle.is_finite()
                    && half_angle.abs() < std::f64::consts::FRAC_PI_2
            }
            FaceKind::Spline | FaceKind::Other => true,
        };
        // `norm > 1e-12` is false for a NaN, so a NaN direction lands here.
        if !ok {
            return Err(invalid(format!("face {i} has a degenerate or non-finite surface")));
        }
    }
    Ok(())
}
