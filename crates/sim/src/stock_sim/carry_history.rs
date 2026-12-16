//! Retained swept solids for side-on stock carry (#1805).
//! Provenance: interval subtraction and the existing field sweep distance laws.

use std::sync::{Arc, OnceLock};

use super::carry_exact::{Frame, box_span};
use super::carry_profile::Profile;
use super::cut::SimOp;
use super::dexel::Dexel;
use super::field_arc::arc_sweeps;
use super::field_cut::{SdfTool, chord_sweep, chords};
use super::field_solid::tool_kind;
use super::field_sweep::Sweep;
use crate::cl::MoveKind;
use crate::fixture_mesh::FixtureMesh;
use crate::geometry::Point3;

/// One exact ray's refusal past its budget: the side-on carry falls back
/// to the column hull on it, as on [`super::carry_exact::READ_BUDGET`].
pub(super) const RAY_SPENT: &str = "exact side-on carry exhausted its ray budget";

pub(super) type Span = (f64, f64);
const RAY_EPS: f64 = 0.0001;
const RAY_BUDGET: usize = 100_000;
const MESH_RAY_BUDGET: u64 = 1_000_000;

#[cfg(test)]
#[path = "carry_history_tests.rs"]
mod tests;

#[derive(Clone)]
pub(super) enum Shape {
    Sweep(Arc<Sweep>),
    Cone(f64),
}

#[derive(Clone)]
pub(super) struct Cut {
    pub(super) frame: Frame,
    pub(super) shape: Shape,
    pub(super) profile: Arc<Profile>,
}

impl std::fmt::Debug for Cut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cut").field("frame", &self.frame).finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub(super) struct Clip {
    pub(super) frame: Frame,
    pub(super) grid: Dexel,
}

#[derive(Clone, Debug, Default)]
struct Projection {
    rays: OnceLock<Arc<(Vec<usize>, Vec<[f64; 4]>)>>,
    bounds: OnceLock<Arc<[(Point3, Point3)]>>,
    // The readers' look-ahead: which cuts can touch a column or a box,
    // found once per history instead of testing every cut per query.
    ray_index: OnceLock<Arc<CutIndex>>,
    bound_index: OnceLock<Arc<CutIndex>>,
    // Each cut's reach along the reader's Z ([`Cut::z_reach`]).
    z_reach: OnceLock<Arc<[[f64; 2]]>>,
}

/// The off-lattice readers' broad phase (#1580's verifier rays and
/// region classification): each cut's plan box `[x0, x1, y0, y1]` is
/// listed in the cells of a uniform grid along X that it spans, and
/// again along Y. A box open on a side (a cut's reach is open along its
/// own tool axis, which a side-on turn lays in the plan) spans that
/// whole axis. A query takes the cuts listed for its own cells on the
/// axis that lists fewer, so a cut far from the column is never tested -
/// the same look-ahead the lattice build's tiles give it. Exact, never a
/// filter of its own: a cut whose box meets the query box shares a cell
/// with it on BOTH axes (the cell of any common point, through a
/// monotone clamp), the caller still applies its own box test to each
/// candidate, and candidates come back in cut order, so every reading is
/// the full scan's, cut for cut.
#[derive(Debug)]
pub(super) struct CutIndex {
    axes: [Axis; 2],
    /// Cuts whose box cannot be read (NaN or inverted): candidates everywhere.
    open: Vec<usize>,
    total: usize,
}

#[derive(Debug, Default)]
struct Axis {
    origin: f64,
    pitch: f64,
    cells: Vec<Vec<usize>>,
}

impl Axis {
    /// Cells at most on one axis.
    const MAX_CELLS: usize = 4096;

    fn new(spans: &[Option<(f64, f64)>]) -> Self {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(a, b) in spans.iter().flatten() {
            for v in [a, b] {
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if !(lo <= hi) {
            (lo, hi) = (0.0, 0.0);
        }
        let n = spans.len().clamp(1, Self::MAX_CELLS);
        let pitch = ((hi - lo) / n as f64).max(1e-9);
        let mut axis = Self { origin: lo, pitch, cells: vec![Vec::new(); n] };
        for (i, span) in spans.iter().enumerate() {
            if let Some((a, b)) = *span {
                let (c0, c1) = (axis.at(a), axis.at(b));
                for cell in &mut axis.cells[c0..=c1] {
                    cell.push(i);
                }
            }
        }
        axis
    }

    fn at(&self, v: f64) -> usize {
        ((v - self.origin) / self.pitch).floor().clamp(0.0, (self.cells.len() - 1) as f64) as usize
    }

    fn listed(&self, a: f64, b: f64) -> usize {
        self.cells[self.at(a)..=self.at(b)].iter().map(Vec::len).sum()
    }
}

impl CutIndex {
    pub(super) fn new(boxes: &[[f64; 4]]) -> Self {
        let readable = |b: &[f64; 4]| !b.iter().any(|v| v.is_nan()) && b[0] <= b[1] && b[2] <= b[3];
        let open = (0..boxes.len()).filter(|&i| !readable(&boxes[i])).collect();
        let along = |i: usize| -> Vec<Option<(f64, f64)>> {
            boxes.iter().map(|b| readable(b).then_some((b[2 * i], b[2 * i + 1]))).collect()
        };
        Self { axes: [Axis::new(&along(0)), Axis::new(&along(1))], open, total: boxes.len() }
    }

    /// Every cut whose box may meet `[x0, x1] x [y0, y1]`, in cut order,
    /// each once. An unreadable query box returns every cut.
    pub(super) fn among(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<usize> {
        if [x0, x1, y0, y1].iter().any(|v| v.is_nan()) || x0 > x1 || y0 > y1 {
            return (0..self.total).collect();
        }
        let q = [(x0, x1), (y0, y1)];
        let pick = usize::from(self.axes[1].listed(y0, y1) < self.axes[0].listed(x0, x1));
        let axis = &self.axes[pick];
        let mut out = self.open.clone();
        for cell in &axis.cells[axis.at(q[pick].0)..=axis.at(q[pick].1)] {
            out.extend_from_slice(cell);
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[derive(Clone, Debug)]
pub(super) struct History {
    projection: Projection,
    pub(super) frame: Frame,
    pub(super) lo: Point3,
    pub(super) hi: Point3,
    pub(super) cylinder: Option<(f64, f64, f64)>,
    pub(super) mesh: Option<Arc<FixtureMesh>>,
    pub(super) cell: f64,
    pub(super) cuts: Vec<Cut>,
    pub(super) clips: Vec<Clip>,
    pub(super) active: bool,
    // Side turn exceeded the whole-lattice budget. The conservative grid
    // remains available, but a fixture must still read exact local rays.
    pub(super) side_hull: bool,
    pub(super) entry: Option<Arc<History>>,
}

impl History {
    pub(super) fn block(x0: f64, y0: f64, x1: f64, y1: f64, top: f64, cell: f64) -> Self {
        Self {
            frame: Frame::IDENTITY,
            lo: Point3::new(x0, y0, f64::NEG_INFINITY),
            hi: Point3::new(x1, y1, top),
            cylinder: None,
            mesh: None,
            cell,
            projection: Projection::default(),
            cuts: Vec::new(),
            clips: Vec::new(),
            active: false,
            side_hull: false,
            entry: None,
        }
    }

    pub(super) fn with_mesh(lo: Point3, hi: Point3, cell: f64, mesh: Arc<FixtureMesh>) -> Self {
        Self {
            frame: Frame::IDENTITY,
            lo,
            hi,
            cylinder: None,
            mesh: Some(mesh),
            cell,
            projection: Projection::default(),
            cuts: Vec::new(),
            clips: Vec::new(),
            active: false,
            side_hull: false,
            entry: None,
        }
    }

    pub(super) fn add_ops(&mut self, ops: &[SimOp]) -> Result<(), String> {
        self.invalidate_projection();
        let top = if self.lo.z.is_finite() { self.bounds().1.z } else { self.hi.z };
        let chord_tol = (self.cell * 0.25).max(1e-9);
        for op in ops {
            let bottom = op.moves.iter().map(|m| m.from.z.min(m.to.z)).fold(top, f64::min);
            let flank = (top - bottom).max(0.0) + 2.0 * op.radius + 1.0;
            if !flank.is_finite() {
                return Err("exact side-on carry tool span is not finite".into());
            }
            let tool = match (op.cone, op.corner) {
                (Some(cot), _) => SdfTool::Taper { r: op.radius, cot },
                (None, Some(corner)) => SdfTool::BullNose { r: op.radius, corner, flank },
                (None, None) if op.ball => SdfTool::Shanked { r: op.radius, shank: flank },
                _ => SdfTool::Flat { r: op.radius, flank },
            };
            let kind = tool_kind(&tool).map_err(|e| e.to_string())?;
            for m in op.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
                let length = (m.to.x - m.from.x).hypot(m.to.y - m.from.y).hypot(m.to.z - m.from.z);
                if !(op.radius * op.radius).is_finite() || !(length * length).is_finite() {
                    return Err("exact side-on carry tool coordinates exceed finite geometric arithmetic".into());
                }
                let profile = Arc::new(Profile::new(op, *m, chord_tol));
                if let Some(cot) = op.cone {
                    self.cuts.push(Cut { frame: Frame::IDENTITY, shape: Shape::Cone(cot), profile });
                    continue;
                }
                let pieces = match m.arc {
                    Some(arc) if arc.plane.is_xy() => arc_sweeps(m, arc, &kind, chord_tol),
                    _ => None,
                };
                let pieces = match pieces {
                    Some(p) => p,
                    None => chords(m, chord_tol)
                        .into_iter()
                        .map(|(a, b)| chord_sweep(&kind, [0.0, 0.0, 1.0], a, b))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|e| e.to_string())?,
                };
                self.cuts.extend(pieces.into_iter().map(|s| Cut {
                    frame: Frame::IDENTITY,
                    shape: Shape::Sweep(Arc::new(s)),
                    profile: profile.clone(),
                }));
            }
        }
        Ok(())
    }

    pub(super) fn clip(&mut self, grid: &Dexel) {
        let mut grid = grid.clone();
        grid.history = None;
        self.clips.push(Clip { frame: Frame::IDENTITY, grid });
    }

    // The retained history is immutable between a turn and an append.
    // Clip grids are read separately, never folded into a projection.
    pub(super) fn invalidate_projection(&mut self) {
        self.projection = Projection::default();
    }

    pub(super) fn region_bounds(&self) -> &[(Point3, Point3)] {
        self.projection.bounds.get_or_init(|| {
            self.cuts.iter().map(super::carry_boundary_prune::cut_current_bounds).collect()
        })
    }

    /// The cuts whose current bounds may meet the plan box, in cut order
    /// ([`CutIndex::among`] over [`Self::region_bounds`]).
    pub(super) fn region_candidates(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<usize> {
        self.projection
            .bound_index
            .get_or_init(|| {
                let boxes: Vec<[f64; 4]> = self.region_bounds().iter().map(|(lo, hi)| [lo.x, hi.x, lo.y, hi.y]).collect();
                Arc::new(CutIndex::new(&boxes))
            })
            .among(x0, x1, y0, y1)
    }

    /// Reuse the exact side lattice's inclusive reach and ordered
    /// subtraction, also for the verifier's off-lattice stencil rays.
    /// Only the cuts the reach index lists for the column are read.
    pub(super) fn local_spans(&self, x: f64, y: f64) -> Result<Vec<Span>, String> {
        if self.cuts.is_empty() { return self.spans(x, y); }
        let (_, reach) = self.projection.rays.get_or_init(|| {
            Arc::new(((0..self.cuts.len()).collect(), self.cuts.iter().map(Cut::reach).collect()))
        }).as_ref();
        let ids = self.projection.ray_index.get_or_init(|| Arc::new(CutIndex::new(reach))).among(x, x, y, y);
        self.spans_among(x, y, Some((&ids, reach)), None)
    }

    /// [`Self::local_spans`] inside the reader's Z window `w` only: the
    /// column's material clipped to `w`, read from that window alone
    /// (a reader that asks only about a fixture's height). A cut whose
    /// reach along Z misses the window is not read: it removes nothing
    /// from it. The spans are the window's own bisection, so an edge may
    /// sit up to the ray step from the whole column's.
    pub(super) fn local_spans_within(&self, x: f64, y: f64, w: (f64, f64)) -> Result<Vec<Span>, String> {
        if self.cuts.is_empty() {
            return Ok(clipped(self.spans(x, y)?, w));
        }
        let (_, reach) = self.projection.rays.get_or_init(|| {
            Arc::new(((0..self.cuts.len()).collect(), self.cuts.iter().map(Cut::reach).collect()))
        }).as_ref();
        let ids = self.projection.ray_index.get_or_init(|| Arc::new(CutIndex::new(reach))).among(x, x, y, y);
        let z = self.projection.z_reach.get_or_init(|| self.cuts.iter().map(Cut::z_reach).collect());
        self.spans_among(x, y, Some((&ids, reach)), Some((w, z)))
    }

    pub(super) fn spans(&self, x: f64, y: f64) -> Result<Vec<Span>, String> {
        self.spans_among(x, y, None, None)
    }

    /// `spans` over `among` only: cut indices in their order, with every
    /// cut's reach ([`Cut::reach`]). A cut whose reach misses the column
    /// is skipped: it removes nothing from it.
    pub(super) fn spans_among(
        &self,
        x: f64,
        y: f64,
        among: Option<(&[usize], &[[f64; 4]])>,
        window: Option<((f64, f64), &[[f64; 2]])>,
    ) -> Result<Vec<Span>, String> {
        let Some((mut lo, mut hi)) = box_span(self.frame, self.lo, self.hi, x, y) else {
            return Ok(Vec::new());
        };
        if let Some(((w0, w1), _)) = window {
            lo = lo.max(w0);
            hi = hi.min(w1);
            if !(lo < hi) {
                return Ok(Vec::new());
            }
        }
        if !(lo.is_finite() && hi.is_finite()) {
            return Err("exact side-on carry cannot read an unbounded stock ray".into());
        }
        if let Some((cx, cy, r)) = self.cylinder {
            let Some((cl, ch)) = cylinder_span(self.frame, cx, cy, r, x, y) else {
                return Ok(Vec::new());
            };
            lo = lo.max(cl);
            hi = hi.min(ch);
            if lo > hi {
                return Ok(Vec::new());
            }
        }
        let mut spans = if let Some(mesh) = &self.mesh {
            let (a, d) = self.frame.ray(x, y);
            let mut mesh_budget = MESH_RAY_BUDGET;
            let raw = mesh
                .steel_on_axis_line(a, d, &mut mesh_budget)
                .ok_or_else(|| "exact side-on carry exhausted its stock mesh ray budget".to_owned())?;
            intersect_with_span(&raw, (lo, hi))
        } else {
            vec![(lo, hi)]
        };
        let mut budget = RAY_BUDGET;
        let mut step = |cut: &Cut, spans: Vec<Span>| -> Result<Vec<Span>, String> {
            if budget == 0 {
                return Err(RAY_SPENT.into());
            }
            budget -= 1;
            let mut kept = Vec::new();
            for span in spans {
                cut.keep(x, y, span, &mut budget, &mut kept)?;
            }
            Ok(joined(kept))
        };
        match among {
            None => {
                for cut in &self.cuts {
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    spans = step(cut, spans)?;
                }
            }
            Some((ids, reach)) => {
                for &i in ids {
                    let b = reach[i];
                    if x < b[0] || x > b[1] || y < b[2] || y > b[3] {
                        continue;
                    }
                    if let Some(((w0, w1), z)) = window
                        && (z[i][1] < w0 || z[i][0] > w1)
                    {
                        continue;
                    }
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    spans = step(&self.cuts[i], spans)?;
                }
            }
        }
        for clip in &self.clips {
            let (p, direction) = clip.frame.ray(x, y);
            let cells = |v: f64, o: f64, n: usize, d: f64| {
                if d != 0.0 {
                    return 0..n;
                }
                let i = ((v - o) / clip.grid.cell).floor();
                if i >= 0.0 && i < n as f64 { i as usize..i as usize + 1 } else { 0..0 }
            };
            let xs = cells(p.x, clip.grid.x0, clip.grid.nx, direction[0]);
            let ys = cells(p.y, clip.grid.y0, clip.grid.ny, direction[1]);
            for iy in ys {
                for ix in xs.clone() {
                    if spans.is_empty() {
                        return Ok(spans);
                    }
                    if budget == 0 {
                        return Err(RAY_SPENT.into());
                    }
                    budget -= 1;
                    let top = clip.grid.top_at(ix + iy * clip.grid.nx);
                    if !top.is_finite() {
                        continue;
                    }
                    let (a, b) = (clip.grid.x0 + ix as f64 * clip.grid.cell, clip.grid.y0 + iy as f64 * clip.grid.cell);
                    let low = Point3::new(a, b, top);
                    let high = Point3::new(a + clip.grid.cell, b + clip.grid.cell, f64::INFINITY);
                    if let Some(remove) = box_span(clip.frame, low, high, x, y) {
                        spans = minus(spans, remove);
                    }
                }
            }
        }
        Ok(spans)
    }
}

/// Padding on a cut's reach, mm: a column on the box's edge is read.
const REACH_PAD: f64 = 1e-6;

impl Cut {
    /// The reader's columns this cut can reach, as `[x0, x1, y0, y1]`,
    /// never smaller than the cut: its move's box (an arc's whole circle
    /// in its plane, the helix's travel along the normal), widened by the
    /// tool's radius and lowered by it (a ball rides its centre path),
    /// open up its own tool axis (the tool reaches past the stock top:
    /// `Profile::floor` takes the whole column above the floor), through
    /// the cut's signed permutation. Unbounded where it cannot be read.
    pub(super) fn reach(&self) -> [f64; 4] {
        const OPEN: [f64; 4] = [f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY];
        let (lo, hi) = self.local_reach(REACH_PAD);
        let mut out = OPEN;
        for i in 0..2 {
            let row = self.frame.q[i];
            let mut axes = (0..3).filter(|&j| row[j] != 0.0);
            let (Some(j), None) = (axes.next(), axes.next()) else {
                return OPEN;
            };
            let t = if i == 0 { self.frame.t.x } else { self.frame.t.y };
            let (l, h) = if row[j] > 0.0 { (row[j] * lo[j], row[j] * hi[j]) } else { (row[j] * hi[j], row[j] * lo[j]) };
            out[2 * i] = l + t;
            out[2 * i + 1] = h + t;
        }
        if out.iter().any(|v| v.is_nan()) {
            return OPEN;
        }
        out
    }

    /// The reach in the cut's own frame: its motion's box (an arc's
    /// whole circle box), widened by the tool's radius plus `pad` and
    /// lowered by it, open up its own tool axis.
    fn local_reach(&self, pad: f64) -> ([f64; 3], [f64; 3]) {
        let m = &self.profile.motion;
        let (a, b) = (m.from, m.to);
        let mut lo = [a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)];
        let mut hi = [a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)];
        if let Some(arc) = m.arc {
            let (cu, cv) = arc.plane.center_uv(arc.center);
            let ((au, av, aw), (bu, bv, bw)) = (arc.plane.uvw(a), arc.plane.uvw(b));
            let rad = (au - cu).hypot(av - cv).max((bu - cu).hypot(bv - cv));
            let (p, q) = (arc.plane.point(cu - rad, cv - rad, aw.min(bw)), arc.plane.point(cu + rad, cv + rad, aw.max(bw)));
            for (i, (l, h)) in [(p.x, q.x), (p.y, q.y), (p.z, q.z)].into_iter().enumerate() {
                lo[i] = lo[i].min(l);
                hi[i] = hi[i].max(h);
            }
        }
        let r = self.profile.radius.max(0.0) + pad;
        ([lo[0] - r, lo[1] - r, lo[2] - r], [hi[0] + r, hi[1] + r, f64::INFINITY])
    }

    /// The reach along the reader's Z: the local reach through the
    /// cut's signed permutation. Unbounded where it cannot be read.
    pub(super) fn z_reach(&self) -> [f64; 2] {
        const OPEN: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];
        let (lo, hi) = self.local_reach(REACH_PAD);
        let row = self.frame.q[2];
        let mut axes = (0..3).filter(|&j| row[j] != 0.0);
        let (Some(j), None) = (axes.next(), axes.next()) else {
            return OPEN;
        };
        let (l, h) = if row[j] > 0.0 { (row[j] * lo[j], row[j] * hi[j]) } else { (row[j] * hi[j], row[j] * lo[j]) };
        let out = [l + self.frame.t.z, h + self.frame.t.z];
        if out.iter().any(|v| v.is_nan()) { OPEN } else { out }
    }

    /// The bisection's look-ahead (a controller reading blocks ahead):
    /// the ray `(x, y)` in this cut's frame, with the reach box padded
    /// by the shape's distance residual and one ray step. A ray piece
    /// that misses the box is outside every pose of the tool, so the
    /// bisection could only keep it, in pieces `joined` makes whole
    /// again: it is kept whole without a distance read. `None` when
    /// the box cannot be read (the bisection reads every piece).
    fn ahead(&self, x: f64, y: f64) -> Option<Ahead> {
        let residual = match &self.shape {
            Shape::Sweep(s) => s.residual(),
            Shape::Cone(_) => 0.0,
        };
        let (lo, hi) = self.local_reach(REACH_PAD + RAY_EPS + residual.max(0.0));
        let o = self.frame.back(Point3::new(x, y, 0.0));
        let e = self.frame.back(Point3::new(x, y, 1.0));
        let (o, d) = ([o.x, o.y, o.z], [e.x - o.x, e.y - o.y, e.z - o.z]);
        let readable = lo.iter().chain(&o).chain(&d).all(|v| v.is_finite()) && hi[..2].iter().all(|v| v.is_finite());
        readable.then_some(Ahead { o, d, lo, hi })
    }

    fn distance(&self, p: Point3) -> (f64, f64) {
        match &self.shape {
            Shape::Sweep(s) => (s.dist([0.0, 0.0, 1.0], p), s.residual()),
            Shape::Cone(cot) => self.profile.cone_distance(p, *cot),
        }
    }

    /// Only an interval proven wholly inside the swept tool is removed.
    /// Ambiguous surface intervals remain material, including sub-cell skins.
    fn keep(&self, x: f64, y: f64, span: Span, budget: &mut usize, out: &mut Vec<Span>) -> Result<(), String> {
        let (p, direction) = self.frame.ray(x, y);
        if direction[2] != 0.0 {
            let floor = self.profile.floor(p.x, p.y);
            if floor == f64::INFINITY {
                out.push(span);
                return Ok(());
            }
            if !floor.is_finite() {
                return Err("exact side-on carry read a non-finite tool floor".into());
            }
            let z = self.frame.apply(Point3::new(p.x, p.y, floor)).z;
            let kept = if direction[2] > 0.0 { (span.0, span.1.min(z)) } else { (span.0.max(z), span.1) };
            if kept.0 <= kept.1 {
                out.push(kept);
            }
            return Ok(());
        }
        if self.profile.straight_flat() {
            match self.profile.flat_span(p, direction) {
                Some(removed) => out.extend(minus(vec![span], removed)),
                None => out.push(span),
            }
            return Ok(());
        }
        // A level flat arc piece read side-on: its exact chord. Bisection
        // cannot settle a ray running in the piece's floor plane (every
        // point of it is the same hair outside) before its budget is spent.
        if let Shape::Sweep(s) = &self.shape
            && let Sweep::Arc(piece) = s.as_ref()
            && let Some(section) = piece.level_flat()
        {
            let mut kept = vec![span];
            for cut in section.chord(p, direction) {
                kept = minus(kept, cut);
            }
            out.extend(kept);
            return Ok(());
        }
        let ahead = if no_ahead() { None } else { self.ahead(x, y) };
        let mut pending = vec![span];
        while let Some((lo, hi)) = pending.pop() {
            if ahead.as_ref().is_some_and(|a| a.misses(lo, hi)) {
                out.push((lo, hi));
                continue;
            }
            if *budget == 0 {
                return Err(RAY_SPENT.into());
            }
            *budget -= 1;
            let mid = lo + (hi - lo) * 0.5;
            let half = (hi - lo) * 0.5;
            let p = self.frame.back(Point3::new(x, y, mid));
            let (d, residual) = self.distance(p);
            if !d.is_finite() {
                return Err("exact side-on carry read a non-finite tool distance".into());
            }
            let convex = match &self.shape {
                Shape::Sweep(s) => !matches!(s.as_ref(), Sweep::Arc(_) | Sweep::Lathe(_)),
                Shape::Cone(_) => self.profile.motion.arc.is_none(),
            };
            if convex {
                let a = self.distance(self.frame.back(Point3::new(x, y, lo))).0;
                let b = self.distance(self.frame.back(Point3::new(x, y, hi))).0;
                // A convex swept solid contains the whole segment between
                // two proven-inside endpoints, including a stock-edge tie.
                if a <= 0.0 && b <= 0.0 {
                    continue;
                }
            }
            if d + half < -1e-9 {
                continue;
            }
            if d - residual > half || hi - lo <= RAY_EPS || mid == lo || mid == hi {
                out.push((lo, hi));
                continue;
            }
            // Look ahead, as a controller does: the same read that judges
            // the whole interval proves the ball round `mid` - out of the
            // tool by `d - residual`, in it by `-d` (the two laws above,
            // read at the ball's own radius). That piece is settled now;
            // only the two ends left still straddle the tool's surface.
            let (left, right) = if no_trim() {
                (mid, mid)
            } else if d - residual > 0.0 {
                let r = d - residual;
                out.push((mid - r, mid + r));
                (mid - r, mid + r)
            } else if -d - 1e-9 > 0.0 {
                let r = -d - 1e-9;
                (mid - r, mid + r)
            } else {
                (mid, mid)
            };
            if right < hi {
                pending.push((right, hi));
            }
            if lo < left {
                pending.push((lo, left));
            }
        }
        Ok(())
    }
}

fn cylinder_span(frame: Frame, cx: f64, cy: f64, r: f64, x: f64, y: f64) -> Option<Span> {
    let (a, d) = frame.ray(x, y);
    if d[2] != 0.0 {
        return ((a.x - cx).hypot(a.y - cy) <= r).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let (perp, axis_a, axis_d) = if d[0] != 0.0 {
        (a.y - cy, a.x - cx, d[0])
    } else {
        (a.x - cx, a.y - cy, d[1])
    };
    let rest = r * r - perp * perp;
    if rest < 0.0 {
        return None;
    }
    let half = rest.sqrt();
    let (u, v) = ((-half - axis_a) / axis_d, (half - axis_a) / axis_d);
    Some((u.min(v), u.max(v)))
}

fn intersect_with_span(spans: &[Span], bound: Span) -> Vec<Span> {
    spans
        .iter()
        .filter_map(|&(a, b)| {
            let (lo, hi) = (a.max(bound.0), b.min(bound.1));
            (lo < hi).then_some((lo, hi))
        })
        .collect()
}

#[cfg(test)]
std::thread_local! {
    /// Tests read the bisection without its look-ahead, to compare.
    pub(super) static NO_AHEAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn no_ahead() -> bool {
    NO_AHEAD.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn no_ahead() -> bool {
    false
}

#[cfg(test)]
std::thread_local! {
    /// Tests read the bisection without its ball trim, to compare.
    pub(super) static NO_TRIM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Distance reads the bisection took, for tests.
    pub(super) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn no_trim() -> bool {
    READS.with(|r| r.set(r.get() + 1));
    NO_TRIM.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn no_trim() -> bool {
    false
}

/// One ray in a cut's own frame, `o + t d`, and the cut's padded reach.
struct Ahead {
    o: [f64; 3],
    d: [f64; 3],
    lo: [f64; 3],
    hi: [f64; 3],
}

impl Ahead {
    /// Whether the ray piece `lo..=hi` stays out of the reach box (slab test).
    fn misses(&self, lo: f64, hi: f64) -> bool {
        let (mut t0, mut t1) = (lo, hi);
        for j in 0..3 {
            if self.d[j] == 0.0 {
                if self.o[j] < self.lo[j] || self.o[j] > self.hi[j] {
                    return true;
                }
                continue;
            }
            let (a, b) = ((self.lo[j] - self.o[j]) / self.d[j], (self.hi[j] - self.o[j]) / self.d[j]);
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            t0 = t0.max(a);
            t1 = t1.min(b);
            if t0 > t1 {
                return true;
            }
        }
        false
    }
}

/// `spans` inside the window `w`.
#[must_use]
pub fn clipped(spans: Vec<Span>, w: (f64, f64)) -> Vec<Span> {
    spans
        .into_iter()
        .filter_map(|(lo, hi)| {
            let s = (lo.max(w.0), hi.min(w.1));
            (s.0 < s.1).then_some(s)
        })
        .collect()
}

pub(super) fn joined(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        if let Some(last) = out.last_mut()
            && span.0 <= last.1
        {
            last.1 = last.1.max(span.1);
        } else {
            out.push(span);
        }
    }
    out
}

fn minus(spans: Vec<Span>, remove: Span) -> Vec<Span> {
    let mut out = Vec::new();
    for (lo, hi) in spans {
        if remove.1 <= lo || remove.0 >= hi {
            out.push((lo, hi));
            continue;
        }
        if remove.0 > lo {
            out.push((lo, remove.0));
        }
        if remove.1 < hi {
            out.push((remove.1, hi));
        }
    }
    out
}
