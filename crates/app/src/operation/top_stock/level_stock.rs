//! #6555 (S2): one reader of the stock at the start of an operation for the 2D depth ladders - the carried top (#1559), the lowered top (#5641) and the level read with its named reason - in place of three generator macros; our own design notes, no vendor material consulted.

use super::super::drill_prior::PriorCell;
use super::super::{Loop, Point2, Region, Triangle};
#[cfg(test)]
#[path = "level_stock_tests.rs"]
mod tests;
#[path = "band_read.rs"]
mod band_read;
#[path = "air_pass.rs"]
mod air_pass;
#[path = "swept_read.rs"]
mod swept_read;
#[path = "along_list.rs"]
mod along_list;
pub(in crate::operation) use along_list::reads_along;
use swept_read::{BOX_READ_NOTE, sweep_top};
pub use air_pass::AIR_PASS_NOTE;
#[path = "bore_carry.rs"]
mod bore_carry;
use crate::links::Approach;
use crate::machining2d::is_stand_in_dive;
use crate::cl::{ArcPlane, Move, Toolpath};
use crate::stock_sim::{LevelTop, SweptTop, Unproven};

/// What one generation knows about its stock, read once before the arms.
pub(in crate::operation) struct LevelStock<'a> {
    /// No 3+2 frame stands (a tilted plane's top is not a world-Z height).
    pub upright: bool,
    /// The setup's stock box is known.
    pub boxed: bool,
    /// The setup's stock facets, when declared (or carried).
    pub declared: Option<&'a [Triangle]>,
    /// The part's facets: the stock when none is declared.
    pub part: &'a [Triangle],
    /// The stock is analytic (a box or a carried grid), not a mesh.
    pub analytic: bool,
    /// The operation's Top (local Z).
    pub top: Option<f64>,
    pub tool_r: f64,
    /// Why the program ahead cannot be read, set by the job only when a
    /// cutting operation is ahead ([`Unproven`]).
    pub doubt: Option<Unproven>,
    /// #7370: the levels may read the stock along the plan ([`reads_along`]);
    /// `false` keeps the read over its box, as before.
    pub along: bool,
}

impl LevelStock<'_> {
    fn stock(&self) -> &[Triangle] {
        self.declared.unwrap_or(self.part)
    }

    /// #1559: the material standing over `region` above the Top, lowered
    /// by the program ahead (an analytic stock only).
    pub fn carried(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.boxed) {
            return None;
        }
        super::carried(self.top, region, self.stock(), self.analytic.then_some(prior))
    }

    /// #5641: only a readable prior over the whole cutting region can
    /// lower the stock top that chooses a 2D ladder's first level.
    pub fn remaining(&self, region: &Region, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.analytic && self.boxed) {
            return None;
        }
        self.declared.and_then(|stock| super::remaining(region, stock, prior))
    }

    /// #8648: the highest stock that can stand in the box round `path`, with what
    /// stands between its cuts. The raw top where the program ahead does not prove it lower.
    pub fn over_box(&self, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let region = rect(swept_bounds(path, self.tool_r).ok()?).filter(|_| self.upright)?;
        self.remaining(&region, prior).or_else(|| super::regional_top(&region, self.stock()))
    }

    /// [`Self::remaining`] for a Face (#8152): a Face of the stock itself
    /// (`of_stock`, no stock declared beside it) reads the part facets,
    /// which are the stock, so it stages from what the program ahead left.
    /// That read is lazy (#6555): the program ahead is swept only where the
    /// Face has a Top Z (`face_top`) and the raw top stands over it, the one
    /// case where the raw top can refuse the first bite.
    pub fn remaining_faced(&self, region: &Region, of_stock: bool, face_top: Option<f64>, prior: &mut PriorCell) -> Option<f64> {
        if !(self.upright && self.analytic && self.boxed) {
            return None;
        }
        match self.declared {
            Some(stock) => super::remaining(region, stock, prior),
            None if of_stock => {
                let raw = super::regional_top(region, self.part)?;
                if face_top.is_none_or(|top| raw <= top + super::Z_TOL) {
                    return Some(raw);
                }
                prior.lowered_top(raw, region)
            }
            None => None,
        }
    }

    /// ...but only where the plain entry (`path`, generated with nothing
    /// carried) really dives into it: a rapid down under the material
    /// the program ahead left under the tool's disc. A finish whose entry
    /// falls through what an earlier op cleared keeps its path byte for
    /// byte; a carried op is generated a second time, by its arm.
    pub fn carry_need(&self, region: &Region, path: &Toolpath, prior: &mut PriorCell) -> Option<f64> {
        let m = self.carried(region, prior)?;
        super::dives_into(path, m, self.stock(), prior.get(), self.tool_r).then_some(m)
    }

    /// #7346: a Contour whose entry carried nothing (`carried`) still
    /// names a lead-out of `path` that ends under stock standing over its
    /// Top - the declared stock, lowered by the program ahead.
    pub fn exit_note(&self, path: &mut Toolpath, carried: Option<f64>, prior: &mut PriorCell) {
        if self.upright && self.boxed && carried.is_none() {
            super::super::contour_exit::note(path, self.top, self.stock(), prior.get(), self.tool_r);
        }
    }

    /// Whether [`Self::level`] can read anything: a cut is staged ahead,
    /// or the job named why it could not stage one.
    pub fn may_read(&self, prior: &PriorCell) -> bool {
        self.doubt.is_some() || prior.has_ahead()
    }

    /// #6555 (S2): the level read over `region` for an arm that did not
    /// read the program ahead before. `None` while no cutting operation
    /// is ahead (the arm keeps its stock top, byte for byte). Otherwise
    /// the read: a lowered top, or the raw top with its reason.
    pub fn level(&self, region: &Region, prior: &mut PriorCell) -> Option<LevelTop> {
        let doubt = match (&self.doubt, prior.has_ahead()) {
            // The job's reason (a tilted plane, a distrusted carry, a
            // program ahead that cannot be staged): a cut is ahead.
            (Some(why), _) => Some(why.clone()),
            (None, false) => return None,
            (None, true) if !(self.upright && self.boxed && self.analytic && self.declared.is_some()) => {
                Some(Unproven::MeshStockNoCover)
            }
            (None, true) => None,
        };
        let stock = self.stock();
        Some(prior.level_top(self.top, || super::regional_top(region, stock), region, doubt))
    }

    /// A tilted plane reads no grid: its frame's stock top says if stock
    /// stands over the Top, and the job's reason is the note.
    fn tilted_note(&self, raw: Option<f64>, notes: &mut Vec<String>) {
        if let Some(why) = self.doubt.clone() {
            self.keep_raw_note(raw, why, notes);
        }
    }

    /// The stock along `path`; no reading where the box read must stand.
    fn sweep(&self, along: bool, path: &Toolpath, prior: &mut PriorCell) -> SweptTop {
        if along { sweep_top(path, self.tool_r, prior) } else { SweptTop::NoReading }
    }

    fn keep_raw_note(&self, raw: Option<f64>, why: Unproven, notes: &mut Vec<String>) {
        if let (Some(top), Some(z)) = (self.top, raw)
            && z > top + super::Z_TOL
        {
            notes.push(why.note(z));
        }
    }
}

/// The stock top that a read lays over the ladder of a plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::operation) struct LaidTop {
    /// The top that sets the levels ([`Approach::stock_top`]).
    pub stock_top: Option<f64>,
    /// #7370: the read over the box of the path, for the level link Auto
    /// ([`Approach::stay_down_top`]): the choice that it made before the
    /// levels read the sweep. A lead-out can cut under stock beside the
    /// levels' own path, so a lower level top never makes it stay down.
    pub stay_down_top: Option<f64>,
}

impl LaidTop {
    /// One top for the levels and the link.
    pub fn of(stock_top: Option<f64>) -> Self {
        Self { stock_top, stay_down_top: None }
    }

    /// Only levels and the link take it - never a motion height.
    pub fn lay(self, approach: &mut Approach) {
        (approach.stock_top, approach.stay_down_top) = (self.stock_top, self.stay_down_top);
    }
}

impl LevelStock<'_> {
    /// #6555 (S2): the level read and the replan of one arm. The box of
    /// `first` (planned with `raw`) is read first. #7370: where stock over
    /// the Top stands in it, the read follows the sweep of `first`. When
    /// the read lays a new top, `plan` plans again with it. That plan is
    /// kept only when its own sweep meets no stock over that top and over
    /// the Top (an entry can reach further from a lower first level).
    /// Otherwise `None` and a `Stock at start:` note: the arm keeps
    /// `first` and `raw`. `None` too when nothing is laid, and when only the
    /// read along the plan lowers the top and the selected entry then does
    /// not fit: more axial dives into stock than `first` has. `plan` runs a
    /// second time when the box of its first answer reads higher: the link
    /// then takes `raw`, as it did when that plan was refused.
    pub fn reread<T, E>(
        &self,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        plan: impl FnMut(LaidTop, &mut PriorCell) -> Result<T, E>,
        path_of: impl Fn(&T) -> &Toolpath,
    ) -> Result<Option<T>, E> {
        self.reread_as(self.along, prior, notes, raw, first, plan, path_of)
    }

    /// [`Self::reread`] over the box only, for the arms of a Contour that no
    /// sweep covers: a sketch, an open boundary and rings with open runs.
    pub fn reread_box<T, E>(
        &self,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        plan: impl FnMut(LaidTop, &mut PriorCell) -> Result<T, E>,
        path_of: impl Fn(&T) -> &Toolpath,
    ) -> Result<Option<T>, E> {
        self.reread_as(false, prior, notes, raw, first, plan, path_of)
    }

    #[allow(clippy::too_many_arguments)] // The arguments of `reread` and its read.
    fn reread_as<T, E>(
        &self,
        along: bool,
        prior: &mut PriorCell,
        notes: &mut Vec<String>,
        raw: Option<f64>,
        first: &Toolpath,
        mut plan: impl FnMut(LaidTop, &mut PriorCell) -> Result<T, E>,
        path_of: impl Fn(&T) -> &Toolpath,
    ) -> Result<Option<T>, E> {
        if !self.may_read(prior) {
            return Ok(None);
        }
        let a = match swept_bounds(first, self.tool_r) {
            Ok(bounds) => bounds,
            Err(why) => {
                self.keep_raw_note(raw, why, notes);
                return Ok(None);
            }
        };
        let Some(region) = rect(a) else {
            self.keep_raw_note(raw, Unproven::IncompleteCover, notes);
            return Ok(None);
        };
        if !self.upright {
            self.tilted_note(raw, notes);
            return Ok(None);
        }
        let top = self.top.unwrap_or(f64::NEG_INFINITY);
        let (z, boxed) = match self.level(&region, prior) {
            // No stock over the Top in the box: none on the path.
            Some(LevelTop::Read(z)) if z <= top => (z, z),
            Some(LevelTop::Read(z)) => match self.sweep(along, first, prior) {
                SweptTop::Top(s) => (s.min(z), z),
                SweptTop::NoReading => (z, z),
                SweptTop::TooLong => {
                    if z > top + super::Z_TOL {
                        notes.push(BOX_READ_NOTE.to_owned());
                    }
                    (z, z)
                }
            },
            // A cell with no reading beside the path does not hide the path.
            Some(LevelTop::Raw(z, why)) => match self.sweep(along, first, prior) {
                SweptTop::Top(s) if why == Unproven::IncompleteCover => (s.min(z), raw.unwrap_or(z)),
                _ => {
                    // The note names the top the ladder keeps.
                    notes.push(why.note(raw.unwrap_or(z)));
                    return Ok(None);
                }
            },
            Some(LevelTop::Clear) | None => return Ok(None),
        };
        if raw == Some(z) {
            return Ok(None);
        }
        let mut link = boxed;
        let mut again = plan(LaidTop { stock_top: Some(z), stay_down_top: Some(link) }, prior)?;
        let ceiling = raw.unwrap_or(f64::INFINITY);
        let dives = |p: &Toolpath| p.notes.iter().filter(|n| is_stand_in_dive(n)).count();
        loop {
            if z < boxed && dives(path_of(&again)) > dives(first) {
                return Ok(None);
            }
            let b = match swept_bounds(path_of(&again), self.tool_r) {
                Ok(bounds) => bounds,
                Err(why) => {
                    self.keep_raw_note(raw.or(Some(z)), why, notes);
                    return Ok(None);
                }
            };
            let inside = a.0.x <= b.0.x && a.0.y <= b.0.y && b.1.x <= a.1.x && b.1.y <= a.1.y;
            if inside && boxed <= top {
                return Ok(Some(again));
            }
            let both = (Point2::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), Point2::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)));
            let wide = if inside { Some(LevelTop::Read(boxed)) } else { rect(both).and_then(|u| self.level(&u, prior)) };
            // The box of both plans reads another top than the link took.
            if along && link < ceiling && wide != Some(LevelTop::Read(link)) {
                link = ceiling;
                again = plan(LaidTop { stock_top: Some(z), stay_down_top: Some(link) }, prior)?;
                continue;
            }
            // Stock up to the Top is under the first level: it adds none.
            // Where the box read must stand, both boxes read the same top.
            let kept = z.max(top);
            let same = |w: f64| if along { w <= kept } else { w == z };
            let why = match (self.sweep(along, path_of(&again), prior), wide) {
                (SweptTop::Top(s), _) if s <= kept => return Ok(Some(again)),
                (SweptTop::Top(_), _) => Unproven::ReplanReachesStock,
                (_, Some(LevelTop::Read(w))) if same(w) => return Ok(Some(again)),
                // The box holds stock over the Top; the path was not read.
                (SweptTop::TooLong, Some(LevelTop::Read(_))) => {
                    if !notes.iter().any(|n| n == BOX_READ_NOTE) {
                        notes.push(BOX_READ_NOTE.to_owned());
                    }
                    return Ok(None);
                }
                (_, Some(LevelTop::Read(w))) if w > z => Unproven::ReplanReachesStock,
                (_, Some(LevelTop::Raw(_, why))) => why,
                _ => Unproven::IncompleteCover,
            };
            self.keep_raw_note(raw.or(Some(z)), why, notes);
            return Ok(None);
        }
    }
}

fn rect((lo, hi): (Point2, Point2)) -> Option<Region> {
    let pts = vec![lo, Point2::new(hi.x, lo.y), hi, Point2::new(lo.x, hi.y)];
    Region::new(vec![Loop::new(pts).ok()?]).ok()
}

/// The XY box of every move, grown by the tool radius. An arc contributes
/// its full in-plane circle and both endpoints on the normal axis.
fn swept_bounds(path: &Toolpath, r: f64) -> Result<(Point2, Point2), Unproven> {
    let (mut lo, mut hi) = (Point2::new(f64::INFINITY, f64::INFINITY), Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
    let mut add = |x: f64, y: f64| {
        lo = Point2::new(lo.x.min(x), lo.y.min(y));
        hi = Point2::new(hi.x.max(x), hi.y.max(y));
    };
    for mv in &path.moves {
        if ![mv.from.x, mv.from.y, mv.to.x, mv.to.y].into_iter().all(f64::is_finite) {
            return Err(if mv.arc.is_some() { Unproven::UnboundedArc } else { Unproven::IncompleteCover });
        }
        add(mv.from.x, mv.from.y);
        add(mv.to.x, mv.to.y);
        if let Some(a) = &mv.arc {
            let rad = arc_radii(mv).ok_or(Unproven::UnboundedArc)?.0;
            if rad <= 0.0 || !(a.center.x.abs() + rad).is_finite() || !(a.center.y.abs() + rad).is_finite() {
                return Err(Unproven::UnboundedArc);
            }
            match a.plane {
                ArcPlane::Xy => {
                    add(a.center.x - rad, a.center.y - rad);
                    add(a.center.x + rad, a.center.y + rad);
                }
                ArcPlane::Xz => {
                    add(a.center.x - rad, mv.from.y);
                    add(a.center.x + rad, mv.to.y);
                }
                ArcPlane::Yz => {
                    add(mv.from.x, a.center.x - rad);
                    add(mv.to.x, a.center.x + rad);
                }
            }
        }
    }
    let (lo, hi) = (Point2::new(lo.x - r, lo.y - r), Point2::new(hi.x + r, hi.y + r));
    let ok = lo.x.is_finite() && lo.y.is_finite() && hi.x.is_finite() && hi.y.is_finite() && lo.x < hi.x && lo.y < hi.y;
    ok.then_some((lo, hi)).ok_or(Unproven::IncompleteCover)
}

/// Larger radius and endpoint mismatch, in the arc's word order.
fn arc_radii(mv: &Move) -> Option<(f64, f64)> {
    let a = mv.arc?;
    let radius = |p| {
        let q = a.plane.words(p);
        (q.x - a.center.x).hypot(q.y - a.center.y)
    };
    let (from, to) = (radius(mv.from), radius(mv.to));
    (from.is_finite() && to.is_finite()).then_some((from.max(to), (from - to).abs()))
}
