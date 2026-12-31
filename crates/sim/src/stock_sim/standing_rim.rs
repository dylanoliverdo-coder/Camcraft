//! The stock that stands beside a block, and what each move of a tool meets
//! of it (#9175).
//!
//! A [`Rim`] is a height for each column outside the block ([`OwnBlock`]), and the
//! cuts made since. [`Rim::take`] gives one move to it: the highest column that
//! the cutter takes material from, and the highest that the shank or the holder
//! meets. The cut stays in the rim, so a later move over it meets nothing.
//!
//! ## The laws here
//!
//! - **The cut is the program sim's own** ([`Dexel`] with each pass of the
//!   tool): a move that goes back over a cut takes nothing away. A thread is cut
//!   by its core, and met by its full radius.
//! - **Never less than the standing stock.** Where a coarse column lies across
//!   the edge of the block, the part outside is as high as the highest column
//!   beside it.
//! - **Half a column is not lost.** The cut law reads column centres. While no
//!   cut is near, a flat edge that covers a part of a standing column meets it.
//!   Beside an own cut, and round a block with no closed form, only the centres
//!   are read. A tool that fits between the centres meets each column that it
//!   covers in part, until a move as low covered that column before.
//! - **A slope is read where it is.** A column meets the lowest point of the
//!   tool while the tool is over that column, not the lowest one of the move.
//! - **A tool that turns is read at the poses between**, each with the bound of
//!   its swing ([`midpose`]).
//!
//! Provenance: our own design over the Z-map of this module; no vendor
//! material consulted.

use super::standing_rim_shape::{OwnBlock, distance, low_over, square_distance, strip_distance};
use super::{Dexel, SimOp, Stock, StockError, auto_cell};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::verify::midpose;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use camcraft_tools::holder_profile::HolderBand;

/// Contact below this is a tangent, not a cut.
const TOL: f64 = 1e-3;
/// Sagitta of the chords that find the columns near an arc.
const CHORD: f64 = 1e-3;
/// Edge of the boxes of columns that share one highest top.
const BOX: usize = 16;
/// A leaning move, and each band of a leaning tool, is read in pieces that rise
/// no more than this, mm.
const RISE: f64 = 2.0;
/// The most such pieces of one interval or band.
const MAX_PIECES: usize = 128;

/// One pass that the program sim cuts a tool with.
#[derive(Clone, Copy, Debug)]
pub struct RimPass {
    pub radius: f64,
    /// How far over the tip it runs: the face of a counterbore, over its pilot.
    pub up: f64,
    pub ball: bool,
    pub cone: Option<f64>,
    pub corner: Option<f64>,
    /// A twist drill: a cone with a flute above it.
    pub drill: bool,
}

/// A tool as the rim meets it.
#[derive(Clone, Debug)]
pub struct RimTool {
    /// None: it cuts no column (a probe, an undercut), and is met as a disc.
    pub passes: Vec<RimPass>,
    pub radius: f64,
    /// It is met as a disc of `radius` too: a thread is wider than its pass.
    pub wide: bool,
    /// The shank and the holder, from the tip up.
    pub bands: Vec<HolderBand>,
}

/// The highest standing top that a move meets, for each part of the tool.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RimMet {
    pub cut: Option<f64>,
    pub body: Option<f64>,
}

/// See the module.
pub struct Rim {
    /// The height of the rim before the first cut; `-inf` where there is none.
    base: Vec<f64>,
    /// The lowest tip that covered a part of the column while it stood higher.
    skim: Vec<f64>,
    /// The highest `base` of each `BOX` x `BOX` columns.
    boxes: Vec<f64>,
    exact: bool,
    /// Stock stands on the block too.
    over: bool,
    own: OwnBlock,
    top: f64,
    /// A full block up to `top`, with the cuts since: the height of a column is
    /// the lower one of this and `base`.
    cuts: Stock,
}

impl Rim {
    /// The rim of `standing` round `own`, on columns fine enough for a tool of
    /// `radius`; `None` when nothing stands outside the block. A column in the
    /// block that is higher than `own_top` is in the rim too: infinite for a
    /// block that the stock was clipped to in this hold.
    ///
    /// # Errors
    /// A grid or a radius that gives no lattice.
    pub fn new(standing: &Dexel, own: OwnBlock, own_top: f64, radius: f64) -> Result<Option<Self>, StockError> {
        let (x0, x1, y0, y1) = standing.blank_xy().unwrap_or((
            standing.x0,
            standing.x0 + standing.nx as f64 * standing.cell,
            standing.y0,
            standing.y0 + standing.ny as f64 * standing.cell,
        ));
        let cell = auto_cell(if radius.is_finite() { radius } else { 0.0 }, x1 - x0, y1 - y0);
        let mut grid = Dexel::block(x0, y0, x1, y1, standing.stock_z, cell)?;
        let mut base = Vec::with_capacity(grid.nx * grid.ny);
        let mut over = false;
        let mut boxes = vec![f64::NEG_INFINITY; grid.nx.div_ceil(BOX) * grid.ny.div_ceil(BOX)];
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                let q = grid.center(ix, iy);
                let h = height(standing, &own, own_top, q);
                over |= h.is_finite() && own.holds(q);
                let b = &mut boxes[ix / BOX + iy / BOX * grid.nx.div_ceil(BOX)];
                *b = b.max(h);
                base.push(h);
            }
        }
        let top = boxes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !top.is_finite() {
            return Ok(None);
        }
        grid.stock_z = grid.stock_z.max(top);
        // A cut for each move: no record of them is read again.
        grid.drop_cut_records();
        let exact = !matches!(own, OwnBlock::Grid { .. });
        let skim = vec![f64::INFINITY; base.len()];
        Ok(Some(Self { base, skim, boxes, exact, over, own, top, cuts: Stock::Column(grid) }))
    }

    /// The highest top of the rim before the first cut.
    #[must_use]
    pub fn top(&self) -> f64 {
        self.top
    }

    fn grid(&self) -> Result<&Dexel, StockError> {
        match &self.cuts {
            Stock::Column(d) => Ok(d),
            Stock::Field(_) => Err(StockError::Invalid("the rim is a grid of columns".into())),
        }
    }

    /// Cut `m` into the rim, a rapid too, and say what it met.
    ///
    /// # Errors
    /// A move or a tool that the program sim refuses.
    pub fn take(&mut self, m: &Move, tool: &RimTool) -> Result<RimMet, StockError> {
        if !m.is_finite() || !(tool.radius.is_finite() && tool.radius > 0.0) {
            return Err(StockError::Invalid("a move or a tool radius is not finite".into()));
        }
        let low = m.from.z.min(m.to.z);
        let bands = tool.bands.iter().any(|b| low + b.above < self.top - TOL);
        if low >= self.top - TOL {
            return Ok(RimMet::default());
        }
        let ways = m.segments3(CHORD);
        let cut = self.cut(m, &ways, tool)?;
        let body = if bands { self.body(&ways, &tool.bands)? } else { None };
        Ok(RimMet { cut, body })
    }

    fn cut(&mut self, m: &Move, ways: &[(Point3, Point3)], tool: &RimTool) -> Result<Option<f64>, StockError> {
        let r = tool.radius;
        let grid = self.grid()?;
        let half = grid.cell * 0.5;
        // How far above the tip the tool has its full radius.
        let lift = tool.passes.iter().max_by(|a, b| a.radius.total_cmp(&b.radius)).map_or(0.0, |p| {
            p.up + match (p.cone, p.corner) {
                (Some(cot), _) => p.radius * cot,
                (None, Some(c)) => c,
                (None, None) if p.ball => p.radius,
                (None, None) => 0.0,
            }
        });
        // A tool under this can go between the centres and lower no column.
        let corner = half * std::f64::consts::SQRT_2;
        let small = r < corner;
        // Each column that a chord covers in part below its top: its index, its
        // top, and the lowest tip over it.
        let mut near: Vec<(usize, f64, f64)> = Vec::new();
        let (mut fresh, mut edge, mut disc) = (self.exact, None, None);
        for &(a, b) in ways {
            let (pa, pb) = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
            if !self.over && self.own.holds_disc(pa, r) && self.own.holds_disc(pb, r) {
                continue;
            }
            self.each(grid, (pa, pb), r + half, a.z.min(b.z), |k, c, top, uncut| {
                let far = distance(c, pa, pb);
                if far >= r && square_distance(c, half, pa, pb) >= r - TOL {
                    return;
                }
                let Some(low) = low_over(c, a, b, r + corner) else { return };
                fresh &= uncut;
                if top > low + lift + TOL && (!small || self.skim[k] > low + TOL) {
                    edge = higher(edge, top);
                }
                if top > low + TOL {
                    near.push((k, top, low));
                }
                if far < r - TOL && low_over(c, a, b, r).is_some_and(|low| top > low + TOL) {
                    disc = higher(disc, top);
                }
            });
        }
        if near.is_empty() {
            return Ok(None);
        }
        let edge = edge.filter(|_| fresh || small);
        if tool.passes.is_empty() {
            return Ok(edge.or(disc));
        }
        for p in &tool.passes {
            // A rapid goes through the stock as a cut does.
            let mut moves = [Move { kind: if m.kind == MoveKind::Rapid { MoveKind::Feed } else { m.kind }, ..*m }];
            moves[0].from.z += p.up;
            moves[0].to.z += p.up;
            let op = [SimOp { moves: &moves, radius: p.radius, ball: p.ball, cone: p.cone, corner: p.corner }];
            if p.drill { self.cuts.simulate_drill(&op)? } else { self.cuts.simulate(&op)? }
        }
        for (k, _, low) in &near {
            self.skim[*k] = self.skim[*k].min(*low);
        }
        let grid = self.grid()?;
        let taken = near.iter().filter(|(k, top, _)| grid.top_at(*k) < top - TOL).map(|(_, top, _)| *top).fold(None, higher);
        Ok(taken.into_iter().chain(edge).chain(disc.filter(|_| tool.wide)).fold(None, higher))
    }

    /// The first move of `path` in which a leaning tool can come to a column, and
    /// the highest such column. `bands` are the whole tool from the tip up, the
    /// cutter too. Each short piece of a band is read as the strip that it sweeps
    /// seen from above, all of it at its lowest height: a miss by less than about
    /// [`RISE`] counts, a cut never passes. Nothing is cut.
    ///
    /// # Errors
    /// A move or an axis that is not finite.
    pub fn leans_into(&self, path: &Toolpath, bands: &[HolderBand]) -> Result<Option<(usize, f64)>, StockError> {
        let reach = bands.iter().map(|b| b.above + b.len).fold(0.0, f64::max);
        let unit = |pose: midpose::Pose| pose.map_or(Some([0.0, 0.0, 1.0]), crate::cl::normalize_axis);
        for (i, (m, (from, to))) in path.moves.iter().zip(midpose::poses(path)).enumerate() {
            let (true, Some(from), Some(to)) = (m.is_finite(), unit(from), unit(to)) else {
                return Err(StockError::Invalid(format!("move {i} or its tool axis is not finite")));
            };
            let mut met = None;
            for iv in midpose::turn_intervals(m, from, to, reach, CHORD) {
                if !iv.swing.is_finite() {
                    return Err(StockError::Invalid(format!("the turn of the tool in move {i} is not finite")));
                }
                let pieces = (((iv.p1.z - iv.p0.z).abs() / RISE).ceil() as usize).clamp(1, MAX_PIECES);
                let at = |n: usize| {
                    let s = n as f64 / pieces as f64;
                    let mix = |p: f64, q: f64| p + (q - p) * s;
                    Point3::new(mix(iv.p0.x, iv.p1.x), mix(iv.p0.y, iv.p1.y), mix(iv.p0.z, iv.p1.z))
                };
                for n in 0..pieces {
                    met = self.leaning((at(n), at(n + 1)), iv.am, iv.swing, bands)?.into_iter().chain(met).fold(None, higher);
                }
            }
            if let Some(top) = met {
                return Ok(Some((i, top)));
            }
        }
        Ok(None)
    }

    /// The highest column near the bands of a tool that leans along `axis`, or
    /// by up to `swing` radians off it, while its tip goes from `a` to `b`.
    fn leaning(&self, (a, b): (Point3, Point3), axis: [f64; 3], swing: f64, bands: &[HolderBand]) -> Result<Option<f64>, StockError> {
        let ([x, y, up], grid) = (axis, self.grid()?);
        let mut met = None;
        let pieces = |b: &HolderBand| ((b.len * up.abs() / RISE).ceil() as usize).clamp(1, MAX_PIECES);
        for (band, n, of) in bands.iter().flat_map(|b| (0..pieces(b)).map(move |n| (b, n as f64, pieces(b) as f64))) {
            let (t0, t1) = (band.above + band.len * n / of, band.above + band.len * (n + 1.0) / of);
            let stray = t1 * swing;
            let at = |p: Point3, t: f64| Point2::new(p.x + t * x, p.y + t * y);
            let strip = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)];
            let low = a.z.min(b.z) + (t0 * up).min(t1 * up) - band.r * (x.hypot(y) + swing).min(1.0) - stray;
            if low >= self.top - TOL {
                continue;
            }
            let r = band.r + grid.cell + stray;
            let far = |f: fn(f64, f64) -> f64| {
                let [p, rest @ ..] = strip;
                rest.iter().fold(p, |q, s| Point2::new(f(q.x, s.x), f(q.y, s.y)))
            };
            self.each(grid, (far(f64::min), far(f64::max)), r, low, |_, c, top, _| {
                if top > low + TOL && strip_distance(c, &strip) < r {
                    met = higher(met, top);
                }
            });
        }
        Ok(met)
    }

    /// The highest column that a band of the shank or the holder stands in.
    fn body(&self, ways: &[(Point3, Point3)], bands: &[HolderBand]) -> Result<Option<f64>, StockError> {
        let grid = self.grid()?;
        let mut met = None;
        for band in bands {
            for &(a, b) in ways {
                let low = a.z.min(b.z) + band.above;
                let way = (Point2::new(a.x, a.y), Point2::new(b.x, b.y));
                self.each(grid, way, band.r, low, |_, c, top, _| {
                    if low_over(c, a, b, band.r - TOL).is_some_and(|tip| top > tip + band.above + TOL) {
                        met = higher(met, top);
                    }
                });
            }
        }
        Ok(met)
    }

    /// Each column of the rim within `r` of the box round a chord, in the boxes
    /// that stood above `low`: its index, its centre, its top now, and whether
    /// no cut lowered it.
    fn each(&self, grid: &Dexel, (a, b): (Point2, Point2), r: f64, low: f64, mut f: impl FnMut(usize, Point2, f64, bool)) {
        let span = |p: f64, q: f64, o: f64, n: usize| {
            let at = |v: f64| ((v - o) / grid.cell).clamp(0.0, n as f64);
            at(p.min(q) - r).floor() as usize..at(p.max(q) + r).ceil() as usize
        };
        let (xs, ys) = (span(a.x, b.x, grid.x0, grid.nx), span(a.y, b.y, grid.y0, grid.ny));
        if xs.is_empty() || ys.is_empty() {
            return;
        }
        for by in ys.start / BOX..=(ys.end - 1) / BOX {
            for bx in xs.start / BOX..=(xs.end - 1) / BOX {
                if self.boxes[bx + by * grid.nx.div_ceil(BOX)] <= low {
                    continue;
                }
                for iy in ys.start.max(by * BOX)..ys.end.min((by + 1) * BOX) {
                    for ix in xs.start.max(bx * BOX)..xs.end.min((bx + 1) * BOX) {
                        let k = ix + iy * grid.nx;
                        let cut = grid.top_at(k);
                        if self.base[k].is_finite() {
                            f(k, grid.center(ix, iy), self.base[k].min(cut), cut >= self.base[k]);
                        }
                    }
                }
            }
        }
    }
}

/// The height of the rim at `q`: `-inf` over air, and in the block where the
/// stock is not over `own_top`.
fn height(standing: &Dexel, own: &OwnBlock, own_top: f64, q: Point2) -> f64 {
    let Some(k) = standing.col(q) else { return f64::NEG_INFINITY };
    // A column that cannot be read stands to the top of the stock.
    let read = |k: usize| match standing.top_at(k) {
        t if t.is_nan() => standing.stock_z,
        t => t,
    };
    if own.holds(q) {
        // One column from the edge: a coarse one there holds stock of both.
        return Some(read(k)).filter(|t| *t > own_top + TOL && own.holds_deep(q, standing.cell)).unwrap_or(f64::NEG_INFINITY);
    }
    let (ix, iy) = (k % standing.nx, k / standing.nx);
    if !own.holds(standing.center(ix, iy)) {
        return read(k);
    }
    // The clip took this column by its centre, and `q` is outside the block.
    let mut top = read(k);
    for y in iy.saturating_sub(1)..=(iy + 1).min(standing.ny - 1) {
        for x in ix.saturating_sub(1)..=(ix + 1).min(standing.nx - 1) {
            if !own.holds(standing.center(x, y)) {
                top = top.max(read(x + y * standing.nx));
            }
        }
    }
    top
}

fn higher(a: Option<f64>, b: f64) -> Option<f64> {
    Some(a.map_or(b, |a| a.max(b)))
}

#[cfg(test)]
#[path = "standing_rim_tests.rs"]
mod tests;
