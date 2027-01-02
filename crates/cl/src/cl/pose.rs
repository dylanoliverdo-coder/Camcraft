//! Tool-pose conversion: the unit axis a move states and the RS-274
//! letter angles a stream commands.
//!
//! Provenance: RS-274 addresses A, B and C as rotations about X, Y and
//! Z (public standard); the composition order and the canonical form
//! below are ours, stated ONCE here so every consumer - the stream
//! dump, the checker's refusals, the sim's swept bands - rebuilds the
//! same vector from the same letters, never a private copy.
//!
//! Convention: `axis = Rz(C) · Ry(B) · Rx(A) · ẑ`, angles in degrees -
//! A tips toward −Y, B turns toward +X, C spins last. The canonical
//! form of a given axis keeps C at zero: `A = asin(−ay) ∈ [−90°, 90°]`
//! and `B = atan2(ax, az)`. Exact, not approximate: for a unit vector,
//! ax² + az² = cos²A, so Ry(B)·Rx(A)·ẑ reconstructs it. Commanded
//! letters are the truth once commanded: consumers rebuild the vector
//! FROM the letters and never round-trip floats back through them.

/// The unit vector along `d`, or None when `d` states no direction:
/// a non-finite component, or a length under 1e-12 (float dust must
/// not be amplified into a pose). Exact inputs keep their bits: an
/// axis of [0, 0, 1] divides by a length of exactly 1.0, so the
/// prismatic case never drifts off the vertical the laws branch on.
#[must_use]
pub fn normalize_axis(d: [f64; 3]) -> Option<[f64; 3]> {
    if !d.iter().all(|x| x.is_finite()) {
        return None;
    }
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-12 {
        return None;
    }
    Some([d[0] / len, d[1] / len, d[2] / len])
}

/// True when the axis states no angle: straight up the Z column,
/// EXACTLY. The exactness is load-bearing: the dump and the sim's
/// bands take the bit-identical prismatic code path when this reads
/// true, so goldens never learn about float drift. A stated
/// [0, 0, −1] is NOT prismatic - that is the tool end-over-end, a
/// 180° B rotation, and it reads as one.
#[must_use]
pub fn is_vertical(axis: &[f64; 3]) -> bool {
    axis[0] == 0.0 && axis[1] == 0.0 && axis[2] > 0.0
}

/// The canonical letter angles (degrees) of a unit axis: [A, B, 0].
/// Meant for vectors that state a direction (from `with_axis`,
/// `set_axis` or the project lattice); two guards keep near-garbage
/// from becoming NaN: the asin clamps a vector a hair longer than
/// unit, and B reads 0 exactly where atan2 would take nothing over
/// nothing (the zero vector - every other input states something).
#[must_use]
pub fn axis_to_angles(axis: [f64; 3]) -> [f64; 3] {
    let a = (-axis[1]).clamp(-1.0, 1.0).asin().to_degrees();
    let b = if axis[0] == 0.0 && axis[2] == 0.0 {
        0.0
    } else {
        axis[0].atan2(axis[2]).to_degrees()
    };
    [a, b, 0.0]
}

/// The axis a commanded letter triple (degrees) holds, composed in the
/// convention above. Re-normalized - the rotation product is unit to
/// the last bit, and the vector contract says unit. None on a
/// non-finite letter (there is no direction in a NaN angle).
#[must_use]
pub fn angles_to_axis(deg: [f64; 3]) -> Option<[f64; 3]> {
    if !deg.iter().all(|x| x.is_finite()) {
        return None;
    }
    let (sa, ca) = deg[0].to_radians().sin_cos();
    let (sb, cb) = deg[1].to_radians().sin_cos();
    let (sc, cc) = deg[2].to_radians().sin_cos();
    normalize_axis([ca * sb * cc + sa * sc, ca * sb * sc - sa * cc, ca * cb])
}

/// A component this small is float dust, not a lean: the same floor the
/// frame basis ignores (`TiltedFrame`, basis version 1).
const TILT_DUST: f64 = 1e-12;

/// The rebuilt axis must lie on the asked one this closely (rad).
const TILT_LAND_RAD: f64 = 1e-9;

/// The 3+2 letters [A, B] (degrees) that stand the tool along `axis`
/// (#6918: a picked face's outward normal): the exact inverse of
/// [`angles_to_axis`] with C at zero, in the form a stored tilt keeps -
/// A in [-90, 90], B in (-180, 180]. Two rules on top of
/// [`axis_to_angles`]: a component under float dust reads as a positive
/// zero (no B of 1e-15 degrees, an axis along +-Y holds B 0 rather than
/// an angle atan2 draws from dust, and the face opposite the top reads
/// B 180, never the -180 of atan2(-0, -1)); and no letter is a negative
/// zero. None when `axis` states no direction, or when the
/// letters would not rebuild it (`angles_to_axis` of the result lies
/// off `axis` by more than 1e-9 rad): never letters that tilt the cut
/// away from what was asked.
#[must_use]
pub fn tilt_letters(axis: [f64; 3]) -> Option<[f64; 2]> {
    let n = normalize_axis(axis)?.map(|v| if v.abs() < TILT_DUST { 0.0 } else { v });
    let [a, b, _] = axis_to_angles(n);
    // + 0.0 turns a negative zero positive and leaves every other value.
    let letters = [a + 0.0, b + 0.0];
    let back = angles_to_axis([letters[0], letters[1], 0.0])?;
    let along = back[0] * n[0] + back[1] * n[1] + back[2] * n[2];
    let off = [
        back[1] * n[2] - back[2] * n[1],
        back[2] * n[0] - back[0] * n[2],
        back[0] * n[1] - back[1] * n[0],
    ];
    let miss = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
    (along > 0.0 && miss <= TILT_LAND_RAD).then_some(letters)
}

/// The tool angle about X the canonical letters `[a, b, c]` stand for,
/// or None when no rotation about X reaches the pose. The pose law
/// (this module): axis = Rz(C)·Ry(B)·Rx(A)·Z; a turn `t` about X reaches
/// exactly (0, -sin t, cos t), the axes with no X component - so the face
/// underneath, canonical A0 B180, is t = 180. Read from the letters, the
/// way the PathPilot post reads its stream (`tormach.cps` `toolAngle`),
/// with the same tolerances, so the check and that post agree on every
/// pose. The G43.4 dialects (`fanuc.cps`, `doosan-dnm.cps`) write the
/// letters with their sign conventions but do not re-express the pose
/// about a reversed X axis: each refuses by name the B of A0 B180 and
/// a non-zero A on a lone rotary stated along -X.
#[must_use]
pub fn x_tool_angle([a, b, c]: [f64; 3]) -> Option<f64> {
    if !(a.is_finite() && b.is_finite() && c.is_finite()) || c.abs() > 1e-6 {
        return None;
    }
    let (sa, ca) = a.to_radians().sin_cos();
    let (sb, cb) = b.to_radians().sin_cos();
    let (ax, ay, az) = (ca * sb, -sa, ca * cb);
    if ax.abs() > 1e-9 {
        return None;
    }
    let mut t = (-ay).atan2(az).to_degrees();
    if t <= -180.0 + 1e-6 {
        t = 180.0; // one name for the face underneath
    }
    Some(if t.abs() < 1e-9 { 0.0 } else { t })
}

#[cfg(test)]
#[path = "pose_tests.rs"]
mod tests;
