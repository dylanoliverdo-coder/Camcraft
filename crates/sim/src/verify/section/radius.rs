//! Axial cone footprint at the finished wall top, from machine-tool handbook point geometry and issues #3020/#3451.

use crate::cl::{Move, Toolpath};
use crate::verify::probe::{Atom, Prof};
use crate::verify::{Cutter, Mode, VerifyContext};

/// Static hole walls end at the part top when supplied, else the stock top.
/// For an ordinary axial cone,
/// only its radius below that plane can cut those walls. Model sections,
/// other paths and untrusted cutter shapes retain the nominal radius.
/// #4990: a counterbore's pilot is what runs in the declared hole; its
/// cutting face opens the counterbore above it, which the solid law
/// judges against the part. So an axial move reads the pilot's radius.
pub(super) struct Radius {
    nominal: f64,
    top: f64,
    cone: Option<Atom>,
    pilot: Option<f64>,
}

impl Radius {
    pub(super) fn new(path: &Toolpath, cx: &VerifyContext) -> Self {
        let judged = cx.model.is_none()
            && cx.mode == Mode::Boundary
            && !cx.rims.is_empty()
            // An explicit axis is modal: even a later None can retain
            // a prior tilt. Keep the existing law for the whole path.
            && path.moves.iter().all(|m| m.axis.is_none());
        let cutter = Cutter::judged(cx.tool, cx.cutter);
        let cone = judged.then(|| cutter.atoms().into_iter().next()).flatten().filter(|atom| matches!(atom.prof, Prof::Cone { .. }));
        let pilot = judged.then(|| cutter.read_pilot()).flatten().map(|(pr, _)| pr);
        Self { nominal: cx.tool.radius, top: cx.rim_top_z.unwrap_or(cx.stock_top_z), cone, pilot }
    }

    /// Whether this move reads at its own cone radius in [`Self::at`]: a
    /// straight axial move whose deepest end is less than one cone height
    /// below the finished wall top. The countersink exemption (#7129)
    /// excuses loops only while this reads. A pilot (#4990) reads its own
    /// radius, never a cone's.
    pub(super) fn cone_read(&self, m: &Move) -> bool {
        let (Some(cone), None, true) = (self.cone, self.pilot, axial(m)) else { return false };
        let depth = self.top - m.from.z.min(m.to.z);
        depth.is_finite() && depth < cone.z1
    }

    pub(super) fn at(&self, m: &Move) -> f64 {
        if let Some(pr) = self.pilot.filter(|_| axial(m)) {
            return pr;
        }
        let Some(cone) = self.cone.filter(|_| self.cone_read(m)) else { return self.nominal };
        // The deepest endpoint bounds an axial linear move, in either
        // direction. At or above the cone's top, keep the full cylinder.
        let depth = self.top - m.from.z.min(m.to.z);
        cone.rho(depth.max(0.0))
    }
}

/// A straight move along Z.
fn axial(m: &Move) -> bool {
    m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y
}

#[cfg(test)]
mod tests {
    use super::Radius;
    use crate::cl::{Move, MoveKind, Toolpath};
    use crate::geo2d::{Point2, Region};
    use crate::geometry::{Point3, Triangle};
    use crate::verify::{Cutter, Mode, ToolGeom, VerifyContext};

    fn radius_at_depth_one(flute_len: f64, model: Option<&[Triangle]>, stock_top_z: f64) -> f64 {
        let geometry = ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len,
            shank_radius: 3.0,
            shank_len: 40.0,
            holder_radius: 10.0,
            holder_len: 60.0,
        };
        let cutter = Cutter { tip_angle: 120.0, ..Cutter::flat(&geometry) };
        let movement = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 12.0), Point3::new(0.0, 0.0, 11.0), Some(80.0));
        let path = Toolpath { moves: vec![movement], ..Default::default() };
        let region = Region::default();
        let rims = [(Point2::new(0.0, 0.0), 2.5)];
        let context = VerifyContext {
            region: &region,
            model,
            tool: &geometry,
            cutter: Some(cutter),
            mode: Mode::Boundary,
            stock_top_z,
            rims: &rims,
            ..Default::default()
        };
        Radius::new(&path, &context).at(&path.moves[0])
    }

    #[test]
    fn a_pilot_is_what_an_axial_move_holds_to_the_declared_hole() {
        // #4990: an 11 mm counterbore on a 6 x 3 mm pilot, in a 6 mm rim.
        let geometry = ToolGeom {
            radius: 5.5,
            nose_radius: 0.0,
            flute_len: 22.0,
            shank_radius: 5.5,
            shank_len: 40.0,
            holder_radius: 10.0,
            holder_len: 60.0,
        };
        let cutter = Cutter { pilot: Some((3.0, 3.0)), ..Cutter::flat(&geometry) };
        let axial = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 12.0), Point3::new(0.0, 0.0, 3.0), Some(80.0));
        let across = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 3.0), Point3::new(1.0, 0.0, 3.0), Some(80.0));
        let path = Toolpath { moves: vec![axial, across], ..Default::default() };
        let (region, rims) = (Region::default(), [(Point2::new(0.0, 0.0), 3.0)]);
        let context = VerifyContext {
            region: &region,
            tool: &geometry,
            cutter: Some(cutter),
            mode: Mode::Boundary,
            stock_top_z: 10.0,
            rims: &rims,
            ..Default::default()
        };
        let radius = Radius::new(&path, &context);
        assert_eq!(radius.at(&path.moves[0]), 3.0, "the pilot runs in the hole");
        assert_eq!(radius.at(&path.moves[1]), 5.5, "a move across the hole keeps the full cutter");
        assert!(!radius.cone_read(&path.moves[0]), "a pilot is no cone: the countersink exemption (#7129) stays shut");
        let model = VerifyContext { model: Some(&[]), ..context.clone() };
        assert_eq!(Radius::new(&path, &model).at(&path.moves[0]), 5.5, "model sections keep their radius law");
    }

    #[test]
    fn model_sections_keep_the_nominal_radius() {
        assert!(radius_at_depth_one(30.0, None, 12.0) < 2.0, "the matching cone clears the pilot without a model");
        assert_eq!(radius_at_depth_one(30.0, Some(&[]), 12.0), 3.0, "model sections retain their existing radius law");
    }

    #[test]
    fn a_short_flute_cone_keeps_the_nominal_radius_at_the_shank() {
        assert_eq!(radius_at_depth_one(0.5, None, 12.0), 3.0, "the matching shank enters before the programmed depth");
    }

    #[test]
    fn nonfinite_stock_top_keeps_the_nominal_radius() {
        for top in [f64::NAN, f64::INFINITY] {
            assert_eq!(radius_at_depth_one(30.0, None, top), 3.0, "top {top} cannot prove a reduced cone radius");
        }
    }
}
