//! How far a solidcore-tess plan's triangles stand off the exact surfaces
//! (M12.1, #940, #1029): sampled at the 15 barycentric points per triangle AND
//! certified continuously between samples by [`crate::mesh_bound`].
//! Provenance: our own design. Barycentric sampling is textbook (Farin, "Curves
//! and Surfaces for CAGD"); closed-form analytic distances are standard
//! analytic geometry; continuous upper bounds and Gauss-Newton projection use
//! solidcore's public evaluator (`EvalSurface`, `uv::project_with`) and
//! [`crate::mesh_bound`]. No HSMWorks material consulted.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rayon::prelude::*;
use solidcore::kernel::CancelToken;
use solidcore_record::brep;
use solidcore_tess::{FacePlan, TessPlan};

pub use crate::mesh_distance::analytic_distance;
use crate::mesh_sweep::{FaceOut, Sweep, face, sweep_pool};

/// Divisions per triangle side of the barycentric sampling grid: 4 gives
/// 15 points per triangle - the corners, three points on each side
/// (quarters and middle) and three inside.
pub const SAMPLE_DIVISIONS: usize = 4;

/// Maximum recursive 4-way sub-triangle refinement depth beyond `N = 4`
/// for [`measure`] (`N = 4 -> 8 -> 16 -> 32`).
pub(crate) const MAX_REFINE_DEPTH: u8 = 3;

/// [`measure_within`] refines a sub-triangle until its bound is inside the
/// tolerance (#917): at most this deep (`N = 4 * 2^12`), and at most
/// [`MAX_REFINE_SAMPLES`] new samples for one plan. Past either cap the
/// bound found so far is the judged one: never smaller than the truth.
pub(crate) const MAX_ADAPTIVE_DEPTH: u8 = 12;

/// The most samples [`measure_within`] adds by refinement for one plan.
pub const MAX_REFINE_SAMPLES: usize = 1 << 21;

/// What [`measure`] / [`measure_within`] found. Every distance in millimetres.
///
/// MEASURED:
/// - `parametric`: `|S(u, v) - T(u, v)|` at each sample's interpolated `(u, v)`.
/// - `analytic`: closed-form continuous upper bound to the untrimmed analytic
///   surface over every triangle of an analytic face.
/// - `projected`: certified continuous upper bound to the orthogonally
///   projected footpoint on spline and revolved faces (`faces_without_analytic`).
///
/// JUDGED (`gated`, held against `largest()`): `analytic` on analytic faces,
/// `projected` elsewhere, proven everywhere inside each triangle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deviation {
    /// Largest `parametric` distance over evaluated samples.
    pub parametric: f64,
    /// Largest continuous `analytic` distance bound over analytic faces.
    pub analytic: f64,
    /// Largest continuous `projected` distance bound over non-analytic faces.
    pub projected: f64,
    /// Largest judged distance bound (see above): what the tolerance binds.
    pub gated: f64,
    /// The record face of the largest judged distance bound.
    pub worst_face: Option<u32>,
    /// Sample points measured.
    pub samples: usize,
    /// Faces with triangles measured against an analytic surface.
    pub faces_analytic: usize,
    /// Faces with triangles measured by projection onto the plan surface.
    pub faces_without_analytic: usize,
}

impl Deviation {
    /// The judged continuous deviation upper bound: what the tolerance is held against.
    #[must_use]
    pub fn largest(&self) -> f64 {
        self.gated
    }
}

/// Why a face's triangles could not be measured.
#[derive(Debug, Clone, PartialEq)]
pub enum Unmeasured {
    /// The face's triangles have no surface to evaluate.
    NoSurface { face: u32 },
    /// The surface has no point at a sample's parameters, or projection failed.
    NoPoint { face: u32, uv: [f64; 2] },
    /// A triangle names a node the face does not have.
    BadIndex { face: u32 },
    /// The caller's time bound.
    Cancelled,
}

/// Measures every triangle of `plan` (see [`Deviation`]), adaptively tightening
/// between-sample continuous bounds up to `N = 32`.
pub fn measure(plan: &TessPlan, record: &brep::Brep, stop: &CancelToken) -> Result<Deviation, Unmeasured> {
    measure_inner(plan, record, None, None, stop)
}

/// Measures every triangle of `plan`, refining sub-triangles only where needed
/// to decide whether the continuous deviation stays within `tol_mm`.
pub fn measure_within(plan: &TessPlan, record: &brep::Brep, tol_mm: f64, stop: &CancelToken) -> Result<Deviation, Unmeasured> {
    measure_inner(plan, record, Some(tol_mm), None, stop)
}

/// The probe's stop rule (#4632): the exact final acceptance expression,
/// `bound + snap > tol`. The caller adds `snap` to `largest()` before it
/// judges, so this predicate and that test agree bit for bit: a stopped
/// probe always makes `judged > tol`, and the replan or refusal branch is
/// never skipped for a partial sweep. Exposed so the rounding-boundary pin
/// uses the production expression, not a copy of it.
#[must_use]
pub fn probe_is_over(bound: f64, tol: f64, snap: f64) -> bool {
    bound + snap > tol
}

/// The probe's stop data, carried through the sweep.
#[derive(Clone, Copy)]
pub(crate) struct ProbeStop {
    tol: f64,
    snap: f64,
}

impl ProbeStop {
    pub(crate) fn is_over(self, bound: f64) -> bool {
        probe_is_over(bound, self.tol, self.snap)
    }
}

/// [`measure_within`], stopping as soon as the exact final acceptance
/// expression holds for a certified bound: `bound + snap_mm > tol_mm`
/// (#4200, #4632). `snap_mm` is the weld snap the caller adds before it
/// judges; `probe_is_over` keeps this test and that addition in step. The
/// caller only needs the boolean "the judged deviation is past the
/// tolerance", and a partial sweep decides that. The [`Deviation`] is then
/// a partial one: `largest()` is a lower bound of the full figure, and
/// every judged test on it gives the full sweep's side. A sweep that never
/// stops is byte-identical to [`measure_within`].
pub fn measure_probe(plan: &TessPlan, record: &brep::Brep, tol_mm: f64, snap_mm: f64, stop: &CancelToken) -> Result<Deviation, Unmeasured> {
    measure_inner(plan, record, Some(tol_mm), Some(ProbeStop { tol: tol_mm, snap: snap_mm }), stop)
}

fn measure_inner(plan: &TessPlan, record: &brep::Brep, tol_mm: Option<f64>, probe: Option<ProbeStop>, stop: &CancelToken) -> Result<Deviation, Unmeasured> {
    // The sweep is parallel over faces (#4200). The refinement budget is
    // the serial cap, one shared atomic: a split reserves 3 samples from
    // it. As long as the plan's total refinement demand is under
    // [`MAX_REFINE_SAMPLES`] - every sweep so far - every reservation the
    // serial sweep granted is granted here, every refine decision is the
    // serial one, and the fold below sees the serial per-face values.
    // Past the cap the parallel sweep starves an arbitrary subset of faces
    // where the serial one starves the last ones; the judged value stays a
    // certified upper bound either way (a starved face keeps its parent
    // triangle's looser bound, never a smaller one). A per-face slice
    // would not have this property: it shrinks every face's allowance
    // below what the serial cap grants, loosening bounds on sweeps that
    // never touch the cap.
    let budget = AtomicUsize::new(MAX_REFINE_SAMPLES);
    // The probe's cross-face stop (#4632). A face's own gate trips the
    // acceptance expression exactly when the serial sweep's cumulative
    // check does (`gated` is the max of the per-face gates), so the flag
    // is the serial break condition: faces that have not started skip,
    // and faces in flight stop at `face`'s periodic checkpoint, as the
    // serial sweep never starts the faces past its break. A soft-stopped
    // face's partial bounds are certified, and the caller judges the
    // exact expression on the partial figure (#4632).
    let over = AtomicBool::new(false);
    // The probe flag only rides probe sweeps; a full sweep never reads it.
    let sweep = Sweep {
        tol_mm,
        probe,
        over: probe.is_some().then_some(&over),
        budget: &budget,
        stop,
    };
    let one = |f: &FacePlan| -> Result<Option<FaceOut>, Unmeasured> {
        if stop.is_cancelled() {
            return Err(Unmeasured::Cancelled);
        }
        if f.triangles.is_empty() {
            return Ok(None);
        }
        if over.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let analytic = record.faces.get(f.face as usize).map(|rf| &rf.surface);
        let has_analytic = analytic.is_some_and(|s| analytic_distance(s, [0.0; 3]).is_some());
        let s = f
            .surface
            .and_then(|i| plan.surfaces.get(i as usize))
            .ok_or(Unmeasured::NoSurface { face: f.face })?;
        let (p, a, r, g, n, stopped) = face(f, s, analytic.filter(|_| has_analytic), &sweep)?;
        if stopped {
            over.store(true, Ordering::Relaxed);
        }
        Ok(Some(FaceOut { face: f.face, p, a, r, g, n, analytic: has_analytic }))
    };
    // The faces' findings, one slot per face in plan order (the parallel
    // collect keeps plan order).
    let run = || {
        plan.faces
            .par_iter()
            .map(&one)
            .collect::<Vec<Result<Option<FaceOut>, Unmeasured>>>()
    };
    let serial = || plan.faces.iter().map(&one).collect::<Vec<Result<Option<FaceOut>, Unmeasured>>>();
    let results = if plan.faces.len() > 1 {
        match sweep_pool() {
            Some(pool) => pool.install(run),
            // No private pool: the sweep runs on the calling thread, as it
            // did serially. Never rayon's global pool as the fallback: its
            // threads have the default 2 MiB stack, and the evaluator
            // recurses (8 MiB, see sweep_pool), so a fallback there can
            // overflow the stack and abort the process; and a global pool
            // that cannot start panics.
            None => serial(),
        }
    } else {
        serial()
    };
    // The sweep's findings, walked in plan order as the serial sweep did:
    // an error is the first face in plan order that has one and that the
    // serial sweep would have reached, not one the parallel collect
    // happened to hand back.
    let mut found: Vec<Option<FaceOut>> = Vec::with_capacity(plan.faces.len());
    for r in results {
        match r {
            Ok(out) => found.push(out),
            Err(e) => {
                // The parallel sweep races faces; when it was cancelled,
                // that is the finding to report, not an error some other
                // face won the race with.
                if stop.is_cancelled() {
                    return Err(Unmeasured::Cancelled);
                }
                // The probe's cross-face stop is the serial break
                // condition: break on an error at plan index `k` only when
                // the faces before `k` already trip the acceptance
                // expression, `bound + snap > tol` on the partial figure
                // (`g` of each found face is the bound the face returned).
                // The serial sweep breaks at the first face whose
                // cumulative bound trips, so an error the serial sweep
                // would have met first is the sweep's finding, not one a
                // later face's trip may absorb: return it. A trip face's
                // returned gate can sit below the trip when it soft-stopped
                // on another face's flag; the rule then returns the error,
                // which is the refusal - the safe side. A full sweep has no
                // stop rule and always keeps the refusal.
                let tripped_before = probe.is_some_and(|p| {
                    let bound = found.iter().flatten().map(|f| f.g).fold(0.0_f64, f64::max);
                    p.is_over(bound)
                });
                if tripped_before {
                    break;
                }
                return Err(e);
            }
        }
    }
    // The serial fold, over the faces in plan order: the maxima are
    // associative, and the worst-face tie-break is the serial one - the
    // first face with the strictly largest gate.
    let mut out = Deviation::default();
    let mut worst = (0.0_f64, None);
    for r in found.into_iter().flatten() {
        out.parametric = out.parametric.max(r.p);
        out.analytic = out.analytic.max(r.a);
        out.projected = out.projected.max(r.r);
        out.samples = out.samples.saturating_add(r.n);
        out.gated = out.gated.max(r.g);
        if r.analytic {
            out.faces_analytic += 1;
        } else {
            out.faces_without_analytic += 1;
        }
        if r.g > worst.0 || worst.1.is_none() {
            worst = (r.g, Some(r.face));
        }
    }
    out.worst_face = worst.1;
    Ok(out)
}
