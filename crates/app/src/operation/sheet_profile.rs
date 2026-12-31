//! The planar geometry a waterjet or laser profile cuts (#5858): the
//! picked contours (or the model's through-silhouette), the part's
//! silhouette the kerf may never reach, and the stock outline an edge
//! start leads in from - prepared into one value that the process's
//! worker consumes without the world or the job.
//!
//! The two processes share this geometry; their conditions (the tool's
//! kind, the kerf, the leads, power or abrasive) stay in their own
//! inputs (`waterjet_op::waterjet_params`, `laser_op::laser_params`),
//! read before the geometry so the refusal order is the process's own.
//!
//! Provenance: our own glue; no outside source.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::slice;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::tools::Tool;
use crate::verify::Warning;

use super::material::FOOTPRINT_SAMPLES;
use super::types::OpParams;
use super::ResolvedHeights;

/// A sheet profile's prepared geometry: what the cut is laid on. Tests
/// build one directly and hand it to `waterjet_op::cut_waterjet` or
/// `laser_op::cut_laser`.
#[derive(Debug, Clone, Default)]
pub struct SheetProfile {
    /// The closed rings to cut.
    pub loops: Vec<Loop>,
    /// The open runs to cut.
    pub chains: Vec<Vec<Point2>>,
    /// The part's silhouette, which the kerf may never reach (empty for
    /// a job without a model).
    pub part: Region,
    /// The stock outline an edge start leads in from (#5107); `None`
    /// when the leads do not start at the edge or the stock reads none.
    pub plate: Option<Region>,
}

/// The job's side of a sheet profile, read only when the process's
/// own inputs stand: `picks` is the picked contours (closed rings, open
/// runs) when the source is a selection; otherwise `base` - the model's
/// through-silhouette - is cut whole. `facets` is the model whose
/// silhouette the kerf may never reach, `model_excess` how much coarser
/// than promised it is (#1053). `plate` reads the outline of the
/// setup's stock; it is called only for an edge start (#5107).
pub(super) struct SheetSource<'a, B, P> {
    pub(super) picks: Option<(Vec<Loop>, Vec<Vec<Point2>>)>,
    pub(super) base: B,
    pub(super) facets: &'a [Triangle],
    pub(super) model_excess: f64,
    pub(super) plate: P,
}

impl<B, P> SheetSource<'_, B, P>
where
    B: FnOnce() -> Result<Region, GenError>,
    P: FnOnce() -> Option<Region>,
{
    /// The geometry, read in the order the cut has always read it: the
    /// part's silhouette, the contours, then the plate. `voice` names
    /// the process in a refusal ("waterjet profile", "laser profile").
    pub(super) fn prepare(self, voice: &str, edge_start: bool) -> Result<SheetProfile, GenError> {
        let part = if self.facets.is_empty() {
            Region::empty()
        } else {
            slice::project(self.facets, FOOTPRINT_SAMPLES)
                .map_err(|e| GenError::Invalid(format!("{voice}: the part's silhouette is unreadable: {e}")))?
        };
        let (loops, chains) = match self.picks {
            Some(geom) => geom,
            None => ((self.base)()?.loops().to_vec(), Vec::new()),
        };
        // #5107: an edge start leads in from off the sheet (the stock outline).
        let plate = if edge_start { (self.plate)() } else { None };
        Ok(SheetProfile { loops, chains, part, plate })
    }
}

/// The stock outline of the setup, read from its facets: the plate an
/// edge start leads in from (#5107). `None` for no stock or an empty
/// outline.
pub(super) fn stock_plate(stock_facets: Option<&[Triangle]>) -> Option<Region> {
    stock_facets.and_then(|f| slice::project(f, FOOTPRINT_SAMPLES).ok()).filter(|r| !r.is_empty())
}

/// Generate a waterjet or laser profile through its process's entry.
pub(super) fn generate<B, P>(
    params: &OpParams,
    tool: &Tool,
    hs: &ResolvedHeights,
    source: SheetSource<'_, B, P>,
) -> Result<(Toolpath, Vec<Warning>), GenError>
where
    B: FnOnce() -> Result<Region, GenError>,
    P: FnOnce() -> Option<Region>,
{
    match params {
        OpParams::WaterjetProfile(op) => super::waterjet_op::generate_waterjet(op, tool, hs, source),
        OpParams::LaserProfile(op) => super::laser_op::generate_laser(op, tool, hs, source),
        _ => Err(GenError::Invalid("a sheet profile is a waterjet or a laser cut".into())),
    }
}

#[cfg(test)]
mod tests {
    //! #5858: the preparation in its own words - picks win over the
    //! model (whose silhouette is then never read), open runs ride
    //! along, and the plate is read for an edge start only.
    use super::*;

    fn square(h: f64) -> Loop {
        Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]).expect("a square")
    }

    fn source<'a>(
        picks: Option<(Vec<Loop>, Vec<Vec<Point2>>)>,
    ) -> SheetSource<'a, impl FnOnce() -> Result<Region, GenError>, impl FnOnce() -> Option<Region>> {
        SheetSource {
            picks,
            base: || Region::new(vec![square(20.0)]).map_err(|e| GenError::Invalid(format!("{e:?}"))),
            facets: &[],
            model_excess: 0.0,
            plate: || Region::new(vec![square(30.0)]).ok(),
        }
    }

    #[test]
    fn picks_win_over_the_model_and_keep_their_open_runs() {
        let run = vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0)];
        let p = source(Some((vec![square(5.0)], vec![run.clone()]))).prepare("waterjet profile", false).expect("prepares");
        assert_eq!(format!("{:?}", p.loops), format!("{:?}", vec![square(5.0)]));
        assert_eq!(p.chains, vec![run]);
        assert!(p.part.is_empty() && p.plate.is_none());
    }

    #[test]
    fn without_picks_the_model_is_cut_whole_and_the_plate_is_read_for_an_edge_start_only() {
        let whole = source(None).prepare("laser profile", false).expect("prepares");
        let model = Region::new(vec![square(20.0)]).expect("the model");
        assert_eq!(format!("{:?}", whole.loops), format!("{:?}", model.loops()));
        assert!(whole.chains.is_empty() && whole.plate.is_none());
        let edge = source(None).prepare("laser profile", true).expect("prepares");
        assert_eq!(edge.plate.map(|r| format!("{:?}", r.loops())), Some(format!("{:?}", Region::new(vec![square(30.0)]).expect("the plate").loops())));
    }
}
