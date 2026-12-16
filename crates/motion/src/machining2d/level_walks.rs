//! The planar level ladder with a cancel point and one progress step per
//! level (#6956): the same walk as `levels::run_level_walks`, for the
//! pocket and the adaptive spiral. Provenance: our own design notes (#4444).

use crate::cl::PathBuilder;
use crate::geo2d::Point2;

use super::GenError;
use super::arcs::Seg;
use super::levels::{Cert, Motion, WalkState, walk_one_level};

/// [`super::levels::run_level_walks`] that stops at the next level when
/// this thread's cancel flag is set. It announces `zs.len()` progress
/// steps and counts one at each level. A run that is not cancelled
/// gives the same moves; a cancelled run returns
/// `Err(GenError::Cancelled)`, and the caller drops the builder.
pub(super) fn level_walks(
    b: &mut PathBuilder,
    passes: &[Vec<Point2>],
    zs: &[f64],
    m: &Motion,
    runs: Option<&[Vec<Seg>]>,
    center: Option<&Cert<'_>>,
    links_cert: Option<&Cert<'_>>,
) -> Result<f64, GenError> {
    crate::progress::expect(zs.len());
    let mut ws = WalkState::new(m.top_z);
    for &z in zs {
        crate::cancel::check()?;
        walk_one_level(b, z, passes, runs, m, center, links_cert, None, &mut ws);
    }
    ws.finish(b, m);
    Ok(ws.last_mat_top())
}
