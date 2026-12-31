//! The covering read of a body that went through a tilted turn (#9351).
//!
//! `Body::carry_tilted` reads each new column at its centre line. A face that
//! slants after the turn, or the edge between two of them, stands over that
//! reading between the centres. A law that must never see less stock than
//! there is (a rapid, a holder beside a wall) reads this one: no column is
//! lower, higher at its floor, or missing where material stands in its cell.
//! The exact read stays for all that shows, measures or holds the part.
//!
//! ## The bound
//!
//! `c` is the cell. Each point of the square lattice's plane has a column
//! centre within `r = c / sqrt 2`. Take a point `p` of the material that is
//! the corner of a cube of material with an edge of `2 r` (1.42 cells):
//!
//! - **Any turn.** The ball in that cube has its centre `r sqrt 3` from `p`,
//!   and a column line within `r` of that centre meets the ball at or over
//!   its middle. So a column within `r (1 + sqrt 3)` of `p` reads at most
//!   `r sqrt 3 = c sqrt 1.5` under it.
//! - **A small tilt `a` of a level face.** The disc of radius `r / cos a` in
//!   that face, inside its corner at `p`, covers a circle of `r` as seen from
//!   above. A column in it reads at most `r (1 + sqrt 2) tan a` under `p`. A
//!   turn about the tool axis thus raises nothing.
//!
//! The second bound needs that disc, so it needs a face that is level at `p`.
//! A ridge between two passes of a cone, a ball or a corner radius has none:
//! its level section gets narrow to nothing at the top, at each angle and in a
//! turn about the tool axis too. A ramp leaves a slanted floor. So the second
//! bound is only for a body whose record proves that each face is level or
//! upright (`Body::level_faced`). All other bodies take the first one, also a
//! body with no record of its cuts. A stock from a mesh has the proof when
//! each facet is level or upright.
//!
//! The second bound also needs the exact read of the record. The column hull
//! that stands in for it (`carry_tilt`) can miss the tip of a level face whose
//! corner is turned in the plan view, so it takes the first bound. A mesh is
//! read exactly in a turn about the tool axis only.
//!
//! In both cases that column is at most two cells from the cell of `p` along
//! each axis. So each column takes the highest top and the lowest floor of its
//! five by five block, and the smaller of the two bounds. Metal thinner than
//! that cube can be below the grid. Where two upright walls of the record make
//! it, `side_feature` finds it, and it goes into its columns first (#9670).
//!
//! Provenance: our own geometry (the covering radius of a square lattice and
//! the ball in a cube). No vendor material consulted.

use super::carried::CarriedStock;
use super::carry::Body;
use super::carry_exact::Frame;
use super::carry_history::{Cut, History};
use super::carry_side::CarryTurn;
use super::carry_tilt::TiltTurn;
use super::dexel::Dexel;

/// How many cells away the column of the bound can be.
pub(super) const REACH: usize = 2;

/// How a body is read after a tilted turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltRead {
    /// At the centre line of each column: what shows, measures or holds.
    Exact,
    /// Never less than the stock in the whole cell: what a law judges.
    Covering,
}

impl CarriedStock {
    /// [`CarriedStock::carry_through`], with the read that a tilted turn takes.
    /// The bodies kept from before the turns still bound a covering read, so a
    /// part that is turned back lands as tight as it was.
    ///
    /// # Errors
    /// As [`CarriedStock::carry_through`].
    pub fn carry_read(self, turn: &CarryTurn, read: TiltRead) -> Result<CarriedStock, String> {
        match (turn, self) {
            (CarryTurn::Tilted(t), CarriedStock::Column(b)) if read == TiltRead::Covering => {
                let (mut seen, exact) = b.tilted_and_exact(t)?;
                let cells = cells_under(t, exact && b.level_faced());
                // Metal thinner than the cube of the module law (#9670).
                if let Some(history) = b.dex.history.as_ref() {
                    super::side_cross::fold_tilted_features(&mut seen, &history.thin(b.dex.cell), Frame::tilted(t), cells * b.dex.cell);
                }
                let over = seen.covering(cells)?;
                Ok(CarriedStock::Column(over.remember(b.memory_through(Frame::tilted(t), true))))
            }
            (_, stock) => stock.carry_through(turn),
        }
    }
}

/// The bound of the module law, in cells. `level`: each face of the body is
/// level or upright before the turn, and the turn read them exactly. Only the
/// first bound is true without it.
fn cells_under(turn: &TiltTurn, level: bool) -> f64 {
    let any = 1.5_f64.sqrt();
    let cos = turn.r[2][2].abs().min(1.0);
    let small = (1.0 + std::f64::consts::FRAC_1_SQRT_2) * (1.0 - cos * cos).sqrt() / cos;
    // A tilt of 90 degrees divides by zero: the bound for any turn stands.
    if level && small < any { small } else { any }
}

/// Does `frame` keep the tool axis on the column axis?
fn upright(frame: Frame) -> bool {
    (frame.q[2][2].abs() - 1.0).abs() < 1e-9
}

/// A flat end mill that moves level, or straight down, along the column axis:
/// its floor is level and its wall is upright.
fn cuts_level(cut: &Cut) -> bool {
    let m = &cut.profile.motion;
    let level = m.from.z == m.to.z && m.arc.is_none_or(|a| a.plane.is_xy());
    let plunge = m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y;
    upright(cut.frame) && cut.profile.flat_endmill() && (level || plunge)
}

/// The module law's proof that each face of the recorded solid is level or
/// upright. A record that was dropped (#8212) proves nothing.
fn records_level(h: &History) -> bool {
    let flat = |grid: &Dexel| {
        let mut tops = (0..grid.nx * grid.ny).map(|k| grid.top_at(k)).filter(|z| z.is_finite());
        tops.next().is_none_or(|first| tops.all(|z| z == first))
    };
    h.record
        && h.mesh.as_ref().is_none_or(|m| upright(h.frame) && m.level_faced())
        && h.laid.is_none()
        && (h.cylinder.is_none() || upright(h.frame))
        && h.cuts.iter().all(cuts_level)
        && h.clips.iter().all(|c| flat(&c.grid))
}

impl Body {
    /// Is each face proven level or upright in this frame (the module law)?
    fn level_faced(&self) -> bool {
        self.lean() == 0.0 && self.dex.history.as_deref().is_some_and(records_level)
    }

    /// Each column out to its five by five block, and `cells` cells more.
    fn covering(&self, cells: f64) -> Result<Body, String> {
        let d = &self.dex;
        let (n, margin) = ([d.nx, d.ny], cells * d.cell);
        let column = |k: usize| if self.empty_at(k) { (f64::NEG_INFINITY, f64::INFINITY) } else { (d.top_at(k), self.floor_at(k)) };
        let (tops, floors): (Vec<f64>, Vec<f64>) = (0..d.nx * d.ny).map(column).unzip();
        // An infinite height (no material in the block) stays infinite.
        let top: Vec<f64> = spread(tops, n, f64::max).into_iter().map(|z| z + margin).collect();
        let floor = spread(floors, n, f64::min).into_iter().map(|z| z - margin).collect();
        let stock_z = top.iter().copied().filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        let stock_z = if stock_z.is_finite() { stock_z } else { 0.0 };
        Body::from_parts(Dexel::from_grid(d.x0, d.y0, d.cell, d.nx, d.ny, stock_z, top), floor, self.floor_judged())
    }
}

/// `v` with each value replaced by the `pick` of its block, one axis at a time.
fn spread(v: Vec<f64>, [nx, ny]: [usize; 2], pick: fn(f64, f64) -> f64) -> Vec<f64> {
    let along = |v: &[f64], at: usize, step: usize, n: usize, k: usize| {
        let first = k - at.min(REACH) * step;
        let count = at.min(REACH) + 1 + (n - 1 - at).min(REACH);
        (0..count).map(|i| v[first + i * step]).fold(v[k], pick)
    };
    let rows: Vec<f64> = (0..v.len()).map(|k| along(&v, k % nx, 1, nx, k)).collect();
    (0..rows.len()).map(|k| along(&rows, k / nx, nx, ny, k)).collect()
}

#[cfg(test)]
#[path = "carry_cover_tests.rs"]
mod tests;
