//! Issues #6224 and #6260: the "sure" cut of a program - a column is lowered only when the whole cell lies under one move's flat disc, to the highest height that disc leaves at the cell's four corners; our own derivation (convexity of the swept disc and of its height over the cell), no vendor material consulted.
//!
//! The column grid keeps one height per cell, read at the cell centre:
//! a cutter lowers the whole column when its footprint covers the
//! centre. A ridge narrower than one cell can then stand between two
//! lowered centres, and a 90-degree corner turned to the grid can stand
//! inside a lowered cell. Such a grid is no proof of air (#5873, #6224).
//!
//! The sure cut fixes the direction of the error, and keeps a cut that
//! ends flush with a cell edge (#6260):
//!
//! - A tool whose profile rises by `f(d)` at distance `d` from its axis
//!   leaves no stock above `z(t) + f(rho)` within `rho` of its axis, for
//!   each `rho` up to its radius, since `f` never falls outward. So a
//!   flat disc of radius `rho` riding `f(rho)` over the tip is a sure
//!   cut. Each tool gets one or two such discs ([`discs`]).
//! - The plan footprint of a disc on a straight move is a capsule, and
//!   a capsule is convex: when the four corners of a cell are inside
//!   it, so is the whole cell.
//! - Over that cell, the lowest height that the disc reaches at a point
//!   `p` is a convex function of `p` (the entry or exit parameter of the
//!   disc at `p` is a convex or concave function of `p`, and Z is linear
//!   in the parameter). A convex function takes its maximum over a
//!   square at a corner. The highest corner height thus bounds the cut
//!   at each point of the cell from above.
//! - An XY arc is cut as chords that stay within `cell / 8` of the arc at
//!   the same swept angle (and the same Z, which is linear in the angle);
//!   each chord's disc shrinks by that deviation, so it stays inside the
//!   arc's disc.
//!
//! A cell that no single move covers whole keeps its stock. The sure grid
//! can only keep more stock than the cut grid: it is for a law that
//! acquits on the grid's word, never for a rest pass.

use super::cut::{check_ops, first_posed, SimOp, POSED_REFUSAL};
use super::dexel::{reach, Dexel};
use super::dexel_arc::ArcSweep;
use super::kernel::StockError;
use super::tiles::{Tile, TILE};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// The slack on the disc radius at a corner test, so that a cut flush
/// with a cell edge (a corner at exactly the radius) is not lost to the
/// last bit of a float. It lets a disc reach 1e-9 mm further than the
/// steel, far under every tolerance of Verify; such a corner reads the
/// height of the disc's touch point, and every other corner the height
/// of the steel's own reach.
const EDGE_SLACK: f64 = 1e-9;

/// The most chords one XY arc is cut into; a coarser split only shrinks
/// each chord's disc more, which keeps more stock.
const MAX_ARC_CHORDS: f64 = 4096.0;

/// The flat discs `(rho, rise)` that bound `op`'s tool from above: a
/// disc of radius `rho` lifted `rise = f(rho)` over the tip the moves
/// carry. A flat end is its own disc. A bull nose adds its flat bottom
/// at the tip, a ball a disc at 0.6 of its radius (its profile rises
/// 0.2 of the radius there), a cone (read from its virtual sharp) a disc
/// at half its radius. A disc with a number that is not finite, or not
/// positive, is left out: it cuts nothing.
pub(super) fn discs(op: &SimOp<'_>) -> Vec<(f64, f64)> {
    let r = op.radius;
    let all = match (op.cone, op.corner) {
        (Some(cot), _) => vec![(0.5 * r, 0.5 * r * cot), (r, r * cot)],
        (None, Some(c)) => vec![(r - c, 0.0), (r, c)],
        (None, None) if op.ball => vec![(0.6 * r, 0.2 * r), (r, r)],
        (None, None) => vec![(r, 0.0)],
    };
    all.into_iter().filter(|(rho, rise)| rho.is_finite() && *rho > 0.0 && rise.is_finite() && *rise >= 0.0).collect()
}

/// Run the program's sure cut through `dex`: each column ends at or over
/// the stock at every point of its cell. Refused, before any column is
/// lowered, on the inputs that [`super::simulate`] refuses (a bad
/// number, a posed move). A move in a vertical-plane arc cuts nothing
/// here: a cut left out only keeps stock.
pub fn simulate_sure(dex: &mut Dexel, ops: &[SimOp]) -> Result<(), StockError> {
    simulate_sure_within(dex, ops, None)
}

/// [`simulate_sure`] for a grid whose stock stands inside the plan box `within` (`[x0, y0, x1, y1]`) alone: a cell that
/// reaches past the box is covered when its part inside the box is, so a cut that ends flush with the box takes it (#10200).
pub fn simulate_sure_within(dex: &mut Dexel, ops: &[SimOp], within: Option<[f64; 4]>) -> Result<(), StockError> {
    check_ops(ops)?;
    for (i, op) in ops.iter().enumerate() {
        if let Some(k) = first_posed(op.moves) {
            return Err(StockError::Invalid(format!("op {i} move {k}: {POSED_REFUSAL}")));
        }
    }
    if !(dex.cell.is_finite() && dex.cell > 0.0) {
        return Err(StockError::Invalid(format!("the sure grid's cell {} is not finite-positive", dex.cell)));
    }
    for op in ops {
        for (rho, rise) in discs(op) {
            for m in op.moves {
                cut_move(dex, m, (rho, rise), within);
            }
        }
    }
    Ok(())
}

/// The sure cut of one move of `op`, whose own moves are not read; the caller has asked [`check_ops`]. It holds for an upright tool.
/// The tool is within `off` of the move.
pub(crate) fn cut_surely(dex: &mut Dexel, op: &SimOp<'_>, m: &Move, off: f64) {
    for (rho, rise) in discs(op) {
        cut_move(dex, m, (rho - off, rise), None);
    }
}

/// One move's sure cut by a disc of radius `rho` lifted by `rise`.
fn cut_move(dex: &mut Dexel, m: &Move, (rho, rise): (f64, f64), within: Option<[f64; 4]>) {
    if m.kind == MoveKind::Rapid || !m.is_finite() {
        return;
    }
    let lift = |p: Point3| Point3::new(p.x, p.y, p.z + rise);
    let Some(arc) = m.arc else {
        corner_cut(dex, lift(m.from), lift(m.to), rho, within);
        return;
    };
    if !arc.plane.is_xy() {
        return;
    }
    // A degenerate arc is the straight chord the column engine cuts.
    let Some(sw) = ArcSweep::of(m, arc) else {
        corner_cut(dex, lift(m.from), lift(m.to), rho, within);
        return;
    };
    // Chords of `h` radians deviate at most `rad * h^2 / 8` from the arc
    // at the same angle: the second derivative of the arc in the chord
    // parameter is `rad * h^2`.
    let tol = dex.cell / 8.0;
    let n = (sw.span * (sw.rad / (8.0 * tol)).sqrt()).ceil().clamp(1.0, MAX_ARC_CHORDS);
    let h = sw.span / n;
    let r = rho - sw.rad * h * h / 8.0;
    if !r.is_finite() || r <= 0.0 {
        return;
    }
    let at = |tau: f64| {
        let a = sw.a0 + sw.dir * tau;
        let z = sw.from.z + (sw.to.z - sw.from.z) * (tau / sw.span) + rise;
        Point3::new(sw.ox + sw.rad * a.cos(), sw.oy + sw.rad * a.sin(), z)
    };
    // `n` is at most MAX_ARC_CHORDS, a whole number.
    for k in 0..n as usize {
        let (t0, t1) = (k as f64 * h, ((k + 1) as f64 * h).min(sw.span));
        corner_cut(dex, at(t0), at(t1), r, within);
    }
}

/// Lower each cell whose four corners the disc of radius `r` reaches on
/// the straight, Z-linear chord `a -> b`, to the highest of the lowest
/// heights the disc reaches at those corners.
fn corner_cut(dex: &mut Dexel, a: Point3, b: Point3, r: f64, within: Option<[f64; 4]>) {
    if !(a.is_finite() && b.is_finite() && r.is_finite() && r > 0.0) || dex.nx == 0 || dex.ny == 0 {
        return;
    }
    let (dx, dy, cell) = (b.x - a.x, b.y - a.y, dex.cell);
    let z_at = |t: f64| a.z + (b.z - a.z) * t;
    // The height comes from the steel's own reach. A corner that only
    // the slack reaches reads the height where the disc touches it.
    let corner_z = |x: f64, y: f64| match reach(x - a.x, y - a.y, dx, dy, r) {
        Some((t0, t1)) => Some(z_at(t0).min(z_at(t1))),
        None => reach(x - a.x, y - a.y, dx, dy, r + EDGE_SLACK).map(|(t0, t1)| z_at(0.5 * (t0 + t1))),
    };
    // Cells inside the segment's box grown by `r`, clamped to the grid:
    // each candidate still faces the corner test.
    let first = |lo: f64, o: f64| ((lo - o) / cell).floor().max(0.0);
    let last = |hi: f64, o: f64, n: usize| ((hi - o) / cell).floor().clamp(0.0, n as f64 - 1.0);
    let (lo_x, hi_x) = (first(a.x.min(b.x) - r, dex.x0), last(a.x.max(b.x) + r, dex.x0, dex.nx));
    let (lo_y, hi_y) = (first(a.y.min(b.y) - r, dex.y0), last(a.y.max(b.y) + r, dex.y0, dex.ny));
    if lo_x > hi_x || lo_y > hi_y {
        return;
    }
    // Both ends are whole numbers inside the grid.
    let (lo_x, hi_x, lo_y, hi_y) = (lo_x as usize, hi_x as usize, lo_y as usize, hi_y as usize);
    for iy in lo_y..=hi_y {
        let (y0, y1) = (dex.y0 + iy as f64 * cell, dex.y0 + (iy + 1) as f64 * cell);
        for ix in lo_x..=hi_x {
            let (mut x0, mut x1) = (dex.x0 + ix as f64 * cell, dex.x0 + (ix + 1) as f64 * cell);
            let (mut y0, mut y1) = (y0, y1);
            if let Some([bx0, by0, bx1, by1]) = within.filter(|w| w[2] > w[0] && w[3] > w[1] && x0 < w[2] && x1 > w[0] && y0 < w[3] && y1 > w[1]) {
                (x0, x1, y0, y1) = (x0.max(bx0), x1.min(bx1), y0.max(by0), y1.min(by1));
            }
            let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| corner_z(x, y));
            let mut z = f64::NEG_INFINITY;
            for c in corners {
                match c {
                    Some(c) => z = z.max(c),
                    None => {
                        z = f64::NAN;
                        break;
                    }
                }
            }
            // `lower` never writes a NaN: an uncovered cell keeps its stock.
            dex.lower(ix + iy * dex.nx, z);
        }
    }
}

/// Highest finite material column on a grid within `bounds` (`None` reads every
/// column; `Some((x0, x1, y0, y1))` requires the grid to cover the full
/// requested span and checks every cell overlapping that span, including
/// partial edge cells). Returns `None` when the grid is empty, laid, has bad
/// spacing, fails to cover `bounds`, holds any unknown (`NaN` / `+inf`) height,
/// or holds only air (`-inf`).
#[must_use]
pub fn sure_top(dex: &Dexel, bounds: Option<(f64, f64, f64, f64)>) -> Option<f64> {
    if dex.laid.is_some() || dex.nx == 0 || dex.ny == 0 || !(dex.cell.is_finite() && dex.cell > 0.0) {
        return None;
    }
    let eps = dex.cell * 1e-9;
    let axis = |origin: f64, n: usize, span: Option<(f64, f64)>| -> Option<(usize, usize)> {
        match span {
            None => Some((0, n)),
            Some((a, b)) if a.is_finite() && b.is_finite() && b >= a => {
                let grid_hi = origin + n as f64 * dex.cell;
                if origin > a + eps || grid_hi < b - eps {
                    return None;
                }
                let start = ((a - origin) / dex.cell).floor().clamp(0.0, (n - 1) as f64) as usize;
                let end = (((b - origin) / dex.cell).ceil().max(start as f64 + 1.0)).clamp(1.0, n as f64) as usize;
                (end > start).then_some((start, end))
            }
            Some(_) => None,
        }
    };
    let (ix0, ix1) = axis(dex.x0, dex.nx, bounds.map(|(x0, x1, _, _)| (x0, x1)))?;
    let (iy0, iy1) = axis(dex.y0, dex.ny, bounds.map(|(_, _, y0, y1)| (y0, y1)))?;
    let mut max: Option<f64> = None;
    let mut consider = |z: f64| -> bool {
        if z.is_finite() {
            max = Some(max.map_or(z, |m| m.max(z)));
            true
        } else {
            z == f64::NEG_INFINITY
        }
    };
    let tx = dex.nx.div_ceil(TILE);
    for tiy in (iy0 / TILE)..=((iy1 - 1) / TILE) {
        let y_lo = iy0.max(tiy * TILE) - tiy * TILE;
        let y_hi = iy1.min((tiy + 1) * TILE) - tiy * TILE;
        for tix in (ix0 / TILE)..=((ix1 - 1) / TILE) {
            let x_lo = ix0.max(tix * TILE) - tix * TILE;
            let x_hi = ix1.min((tix + 1) * TILE) - tix * TILE;
            match dex.tiles.get(tix + tiy * tx)? {
                None => {
                    if !consider(dex.stock_z) {
                        return None;
                    }
                }
                Some(Tile::Uniform(z)) => {
                    if !consider(*z) {
                        return None;
                    }
                }
                Some(Tile::Cut(b)) => {
                    for ly in y_lo..y_hi {
                        for lx in x_lo..x_hi {
                            if !consider(b[ly * TILE + lx]) {
                                return None;
                            }
                        }
                    }
                }
            }
        }
    }
    max
}

/// Maximum profile rise at the tool rim (`d = op.radius`).
pub(crate) fn rim_rise(op: &SimOp<'_>) -> Option<f64> {
    let rise = match (op.cone, op.corner) {
        (Some(cot), _) => op.radius * cot,
        (None, Some(c)) => c,
        (None, None) if op.ball => op.radius,
        (None, None) => 0.0,
    };
    (rise.is_finite() && rise >= 0.0).then_some(rise)
}

const BOX_STRIP_TOL: f64 = 1e-9;

fn box_strip_axes(m: &Move, (x0, x1, y0, y1): (f64, f64, f64, f64)) -> (bool, bool) {
    if m.kind == MoveKind::Rapid || m.arc.is_some() || m.rotary.is_some()
        || m.axis.is_some_and(|a| !crate::cl::is_vertical(&a))
        || !(m.from.is_finite() && m.to.is_finite())
    {
        return (false, false);
    }
    let horizontal = (m.from.y - m.to.y).abs() <= BOX_STRIP_TOL
        && m.from.x.min(m.to.x) <= x0 + BOX_STRIP_TOL
        && m.from.x.max(m.to.x) >= x1 - BOX_STRIP_TOL;
    let vertical = (m.from.x - m.to.x).abs() <= BOX_STRIP_TOL
        && m.from.y.min(m.to.y) <= y0 + BOX_STRIP_TOL
        && m.from.y.max(m.to.y) >= y1 - BOX_STRIP_TOL;
    (horizontal, vertical)
}

impl Dexel {
    /// Whether a move can supply a strip to the full-box coverage proof.
    #[must_use]
    pub fn is_box_strip_candidate(m: &Move, bounds: (f64, f64, f64, f64)) -> bool {
        let (horizontal, vertical) = box_strip_axes(m, bounds);
        horizontal || vertical
    }
}

/// Exact continuous upper bound over every point of an axis-aligned box
/// `(x0, x1, y0, y1)` proved by full-span straight upright cutting passes in
/// `ops` (such as a Face operation whose outer rows run tangent to the box
/// edges). Each move is lifted to its tool's rim (`rim_rise`), and any edge
/// sliver or inter-lane gap wider than 1e-9 mm refuses coverage (`None`).
#[must_use]
pub fn sure_box_top(ops: &[SimOp<'_>], bounds: (f64, f64, f64, f64), raw_top: f64) -> Option<f64> {
    let (x0, x1, y0, y1) = bounds;
    if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite() && raw_top.is_finite() && x1 > x0 && y1 > y0) {
        return None;
    }
    let mut h_slabs: Vec<(f64, f64, f64)> = Vec::new();
    let mut v_slabs: Vec<(f64, f64, f64)> = Vec::new();
    for op in ops {
        if !(op.radius.is_finite() && op.radius > 0.0) {
            continue;
        }
        let Some(rise) = rim_rise(op) else { continue };
        for m in op.moves {
            let (horizontal, vertical) = box_strip_axes(m, bounds);
            if !(horizontal || vertical) {
                continue;
            }
            let z_hi = m.from.z.max(m.to.z) + rise;
            if !(z_hi.is_finite() && z_hi < raw_top) {
                continue;
            }
            if horizontal {
                let (ylo, yhi) = (m.from.y.min(m.to.y), m.from.y.max(m.to.y));
                let (lo, hi) = (yhi - op.radius, ylo + op.radius);
                if hi > lo {
                    h_slabs.push((lo, hi, z_hi));
                }
            }
            if vertical {
                let (xlo, xhi) = (m.from.x.min(m.to.x), m.from.x.max(m.to.x));
                let (lo, hi) = (xhi - op.radius, xlo + op.radius);
                if hi > lo {
                    v_slabs.push((lo, hi, z_hi));
                }
            }
        }
    }
    let mut zs: Vec<f64> = h_slabs.iter().chain(v_slabs.iter()).map(|s| s.2).collect();
    zs.sort_by(f64::total_cmp);
    zs.dedup();
    let covers = |slabs: &[(f64, f64, f64)], a: f64, b: f64, z_cap: f64| -> bool {
        let mut ivs: Vec<(f64, f64)> = slabs.iter().filter(|s| s.2 <= z_cap).map(|s| (s.0, s.1)).collect();
        ivs.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut covered = a;
        let mut started = false;
        for (lo, hi) in ivs {
            if !started {
                if lo > a + BOX_STRIP_TOL {
                    return false;
                }
                started = true;
            } else if lo > covered + BOX_STRIP_TOL {
                return false;
            }
            covered = covered.max(hi);
            if covered >= b - BOX_STRIP_TOL {
                return true;
            }
        }
        false
    };
    zs.into_iter().find(|&z| covers(&h_slabs, y0, y1, z) || covers(&v_slabs, x0, x1, z))
}

/// Lower every finite column above `top` to `top`, preserving air (`-inf`),
/// unknown (`NaN`), and deeper cuts. Only called once [`sure_box_top`] has
/// proved every point of the physical box is at or below `top`.
pub fn cap_finite_top(dex: &mut Dexel, top: f64) {
    if !(top.is_finite() && dex.stock_z.is_finite()) || dex.laid.is_some() || top >= dex.stock_z {
        return;
    }
    dex.history = None;
    for slot in &mut dex.tiles {
        match slot {
            None => *slot = Some(Tile::Uniform(top)),
            Some(Tile::Uniform(z)) if z.is_finite() && *z > top => *z = top,
            Some(Tile::Cut(b)) => {
                for v in b.iter_mut() {
                    if v.is_finite() && *v > top {
                        *v = top;
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "sure_tests.rs"]
mod tests;
