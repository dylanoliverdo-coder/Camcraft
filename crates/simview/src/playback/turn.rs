//! The part on an indexed A axis in the 3D playback (#2587). The stock and
//! its cuts are in the part frame; the picture shows the machine's view:
//! the part turned about X through the work offset's Y0 Z0, and the tool
//! upright. The eye and the lamp are turned into the part frame, so that
//! the march reads the stock as it is and nothing is cut again.
//! Provenance: RS-274 / ISO 841 for the A axis; the rotation about X is
//! the textbook one, with the `cl::pose` axis `Rx(A) z` (as `check::frames`).

use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::preview::PreviewCamera;

/// How the part stands: the sine and the cosine of the angle about X that
/// takes the work frame into the part frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    sin: f64,
    cos: f64,
}

impl Turn {
    /// The part as it stands at A0.
    pub const NONE: Self = Self { sin: 0.0, cos: 1.0 };

    /// The turn of a move by its tool axis `(0, -sin A, cos A)`.
    #[must_use]
    pub fn of(mv: &Move) -> Self {
        mv.axis.map_or(Self::NONE, |a| Self { sin: -a[1], cos: a[2] })
    }

    /// The work-frame point (or direction) `p` in the part frame.
    #[must_use]
    pub fn to_part(self, p: Point3) -> Point3 {
        Point3::new(p.x, p.y * self.cos - p.z * self.sin, p.y * self.sin + p.z * self.cos)
    }

    /// The part-frame point (or direction) `p` in the work frame.
    #[must_use]
    pub fn to_work(self, p: Point3) -> Point3 {
        Point3::new(p.x, p.y * self.cos + p.z * self.sin, p.z * self.cos - p.y * self.sin)
    }

    /// The eye `camera` of the work frame, in the part frame.
    #[must_use]
    pub fn camera(self, camera: PreviewCamera) -> PreviewCamera {
        PreviewCamera {
            eye: self.to_part(camera.eye),
            fwd: self.to_part(camera.fwd),
            right: self.to_part(camera.right),
            up: self.to_part(camera.up),
            ..camera
        }
    }
}

/// The box around `lo..hi` (part frame) as it stands at A0 and at each of
/// `turns`, in the work frame: what the eye must hold.
pub(super) fn around((lo, hi): (Point3, Point3), turns: &[Turn]) -> (Point3, Point3) {
    let mut out = (lo, hi);
    let mut last = Turn::NONE;
    for turn in turns {
        if *turn == last {
            continue;
        }
        last = *turn;
        for i in 0..8 {
            let pick = |bit: u32, a: f64, b: f64| if i >> bit & 1 == 0 { a } else { b };
            let p = turn.to_work(Point3::new(pick(0, lo.x, hi.x), pick(1, lo.y, hi.y), pick(2, lo.z, hi.z)));
            out.0 = Point3::new(out.0.x.min(p.x), out.0.y.min(p.y), out.0.z.min(p.z));
            out.1 = Point3::new(out.1.x.max(p.x), out.1.y.max(p.y), out.1.z.max(p.z));
        }
    }
    out
}
