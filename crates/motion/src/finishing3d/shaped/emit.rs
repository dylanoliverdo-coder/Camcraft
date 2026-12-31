//! #1531: straight moves along the planned contours, and the links
//! between them.
//!
//! Provenance: plunge, cut, lift and traverse is general machining
//! practice. No vendor material consulted.

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::{GenError, Seg};

use super::super::scan::push_walk;
use super::{Level, TRAVEL_MARGIN};

/// The heights, feeds and direction of one path.
///
/// Rapids stay at or above `rapid_floor_z`. Below it the tool goes down
/// at the plunge feed and up at the cutting feed. It crosses in XY on
/// the clearance plane only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShapedMotion {
    /// The top of the model and the stock together ([`work_top`]). The
    /// rapid floor must stand [`TRAVEL_MARGIN`] above it.
    pub(crate) work_top_z: f64,
    pub(crate) clearance_z: f64,
    /// No rapid goes below this plane.
    pub(crate) rapid_floor_z: f64,
    pub(crate) feed: f64,
    pub(crate) plunge_feed: f64,
    /// Climb under M3 keeps the material on the right of travel, which
    /// is the 2D rule (#1555). The stored order has it on the left.
    pub(crate) climb: bool,
}

/// The higher of the model's top and `stock_top`. A `stock_top` that
/// isn't finite gives NaN, which [`emit`] refuses.
pub(crate) fn work_top(facets: &[Triangle], stock_top: f64) -> f64 {
    if !stock_top.is_finite() {
        return f64::NAN;
    }
    facets.iter().flat_map(|f| [f.a.z, f.b.z, f.c.z]).fold(stock_top, f64::max)
}

impl ShapedMotion {
    fn validate(&self, levels: &[Level]) -> Result<(), GenError> {
        let finite = [
            self.work_top_z,
            self.clearance_z,
            self.rapid_floor_z,
            self.feed,
            self.plunge_feed,
        ]
        .into_iter()
        .all(f64::is_finite);
        // A level with no loop is never visited, so it sets no height.
        let top = levels
            .iter()
            .filter(|l| !l.contours.is_empty())
            .map(|l| l.tip)
            .fold(f64::NEG_INFINITY, f64::max);
        let ordered = top <= self.rapid_floor_z && self.rapid_floor_z <= self.clearance_z;
        if !(finite && ordered && self.feed > 0.0 && self.plunge_feed > 0.0) {
            return Err(GenError::Invalid(
                "shaped waterline needs positive feeds, cut levels at or below its travel planes, and a \
                 rapid floor at or below clearance"
                    .into(),
            ));
        }
        // Clearance is at or above the rapid floor by now. A rapid at
        // the top itself could run along the top face.
        if self.rapid_floor_z < self.work_top_z + TRAVEL_MARGIN {
            return Err(GenError::Invalid(format!(
                "shaped waterline needs its rapid floor and clearance {TRAVEL_MARGIN} mm or more above the top \
                 of the model and stock (z {})",
                self.work_top_z
            )));
        }
        Ok(())
    }
}

/// Cut every planned contour with straight moves. Nothing is fitted or
/// trimmed. Every contour starts and ends at its first stored point.
pub(crate) fn emit(levels: &[Level], m: &ShapedMotion) -> Result<Toolpath, GenError> {
    m.validate(levels)?;
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, m.clearance_z));
    let mut last: Option<f64> = None;
    for level in levels {
        for c in &level.contours {
            let Some((&entry, rest)) = c.points.split_first() else { continue };
            link(&mut b, m, last, entry);
            b.push(MoveKind::Plunge, Point3::new(entry.x, entry.y, level.tip), Some(m.plunge_feed));
            let mut walk: Vec<Point2> = rest.to_vec();
            if m.climb {
                walk.reverse();
            }
            walk.push(entry);
            push_walk(&mut b, &[Seg::Line(walk)], level.tip, m.feed);
            last = Some(level.tip);
        }
    }
    if last.is_none() {
        return Err(GenError::Empty("no scheduled level cuts into the model's contact region".into()));
    }
    lift(&mut b, m);
    let path = b.finish();
    if !path.all_finite() || !path.is_chained() || path.has_arcs() {
        return Err(GenError::Invalid(
            "shaped waterline made a broken, curved or non-finite path".into(),
        ));
    }
    Ok(path)
}

/// Travel to the column over `entry`, ready to plunge to `tip`.
fn link(b: &mut PathBuilder, m: &ShapedMotion, last: Option<f64>, entry: Point2) {
    if last.is_some() {
        lift(b, m);
    }
    b.push(MoveKind::Rapid, Point3::new(entry.x, entry.y, m.clearance_z), None);
    b.push(MoveKind::Rapid, Point3::new(entry.x, entry.y, m.rapid_floor_z), None);
}

/// Go straight up to clearance. The contour is closed, so this is the
/// column of its own plunge.
fn lift(b: &mut PathBuilder, m: &ShapedMotion) {
    let at = b.at();
    b.push(MoveKind::Feed, Point3::new(at.x, at.y, m.rapid_floor_z), Some(m.feed));
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, m.clearance_z), None);
}
