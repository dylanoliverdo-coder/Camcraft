//! #1531: the Waterline pattern of 3D Finish for a flat or bull-nose
//! cutter, as one call: plan every level, then cut the contours.
//!
//! Provenance: a Z-level finish at a stated stepdown is general
//! machining practice. The travel margin is our own rule. No vendor
//! material consulted.

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::machining2d::GenError;

use super::{emit, plan, work_top, Schedule, ShapedMotion, ShapedTool};

/// How far above the top of the model and stock the tool may rapid, mm.
/// Below this plane it moves at a feed. A rapid exactly at the top could
/// run along the top face.
pub const TRAVEL_MARGIN: f64 = 1.0;

/// One flat or bull-nose Waterline job, in the generator's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedWaterline {
    pub diameter: f64,
    /// 0 for a flat end mill, less than the radius for a bull-nose.
    pub corner_radius: f64,
    /// The cutting length above the tip.
    pub flute_len: f64,
    /// Tip-Z of the first level.
    pub top_z: f64,
    /// Tip-Z of the last level.
    pub bottom_z: f64,
    /// The stated Z step between levels.
    pub stepdown: f64,
    pub clearance_z: f64,
    /// The plane the tool rapids down to before it feeds in. `None` is
    /// clearance. It is raised to [`TRAVEL_MARGIN`] over the work top.
    pub retract_z: Option<f64>,
    /// The top of the stock, which may stand over the model.
    pub stock_top_z: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
}

/// The contours at every level from `top_z` down to `bottom_z`, cut with
/// straight moves. Every contour is a whole closed loop: a vertical feed
/// in on its first point, the loop, and a feed out up the same column.
///
/// A level whose loop counts disagree ([`super::Level::agrees`]) is named
/// in a note: a loop the pad opened, closed or dropped leaves stock there,
/// and never moves the tool into the model.
pub fn shaped_waterline(facets: &[Triangle], job: &ShapedWaterline) -> Result<Toolpath, GenError> {
    let tool = ShapedTool { diameter: job.diameter, corner: job.corner_radius, flute: job.flute_len };
    let schedule = Schedule::new(job.top_z, job.bottom_z, job.stepdown)?;
    let work_top_z = work_top(facets, job.stock_top_z);
    let floor = work_top_z + TRAVEL_MARGIN;
    if !(floor.is_finite() && job.clearance_z.is_finite() && job.clearance_z >= floor) {
        return Err(GenError::Invalid(format!(
            "Waterline with a flat end mill or bull-nose needs Clearance Z at least {TRAVEL_MARGIN} mm above the \
             top of the model and stock (z {work_top_z:.3})"
        )));
    }
    let wanted = job.retract_z.unwrap_or(job.clearance_z);
    if !wanted.is_finite() {
        return Err(GenError::Invalid("Waterline with a flat end mill or bull-nose needs a finite retract plane".into()));
    }
    let rapid_floor_z = wanted.clamp(floor, job.clearance_z);
    let levels = plan(facets, &tool, &schedule)?;
    let motion = ShapedMotion {
        work_top_z,
        clearance_z: job.clearance_z,
        rapid_floor_z,
        feed: job.feed,
        plunge_feed: job.plunge_feed,
        climb: job.climb,
    };
    let mut path = emit(&levels, &motion)?;
    let odd: Vec<String> = levels.iter().filter(|l| !l.agrees()).map(|l| format!("{:.4}", l.tip)).collect();
    if !odd.is_empty() {
        path.notes.push(format!(
            "Waterline: the loop counts disagree at tip Z {} - stock may be left there",
            odd.join(", ")
        ));
    }
    if rapid_floor_z > wanted {
        path.notes.push(format!(
            "Waterline: the retract plane is raised to z {rapid_floor_z:.3}, {TRAVEL_MARGIN} mm over the top of \
             the model and stock"
        ));
    }
    Ok(path)
}
