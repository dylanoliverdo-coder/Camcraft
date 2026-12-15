//! The deviation sweep's machinery: the per-face worker, one face's
//! contribution, the sweep's shared state and the worker pool the sweep
//! runs on. Split from [`crate::mesh_deviation`] for the 400-line law.
//! Provenance: our own design; see [`crate::mesh_deviation`].

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use solidcore::eval::plan::uv;
use solidcore::kernel::CancelToken;
use solidcore_record::brep;
use solidcore_tess::{EvalSurface, FacePlan};

use crate::P3;
use crate::mesh_bound::{analytic_is_exact, analytic_tri_bound, norm, parametric_eps, project_sample, sub};
use crate::mesh_deviation::{MAX_ADAPTIVE_DEPTH, MAX_REFINE_DEPTH, ProbeStop, SAMPLE_DIVISIONS, Unmeasured};
use crate::mesh_distance::analytic_distance;

#[derive(Clone, Copy)]
struct SamplePt {
    p: P3,
    q: [f64; 2],
    d: f64,
    exact: bool,
}

fn point(s: &EvalSurface, uv_in: [f64; 2]) -> Option<P3> {
    let (p, _, _) = s.derivs(uv_in[0], uv_in[1])?;
    let p = [p.x, p.y, p.z];
    p.iter().all(|c| c.is_finite()).then_some(p)
}

/// One measured face's contribution to the sweep's fold
/// ([`crate::mesh_deviation::measure_inner`]).
pub(crate) struct FaceOut {
    pub(crate) face: u32,
    pub(crate) p: f64,
    pub(crate) a: f64,
    pub(crate) r: f64,
    pub(crate) g: f64,
    pub(crate) n: usize,
    pub(crate) analytic: bool,
}

/// The sweep's worker pool. The kernel's evaluator and its projections
/// recurse (this file's `face` and `subtri_bound`), and a native main
/// thread's stack is 8 MiB where Rust starts other threads with 2 MiB;
/// solidcore-tess asks its planner pool for the same. `None` when the pool
/// cannot start: the caller then runs the sweep on the calling thread,
/// serially, as it did before the pool. Never rayon's global pool as a
/// fallback: its threads have the default 2 MiB stack, so the sweep can
/// overflow one and abort the process, and a global pool that cannot
/// start panics.
pub(crate) fn sweep_pool() -> Option<&'static rayon::ThreadPool> {
    static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .thread_name(|i| format!("camcraft-kernel-sweep-{i}"))
            .stack_size(8 << 20)
            .build()
            .ok()
    })
    .as_ref()
}

/// The sweep's shared state: the tolerance, the probe's stop rule, the
/// probe's cross-face flag, the refinement budget and the caller's time
/// bound. All shared refs, so a face runs on any sweep-pool thread.
pub(crate) struct Sweep<'a> {
    pub(crate) tol_mm: Option<f64>,
    pub(crate) probe: Option<ProbeStop>,
    pub(crate) over: Option<&'a AtomicBool>,
    pub(crate) budget: &'a AtomicUsize,
    pub(crate) stop: &'a CancelToken,
}

impl Sweep<'_> {
    /// Reserves 3 budget units for one split. `false` when the budget is
    /// spent: the caller keeps its triangle's unrefined bound.
    pub(crate) fn take_budget(&self) -> bool {
        let budget = self.budget;
        let mut cur = budget.load(Ordering::Relaxed);
        loop {
            if cur < 3 {
                return false;
            }
            match budget.compare_exchange_weak(cur, cur - 3, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => return true,
                Err(c) => cur = c,
            }
        }
    }

    /// The probe's cross-face flag, read at `face`'s periodic checkpoint:
    /// `true` when a face's gate tripped the acceptance expression and
    /// faces in flight may stop early. A full sweep has no flag and never
    /// soft-stops.
    pub(crate) fn soft_stopped(&self) -> bool {
        self.over.is_some_and(|o| o.load(Ordering::Relaxed))
    }
}

enum FaceBoundCtx<'a> {
    Analytic {
        surf: &'a brep::Surface,
        face: u32,
    },
    Parametric {
        s: &'a EvalSurface,
        dom: &'a uv::Domain,
        starts: &'a uv::Starts,
        face: u32,
    },
}

fn eval_mid(
    ctx: &FaceBoundCtx<'_>,
    a: SamplePt,
    b: SamplePt,
    n: &mut usize,
) -> Result<SamplePt, Unmeasured> {
    let p = [0, 1, 2].map(|k| 0.5 * (a.p[k] + b.p[k]));
    *n = n.saturating_add(1);
    match ctx {
        FaceBoundCtx::Analytic { surf, face } => {
            let d = analytic_distance(surf, p).ok_or(Unmeasured::NoPoint { face: *face, uv: [0.0; 2] })?;
            Ok(SamplePt { p, q: [0.0; 2], d, exact: true })
        }
        FaceBoundCtx::Parametric { s, dom, starts, face } => {
            let hint = [0, 1].map(|k| 0.5 * (a.q[k] + b.q[k]));
            let (q, d) = project_sample(s, dom, starts, p, Some(hint))
                .ok_or(Unmeasured::NoPoint { face: *face, uv: hint })?;
            Ok(SamplePt { p, q, d, exact: true })
        }
    }
}

fn ensure_projected(ctx: &FaceBoundCtx<'_>, tri: &mut [SamplePt; 3]) -> Result<(), Unmeasured> {
    let FaceBoundCtx::Parametric { s, dom, starts, face } = ctx else {
        return Ok(());
    };
    let q0 = tri[0].q;
    for (idx, pt) in tri.iter_mut().enumerate() {
        if !pt.exact {
            let (mut pq, pd) = project_sample(s, dom, starts, pt.p, Some(pt.q))
                .ok_or(Unmeasured::NoPoint { face: *face, uv: pt.q })?;
            if idx > 0 {
                pq = [uv::unwrap(pq[0], q0[0], dom.period[0]), uv::unwrap(pq[1], q0[1], dom.period[1])];
            }
            pt.q = pq;
            pt.d = pd;
            pt.exact = true;
        }
    }
    Ok(())
}

fn tri_metrics(
    ctx: &FaceBoundCtx<'_>,
    tri: [SamplePt; 3],
) -> Result<(f64, f64, bool, f64), Unmeasured> {
    let dmax = tri[0].d.max(tri[1].d).max(tri[2].d);
    // The distance to a surface is 1-Lipschitz: no point of the triangle is
    // farther from a corner than its longest side, so `dmax + side` bounds
    // it too. It shrinks with each split where the parametric bound cannot
    // (a sliver at a pole spans the whole u range in parameters, #917).
    let side = [(0, 1), (1, 2), (2, 0)]
        .map(|(a, b)| norm(sub(tri[a].p, tri[b].p)))
        .into_iter()
        .fold(0.0_f64, f64::max);
    match ctx {
        FaceBoundCtx::Analytic { surf, face } => {
            let b = analytic_tri_bound(surf, tri.map(|v| v.p), tri.map(|v| v.d))
                .ok_or(Unmeasured::NoPoint { face: *face, uv: tri[0].q })?
                .min(dmax + side);
            Ok((b, (b - dmax).max(0.0), !analytic_is_exact(surf), dmax))
        }
        FaceBoundCtx::Parametric { s, dom, face, .. } => {
            let eps = parametric_eps(s, dom, tri.map(|v| v.q))
                .ok_or(Unmeasured::NoPoint { face: *face, uv: tri[0].q })?
                .min(side);
            Ok((dmax + eps, eps, true, dmax))
        }
    }
}

fn subtri_bound(
    ctx: &FaceBoundCtx<'_>,
    mut tri: [SamplePt; 3],
    depth: u8,
    running_gate: &mut f64,
    n: &mut usize,
    sweep: &Sweep<'_>,
) -> Result<f64, Unmeasured> {
    let (mut bound, mut eps, can_refine, mut dmax) = tri_metrics(ctx, tri)?;
    if bound > *running_gate && tri.iter().any(|v| !v.exact) {
        ensure_projected(ctx, &mut tri)?;
        (bound, eps, _, dmax) = tri_metrics(ctx, tri)?;
    }
    let cap = if sweep.tol_mm.is_some() { MAX_ADAPTIVE_DEPTH } else { MAX_REFINE_DEPTH };
    let refine = bound.is_finite()
        && depth < cap
        && sweep.budget.load(Ordering::Relaxed) >= 3
        && can_refine
        && bound > *running_gate
        && match sweep.tol_mm {
            Some(tol) => dmax <= tol && bound > tol,
            None => eps > (0.15 * (*running_gate).max(dmax)).max(1e-4),
        };
    if !refine {
        *running_gate = running_gate.max(bound);
        return Ok(bound);
    }
    if sweep.stop.is_cancelled() {
        return Err(Unmeasured::Cancelled);
    }
    // Lost the reservation race at an exhausted budget: the triangle keeps
    // its unrefined bound, as a serial sweep past the cap keeps it.
    if !sweep.take_budget() {
        *running_gate = running_gate.max(bound);
        return Ok(bound);
    }
    let (m01, m12, m20) = (eval_mid(ctx, tri[0], tri[1], n)?, eval_mid(ctx, tri[1], tri[2], n)?, eval_mid(ctx, tri[2], tri[0], n)?);
    let mut worst = 0.0_f64;
    for ch in [[tri[0], m01, m20], [tri[1], m12, m01], [tri[2], m20, m12], [m01, m12, m20]] {
        worst = worst.max(subtri_bound(ctx, ch, depth + 1, running_gate, n, sweep)?);
    }
    Ok(worst)
}

/// Measures one planned face against its surface (see
/// [`crate::mesh_deviation::measure`]).
pub(crate) fn face(
    f: &FacePlan,
    s: &EvalSurface,
    analytic: Option<&brep::Surface>,
    sweep: &Sweep<'_>,
) -> Result<(f64, f64, f64, f64, usize, bool), Unmeasured> {
    let (dom, starts) = (uv::domain(s), uv::Starts::default());
    let mut nodes: Vec<(P3, [f64; 2], f64)> = Vec::with_capacity(f.uv.len());
    for (k, uv_raw) in f.uv.iter().enumerate() {
        let node = match (f.fixed.get(k), analytic) {
            (Some(q), Some(a)) => {
                let p = [q.x, q.y, q.z];
                let d = analytic_distance(a, p).ok_or(Unmeasured::NoPoint { face: f.face, uv: *uv_raw })?;
                (p, *uv_raw, d)
            }
            (Some(q), None) => {
                let p = [q.x, q.y, q.z];
                let (pq, pd) = project_sample(s, &dom, &starts, p, Some(*uv_raw))
                    .ok_or(Unmeasured::NoPoint { face: f.face, uv: *uv_raw })?;
                (p, pq, pd)
            }
            (None, _) => {
                let p = point(s, *uv_raw).ok_or(Unmeasured::NoPoint { face: f.face, uv: *uv_raw })?;
                let d = match analytic {
                    Some(a) => analytic_distance(a, p).ok_or(Unmeasured::NoPoint { face: f.face, uv: *uv_raw })?,
                    None => 0.0,
                };
                (p, *uv_raw, d)
            }
        };
        nodes.push(node);
    }
    let ctx = match analytic {
        Some(a) => FaceBoundCtx::Analytic { surf: a, face: f.face },
        None => FaceBoundCtx::Parametric { s, dom: &dom, starts: &starts, face: f.face },
    };
    let (mut pm, mut am, mut rm, mut n, mut running_gate) = (0.0_f64, 0.0_f64, 0.0_f64, 0usize, 0.0_f64);
    let mut stopped = false;
    let exact_analytic = analytic.is_some_and(analytic_is_exact);
    let zero_pt = SamplePt { p: [0.0; 3], q: [0.0; 2], d: 0.0, exact: true };
    for (ti, t) in f.triangles.iter().enumerate() {
        // The periodic checkpoint: the caller's time bound stays a hard
        // stop, and on a probe sweep the probe flag is a soft one - a face
        // that started before another face tripped the acceptance
        // expression stops here, within 256 triangles, so the parallel
        // probe's in-flight work is bounded by the checkpoint and not by
        // the face's whole length. A soft-stopped face's partial bounds
        // are certified (every completed sample is), and the caller judges
        // the exact expression on the partial figure (#4632).
        if ti & 0xff == 0 {
            if sweep.stop.is_cancelled() {
                return Err(Unmeasured::Cancelled);
            }
            if sweep.soft_stopped() {
                stopped = true;
                break;
            }
        }
        let get = |i: u32| Some((*nodes.get(i as usize)?, *f.uv.get(i as usize)?));
        let (Some(c0), Some(c1), Some(c2)) = (get(t[0]), get(t[1]), get(t[2])) else {
            return Err(Unmeasured::BadIndex { face: f.face });
        };
        let q0 = c0.0.1;
        let q1 = [uv::unwrap(c1.0.1[0], q0[0], dom.period[0]), uv::unwrap(c1.0.1[1], q0[1], dom.period[1])];
        let q2 = [uv::unwrap(c2.0.1[0], q0[0], dom.period[0]), uv::unwrap(c2.0.1[1], q0[1], dom.period[1])];
        // A corner at a pole takes its free parameter from the others
        // (#3034), so no hint inside the triangle crosses the surface.
        let settled = if analytic.is_none() { crate::mesh_pole::settle(s, dom.period, [q0, q1, q2]) } else { None };
        let ([q0, q1, q2], same_uv) = match settled {
            Some(q) => (q, false),
            None => ([q0, q1, q2], q0 == c0.1 && q1 == c1.1 && q2 == c2.1),
        };
        let mut grid = [[zero_pt; 5]; 5];
        for (i, row) in grid.iter_mut().enumerate().take(SAMPLE_DIVISIONS + 1) {
            for (j, cell) in row.iter_mut().enumerate().take(SAMPLE_DIVISIONS - i + 1) {
                let b = [i as f64 / 4.0, j as f64 / 4.0, (4 - i - j) as f64 / 4.0];
                let mix = |x: [f64; 3]| b[0] * x[0] + b[1] * x[1] + b[2] * x[2];
                let tp = [0, 1, 2].map(|k| mix([c0.0.0[k], c1.0.0[k], c2.0.0[k]]));
                let uv_raw = [0, 1].map(|k| mix([c0.1[k], c1.1[k], c2.1[k]]));
                let sp = point(s, uv_raw).ok_or(Unmeasured::NoPoint { face: f.face, uv: uv_raw })?;
                let d_par = norm(sub(sp, tp));
                pm = pm.max(d_par);
                *cell = match (analytic, (i, j)) {
                    (Some(a), _) => {
                        let d = analytic_distance(a, tp).ok_or(Unmeasured::NoPoint { face: f.face, uv: uv_raw })?;
                        am = am.max(d);
                        SamplePt { p: tp, q: [0.0; 2], d, exact: true }
                    }
                    (None, (4, 0)) => SamplePt { p: tp, q: q0, d: c0.0.2, exact: true },
                    (None, (0, 4)) => SamplePt { p: tp, q: q1, d: c1.0.2, exact: true },
                    (None, (0, 0)) => SamplePt { p: tp, q: q2, d: c2.0.2, exact: true },
                    (None, _) => {
                        let hint = [0, 1].map(|k| b[0] * q0[k] + b[1] * q1[k] + b[2] * q2[k]);
                        let d_hint = if same_uv { d_par } else { norm(sub(point(s, hint).ok_or(Unmeasured::NoPoint { face: f.face, uv: hint })?, tp)) };
                        SamplePt { p: tp, q: hint, d: d_hint, exact: d_hint == 0.0 }
                    }
                };
                n = n.saturating_add(1);
            }
        }
        if exact_analytic && let Some(a) = analytic {
            let cs = [grid[4][0], grid[0][4], grid[0][0]];
            let b = analytic_tri_bound(a, cs.map(|v| v.p), cs.map(|v| v.d))
                .ok_or(Unmeasured::NoPoint { face: f.face, uv: [0.0; 2] })?;
            am = am.max(b);
            running_gate = running_gate.max(b);
            if sweep.probe.is_some_and(|p| p.is_over(running_gate)) {
                stopped = true;
                break;
            }
            continue;
        }
        let mut acc = |tri| -> Result<(), Unmeasured> {
            let b = subtri_bound(&ctx, tri, 0, &mut running_gate, &mut n, sweep)?;
            if analytic.is_some() { am = am.max(b); } else { rm = rm.max(b); }
            Ok(())
        };
        for i in 0..SAMPLE_DIVISIONS {
            for j in 0..(SAMPLE_DIVISIONS - i) {
                acc([grid[i][j], grid[i + 1][j], grid[i][j + 1]])?;
                if i + j + 2 <= SAMPLE_DIVISIONS {
                    acc([grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]])?;
                }
            }
        }
        if sweep.probe.is_some_and(|p| p.is_over(running_gate)) {
            stopped = true;
            break;
        }
    }
    Ok((pm, am, rm, if analytic.is_some() { am } else { rm }, n, stopped))
}
