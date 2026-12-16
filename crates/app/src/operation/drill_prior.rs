//! The program ahead of one operation, cut at most once and only when a
//! law asks (issue #89, after #96's review): the drilling laws (reach,
//! R plane, holder) and verify's vertical-rapid law both read the grid
//! the setup's earlier operations leave standing, and both ask only
//! when the raw stock would refuse - a clean job never simulates.
//!
//! A lathe's axial drill reads the grid revolved ([`revolved_surface`]):
//! the spindle turns the work under every turning pass, so a column cut
//! anywhere on a ring about the axis is cut all the way round it.
//!
//! Provenance: our own design notes (lazy evaluation of the re-machining
//! rest grid; a body of revolution's surface as a function of radius);
//! no vendor material consulted.

use crate::geo2d::Point2;
use crate::rest::PriorPlan;
use crate::stock_sim::{Columns, Dexel};

#[cfg(test)]
mod stock_chain_tests;

/// Whether an operation's verdict reads the program ahead, so its stamp
/// must digest it (issue #109): Pocket3D's rest and the Drill laws, and
/// every unposed op - verify's prior acquittal and the turned family's
/// pilot and facing credits are read exactly when no 3+2 frame stands
/// (`job::collect_job`'s `verify_prior`). A posed op reads none of it.
pub(crate) fn reads_prior(params: &super::OpParams) -> bool {
    matches!(params.kind(), super::OpType::Pocket3D | super::OpType::Drill) || params.tilt().is_none()
}

/// The plan, simulated on first [`PriorCell::get`] (and, for the
/// traverse law, on first [`PriorCell::sure`]). A plan that cannot be
/// cut (a posed predecessor the column grid refuses) is logged and read
/// as unknown - the raw stock, never air.
pub struct PriorCell {
    plan: Option<PriorPlan>,
    yaw: Option<(Point2, f64)>,
    centre: Grid,
    sure: Grid,
}

/// One grid of the plan, cut once, and its yawed copy.
#[derive(Default)]
struct Grid {
    cut: bool,
    dex: Option<Dexel>,
    rot: Option<Dexel>,
}

impl Grid {
    fn read(
        &mut self,
        plan: Option<&PriorPlan>,
        yaw: Option<(Point2, f64)>,
        cut: fn(&PriorPlan) -> Result<Dexel, String>,
    ) -> Option<&Dexel> {
        if !self.cut {
            self.cut = true;
            match plan.map(cut) {
                Some(Ok(d)) => self.dex = Some(d),
                Some(Err(e)) => tracing::warn!("the program ahead could not be cut, the raw stock stands: {e}"),
                None => {}
            }
        }
        if let Some((origin, angle_rad)) = yaw {
            if self.rot.is_none()
                && let Some(d) = &self.dex
            {
                match d.rotated_z_conservative(origin, angle_rad) {
                    Ok(r) => self.rot = Some(r),
                    Err(e) => tracing::warn!("the rotated prior stock could not be built, the raw stock stands: {e}"),
                }
            }
            return self.rot.as_ref();
        }
        self.dex.as_ref()
    }
}

impl PriorCell {
    pub(super) fn new(plan: Option<PriorPlan>) -> Self {
        Self { plan, yaw: None, centre: Grid::default(), sure: Grid::default() }
    }

    pub(super) fn set_yaw(&mut self, origin: [f64; 2], angle_rad: f64) {
        self.yaw = Some((Point2::new(origin[0], origin[1]), angle_rad));
        self.centre.rot = None;
        self.sure.rot = None;
    }

    pub(super) fn clear_yaw(&mut self) {
        self.yaw = None;
        self.centre.rot = None;
        self.sure.rot = None;
    }

    /// The grid the program ahead leaves standing, or `None` when
    /// nothing ahead has cut, or what it cut cannot be read.
    pub(super) fn get(&mut self) -> Option<&Dexel> {
        self.centre.read(self.plan.as_ref(), self.yaw, PriorPlan::simulate)
    }

    /// A complete face cut in the current frame. No credit across a yaw.
    pub(super) fn faced_approach(&self) -> Option<Dexel> {
        if self.yaw.is_some() {
            return None;
        }
        self.plan.as_ref()?.faced_approach()
    }

    /// #6224: the grid the program ahead SURELY cut, each column an upper
    /// bound of its whole cell ([`PriorPlan::simulate_sure`]); `None`
    /// when nothing ahead has cut, or no sure grid can be read.
    pub(super) fn sure(&mut self) -> Option<&Dexel> {
        self.sure.read(self.plan.as_ref(), self.yaw, PriorPlan::simulate_sure)
    }

    pub(super) fn contour_covers(&self, m: &crate::cl::Move, radius: f64, limit: f64) -> bool {
        self.yaw.is_none() && self.plan.as_ref().is_some_and(|p| p.contour_covers(m, radius, limit))
    }

    pub(super) fn indexed_plunge_grid(&self) -> Option<Dexel> {
        if self.yaw.is_some() {
            return None;
        }
        self.plan.as_ref()?.indexed_plunge_grid()
    }

    /// A cell whose two grids are already cut - a test reads which of
    /// them a caller takes (#5837, #6260).
    #[cfg(test)]
    pub(super) fn of_grids(centre: Option<Dexel>, sure: Option<Dexel>) -> Self {
        let grid = |dex| Grid { cut: true, dex, rot: None };
        Self { plan: None, yaw: None, centre: grid(centre), sure: grid(sure) }
    }
}

/// The prior grid as one drill reads it: under the disk on a mill
/// ([`crate::verify::prior_surface`]), revolved about the axis for a
/// lathe's axial hole ([`revolved_surface`]).
#[derive(Clone, Copy)]
pub(super) struct PriorRead<'a> {
    pub dex: &'a Dexel,
    pub revolved: bool,
}

impl PriorRead<'_> {
    /// The disk is padded by half a cell's diagonal (review nit): a
    /// cell whose centre falls just outside `r` can still hold
    /// material inside it.
    pub(super) fn surface(&self, q: Point2, r: f64) -> Option<f64> {
        let r = r + self.dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2;
        let cols = Columns::of_grid(self.dex);
        if self.revolved { revolved_surface(&cols, q, r) } else { crate::verify::prior_surface(&cols, q, r) }
    }

    /// Like [`Self::surface`], but reads carried continuous spans when
    /// retained so an undercut air gap or cut-through overhang is seen as
    /// air (#5622).
    pub(super) fn material_top(&self, q: Point2, r: f64, z_slack: f64) -> Option<f64> {
        let r = r + self.dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2;
        let cols = Columns::of_grid(self.dex);
        if self.revolved { revolved_surface(&cols, q, r) } else { crate::verify::prior_material_top(&cols, q, r, z_slack) }
    }
}

/// The highest material the prior grid holds over the disk (`c`, `r`)
/// of a work turning about `c` (a lathe's axial hole, on the spindle):
/// at each radius sampled out to `r`, the LOWEST of four compass cells
/// on that ring (the spindle carried any cut all the way round; fewer
/// samples can only read higher), then the highest of those rings.
/// `None` when no ring is on the grid or a height is unreadable - an
/// unknown prior is the raw stock.
fn revolved_surface(dex: &Columns<'_>, c: Point2, r: f64) -> Option<f64> {
    if !(r.is_finite() && r >= 0.0 && dex.cell() > 0.0 && c.x.is_finite() && c.y.is_finite()) {
        return None;
    }
    let step = dex.cell() * 0.5;
    let n = (r / step).ceil();
    if !n.is_finite() || n > 1.0e5 {
        return None; // too many rings to read: unknown, never a clamped short read
    }
    let n = n as usize;
    let mut top: Option<f64> = None;
    for i in 0..=n {
        let rho = (i as f64 * step).min(r);
        let mut ring: Option<f64> = None;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            if let Some((ix, iy)) = dex.col(Point2::new(c.x + dx * rho, c.y + dy * rho)) {
                let z = dex.top_at(ix, iy);
                if z.is_nan() {
                    return None;
                }
                ring = Some(ring.map_or(z, |t| t.min(z)));
            }
        }
        if let Some(z) = ring {
            top = Some(top.map_or(z, |t| t.max(z)));
        }
    }
    top
}

/// #2443 review: the highest material over each hole's drill disk
/// (radius `r`), aligned with `holes`, for Auto's cycle choice
/// (`CycleParams::material_top`): the part and the raw stock first, then,
/// only where the raw stock stands above a mouth, the stock the program
/// ahead leaves (cutting the program ahead costs, so it is read only
/// then). NaN where nothing stands over a hole: the mouth alone.
pub(super) fn material_tops(
    holes: &[crate::drilling::Hole],
    part: &[crate::geometry::Triangle],
    stock: &[crate::geometry::Triangle],
    r: f64,
    prior: &mut PriorCell,
    revolved: bool,
) -> Vec<f64> {
    let read = |pr: Option<PriorRead<'_>>| -> Vec<f64> {
        holes
            .iter()
            .map(|h| {
                let pb = pr.as_ref().and_then(|p| p.surface(h.xy, r));
                super::drill_reach::top_over(part, stock, h.xy.x, h.xy.y, r, pb).unwrap_or(f64::NAN)
            })
            .collect()
    };
    let raw = read(None);
    if !raw.iter().zip(holes).any(|(t, h)| *t > h.entry_z + 1e-6) {
        return raw;
    }
    match prior.get() {
        Some(dex) => read(Some(PriorRead { dex, revolved })),
        None => raw,
    }
}
