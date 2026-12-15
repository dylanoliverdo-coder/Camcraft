//! The work turn the eye's traced stock rides (#5221, display only):
//! the playhead's turn as the march and the composite carry it. The
//! march sees the lattice through the turn's inverse (the camera
//! carried into the lattice frame), and the composite maps the hit
//! back through the turn itself, so the traced stock turns with the
//! work exactly as the scene's part and the posed tool do.
//! Provenance: our own machine-view math (`sim_machine_view`); no
//! vendor material consulted.

use camcraft_app::geometry::Point3;
use camcraft_app::sim_machine_view::turn_point;
use camcraft_app::stock_sim::PreviewCamera;

use super::composite::TurnGeom;

/// The playhead's work turn as the eye applies it (#5221, display
/// only): the machine turns the work about this line while the display
/// stands the tool upright, and the traced stock - the field the sim
/// cut in the work's own (unturned) frame - must turn with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub origin: [f64; 3],
    pub dir: [f64; 3],
    /// Radians about `dir` through `origin`, signed - the display's
    /// own reading of the pose standing upright.
    pub angle: f64,
}

impl Turn {
    /// `p` carried into the lattice frame: the turn's inverse.
    pub(super) fn carry_into_lattice(&self, p: [f64; 3]) -> [f64; 3] {
        turn_point(self.origin, self.dir, p, -self.angle)
    }

    /// The uniform's own two rows (f32, the shader's precision).
    pub(super) fn geom(self) -> TurnGeom {
        TurnGeom {
            origin: [self.origin[0] as f32, self.origin[1] as f32, self.origin[2] as f32],
            dir: [self.dir[0] as f32, self.dir[1] as f32, self.dir[2] as f32],
            angle: self.angle as f32,
        }
    }

    /// The turn's rotation part only: `v` turned about the axis
    /// direction through the world origin. A direction is not a point -
    /// the axis line's offset must not reach it (the review's fix 1:
    /// through `origin + s*dir` the inverse turns `fwd` `[0, 0, -1]`
    /// into `[0, 9, 10]`; a basis vector is `[0, -1, 0]`).
    pub(super) fn rotate_only(&self, v: [f64; 3]) -> [f64; 3] {
        turn_point([0.0; 3], self.dir, v, -self.angle)
    }

    /// The turn is safe to march and to hand to the shader (#5221
    /// review): a finite origin and angle, and a unit direction - the
    /// composite normalizes `dir`, and a degenerate one gives NaN for
    /// the hit and for its depth.
    pub(super) fn is_valid(&self) -> bool {
        let finite = |v: &[f64; 3]| v.iter().all(|c| c.is_finite());
        let n = self.dir[0] * self.dir[0] + self.dir[1] * self.dir[1] + self.dir[2] * self.dir[2];
        finite(&self.origin) && self.angle.is_finite() && finite(&self.dir) && (n - 1.0).abs() < 1e-6
    }
}

/// The preview camera carried into the lattice's own frame: the eye
/// point under the turn's full inverse, each basis vector under its
/// rotation only - directions ride the axis direction, never the axis
/// line's offset - so the march of the unturned lattice answers the
/// turned picture. The orthonormal basis stays orthonormal (a
/// Rodrigues turn is rigid); `tan_half_fov` and the ortho half height
/// are turn-invariant scalars.
pub(super) fn lattice_camera(pcam: PreviewCamera, turn: Turn) -> PreviewCamera {
    let v = |p: Point3| [p.x, p.y, p.z];
    let p3 = |a: [f64; 3]| Point3::new(a[0], a[1], a[2]);
    PreviewCamera {
        eye: p3(turn.carry_into_lattice(v(pcam.eye))),
        fwd: p3(turn.rotate_only(v(pcam.fwd))),
        right: p3(turn.rotate_only(v(pcam.right))),
        up: p3(turn.rotate_only(v(pcam.up))),
        ..pcam
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look_down_z(eye: [f64; 3]) -> PreviewCamera {
        let (e, t, u) = (Point3::new(eye[0], eye[1], eye[2]), Point3::new(eye[0], eye[1], 0.0), Point3::new(0.0, 1.0, 0.0));
        PreviewCamera::look_at(e, t, u, 0.5).unwrap()
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    /// #5221 review: an OFFSET rotary axis (the line not through the
    /// origin) must turn the eye with the full inverse and the basis
    /// vectors with the rotation only - on an offset axis the two
    /// differ. Axis +X through `[0, 10, 0]`, a 90 deg turn: the eye
    /// `[0, 0, 10]` rides the offset to `[0, 20, 10]`, while the wrong
    /// full transform would bend `fwd` `[0, 0, -1]` to `[0, 9, 10]` and
    /// stretch it; the rotation keeps it a unit `[0, -1, 0]`.
    #[test]
    fn an_offset_axis_turns_the_eye_as_a_point_and_the_basis_as_directions() {
        let turn = Turn { origin: [0.0, 10.0, 0.0], dir: [1.0, 0.0, 0.0], angle: std::f64::consts::FRAC_PI_2 };
        let cam = look_down_z([0.0, 0.0, 10.0]);
        let carried = lattice_camera(cam, turn);
        assert!(near([carried.eye.x, carried.eye.y, carried.eye.z], [0.0, 20.0, 10.0]), "the eye rides the axis line's offset: {:?}", carried.eye);
        assert!(near([carried.fwd.x, carried.fwd.y, carried.fwd.z], [0.0, -1.0, 0.0]), "fwd is a direction, never offset: {:?}", carried.fwd);
        assert!(near([carried.right.x, carried.right.y, carried.right.z], [1.0, 0.0, 0.0]), "right keeps the rotation alone: {:?}", carried.right);
        assert!(near([carried.up.x, carried.up.y, carried.up.z], [0.0, 0.0, -1.0]), "up keeps the rotation alone: {:?}", carried.up);
        for v in [carried.fwd, carried.right, carried.up] {
            let n = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
            assert!((n - 1.0).abs() < 1e-9, "the basis stays unit: {n}");
        }
        assert!(
            (carried.fwd.x - 0.0).abs() < 1e-9 && (carried.fwd.y - 9.0).abs() > 1.0,
            "the wrong full transform would carry the offset into fwd: {:?}",
            carried.fwd
        );
    }

    /// Through the origin the full inverse and the rotation alone are
    /// the same map: the carry of an origin-axis turn is unchanged.
    #[test]
    fn an_origin_axis_turns_eye_and_basis_alike() {
        let turn = Turn { origin: [0.0; 3], dir: [1.0, 0.0, 0.0], angle: std::f64::consts::FRAC_PI_2 };
        let cam = look_down_z([0.0, 0.0, 10.0]);
        let carried = lattice_camera(cam, turn);
        assert!(near([carried.eye.x, carried.eye.y, carried.eye.z], [0.0, 10.0, 0.0]), "the eye turns about the line through the origin: {:?}", carried.eye);
        assert!(near([carried.fwd.x, carried.fwd.y, carried.fwd.z], [0.0, -1.0, 0.0]), "fwd turns the same way: {:?}", carried.fwd);
        assert!(near([carried.up.x, carried.up.y, carried.up.z], [0.0, 0.0, -1.0]), "up turns the same way: {:?}", carried.up);
    }

    /// #5221 review (the guard at the eye's API boundary): a NaN or
    /// infinite angle, a NaN origin, a zero direction or a direction
    /// that is not unit is refused - the shader normalizes `dir`, and
    /// a degenerate one gives NaN for the hit and for its depth.
    #[test]
    fn a_degenerate_turn_is_not_valid() {
        let good = Turn { origin: [0.0, 10.0, 0.0], dir: [1.0, 0.0, 0.0], angle: 1.25 };
        assert!(good.is_valid(), "a well-formed turn passes");
        for t in [
            Turn { angle: f64::NAN, ..good },
            Turn { angle: f64::INFINITY, ..good },
            Turn { origin: [f64::NAN, 0.0, 0.0], ..good },
            Turn { dir: [0.0; 3], ..good },
            Turn { dir: [f64::NAN, 0.0, 1.0], ..good },
            Turn { dir: [2.0, 0.0, 0.0], ..good },
        ] {
            assert!(!t.is_valid(), "a degenerate turn is refused: {t:?}");
        }
    }
}
