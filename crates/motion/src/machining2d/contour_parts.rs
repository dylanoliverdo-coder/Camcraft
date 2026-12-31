//! #6729: the first pass of each closed 2D Contour chain, on the part threads.
//! A chain's region, area controls and first contour read only that chain's
//! inputs, so the passes run together. A part's outcome is a value in its
//! slot: a refusal, `Cancelled` for a part that starts after a cancel, or
//! `PART_PANICKED` for a caught panic. The caller's ordered fold decides the
//! result. The 2D contour path has no cancel point of its own.
//!
//! Provenance: our own design (docs/decisions/6729-sketch-contour-threads.md). No vendor material consulted.

use std::panic::{AssertUnwindSafe, catch_unwind};

use camcraft_sim::verify::AvoidSpec;

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};

use super::contour::{ContourParams, Side, contour};
use super::contour_avoid::contour_avoid;
use super::contour_keep::{KeepClear, closed_contour_clear};
use super::face::GenError;

/// The points of one closed chain, with its resolved side and climb, and the
/// other contours that its cut stays clear of (#10214).
#[derive(Clone, Copy, Debug)]
pub struct ClosedChain<'a> {
    pub pts: &'a [Point2],
    pub side: Side,
    pub climb: bool,
    pub keep: KeepClear<'a>,
}

/// The inputs and the first contour of one closed chain, before its carried top.
pub struct FirstPass {
    pub region: Region,
    pub params: ContourParams,
    pub first: Result<Toolpath, GenError>,
}

/// The contour of one closed region, through the avoid spec when it is set.
pub fn closed_contour(region: &Region, p: &ContourParams, avoid: Option<&AvoidSpec>) -> Result<Toolpath, GenError> {
    match avoid {
        Some(spec) => contour_avoid(region, p, spec),
        None => contour(region, p),
    }
}

/// The first pass of every closed chain, in input order. The `area` closure
/// shapes each raw region for the chain's side. A part's refusal or panic
/// stays in its own slot, so the caller's fold returns the earliest refusal.
/// The `Err` return is kept for the part runner's own failures.
pub fn closed_first_passes<A>(
    chains: &[ClosedChain<'_>],
    cp: &ContourParams,
    avoid: Option<&AvoidSpec>,
    area: A,
) -> Result<Vec<Result<FirstPass, GenError>>, GenError>
where
    A: Fn(Region, Side) -> Result<Region, GenError> + Sync,
{
    crate::parallel::map_parts(chains, |chain| Ok(guarded_pass(chain, cp, avoid, &area)))
}

/// One part, with a panic turned into a refusal in its slot.
fn guarded_pass<A>(
    chain: &ClosedChain<'_>,
    cp: &ContourParams,
    avoid: Option<&AvoidSpec>,
    area: &A,
) -> Result<FirstPass, GenError>
where
    A: Fn(Region, Side) -> Result<Region, GenError>,
{
    catch_unwind(AssertUnwindSafe(|| one_pass(chain, cp, avoid, area)))
        .unwrap_or_else(|_| Err(GenError::Invalid(crate::parallel::PART_PANICKED.to_owned())))
}

/// The first pass of one chain: its region, its params, its contour. A part
/// that starts after a cancel stops at once.
fn one_pass<A>(
    chain: &ClosedChain<'_>,
    cp: &ContourParams,
    avoid: Option<&AvoidSpec>,
    area: &A,
) -> Result<FirstPass, GenError>
where
    A: Fn(Region, Side) -> Result<Region, GenError>,
{
    if crate::cancel::requested() {
        return Err(GenError::Cancelled);
    }
    let raw = Region::new(vec![Loop::new(chain.pts.to_vec())?])?;
    let region = area(raw, chain.side)?;
    let mut params = cp.clone();
    params.side = chain.side;
    params.climb = chain.climb;
    let first = closed_contour_clear(&region, &params, avoid, chain.keep);
    Ok(FirstPass { region, params, first })
}
