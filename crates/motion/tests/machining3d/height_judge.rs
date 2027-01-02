//! An independent judge of how a rough goes down (#10184): a height map of
//! the stock, kept by this file alone. It reads the angle of each feed that
//! goes down and the material that stands in front of it there. It calls none
//! of the entry code, the plunge law, the verifier or the column stock.
//! Provenance: plain rasterized discs; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};

/// The stock as one height for each cell of a square grid.
pub struct HeightMap {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    top: Vec<f64>,
}

const CELL: f64 = 0.5;
/// The cells of [`HeightMap::fine`]: it reads a ring of stock at the tool's
/// rim that is narrower than a coarse cell.
const FINE: f64 = 0.25;
/// Stock over the tool's end by less than this is a cusp or a rounding.
const SKIN: f64 = 0.02;

impl HeightMap {
    pub fn block(b: (f64, f64, f64, f64), top: f64) -> Self {
        Self::of(b, top, CELL)
    }

    pub fn fine(b: (f64, f64, f64, f64), top: f64) -> Self {
        Self::of(b, top, FINE)
    }

    fn of((x0, y0, x1, y1): (f64, f64, f64, f64), top: f64, cell: f64) -> Self {
        let n = |a: f64, b: f64| ((b - a) / cell).round() as usize;
        let (nx, ny) = (n(x0, x1), n(y0, y1));
        HeightMap { x0, y0, cell, nx, ny, top: vec![top; nx * ny] }
    }

    fn disc(&self, x: f64, y: f64, r: f64) -> Vec<usize> {
        let span = |c: f64, o: f64, n: usize| {
            let lo = ((c - r - o) / self.cell - 0.5).ceil().max(0.0) as usize;
            let hi = ((c + r - o) / self.cell - 0.5).floor();
            lo..if hi < 0.0 { 0 } else { (hi as usize + 1).min(n) }
        };
        let mut out = Vec::new();
        for iy in span(y, self.y0, self.ny) {
            for ix in span(x, self.x0, self.nx) {
                let (cx, cy) = (self.x0 + (ix as f64 + 0.5) * self.cell, self.y0 + (iy as f64 + 0.5) * self.cell);
                if (cx - x).hypot(cy - y) <= r {
                    out.push(iy * self.nx + ix);
                }
            }
        }
        out
    }

    /// The stock that stands over `z` under a disc a cell smaller than the
    /// tool: a tool that only touches a wall does not read the wall.
    fn over(&self, x: f64, y: f64, z: f64, r: f64) -> f64 {
        self.disc(x, y, r - self.cell).into_iter().map(|i| self.top[i] - z).fold(0.0, f64::max)
    }

    fn cut(&mut self, x: f64, y: f64, z: f64, r: f64) {
        for i in self.disc(x, y, r) {
            self.top[i] = self.top[i].min(z);
        }
    }
}

/// What the judge read off one path.
#[derive(Debug, Default)]
pub struct Reading {
    /// The steepest straight feed that goes down into stock, degrees.
    pub straight: f64,
    /// The most stock that a feed straight down takes, mm.
    pub dive: f64,
    /// The steepest arc (a helix turn) that goes down into stock, degrees.
    pub helix: f64,
    /// The most stock that a rapid meets, mm.
    pub rapid: f64,
    /// The feeds (mm/min) of the straight ramps into stock.
    pub feeds: Vec<f64>,
}

pub fn judge(t: &Toolpath, map: &mut HeightMap, r: f64) -> Reading {
    let mut out = Reading::default();
    for m in &t.moves {
        for (a, b) in m.segments3(0.005) {
            let (run, drop) = ((b.x - a.x).hypot(b.y - a.y), a.z - b.z);
            let (feeds, down) = (m.kind != MoveKind::Rapid, drop > 1e-6);
            if feeds && down && run <= 1e-6 {
                // Straight down: the whole of the stock over its end.
                out.dive = out.dive.max(map.over(b.x, b.y, b.z + SKIN, r).min(drop));
                map.cut(b.x, b.y, b.z, r);
                continue;
            }
            let n = (run.hypot(drop) / (0.5 * map.cell)).ceil().max(1.0) as usize;
            let at = |k: usize| {
                let f = k as f64 / n as f64;
                (a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, a.z + (b.z - a.z) * f)
            };
            // The stock in front of the move is read before the move cuts. A
            // short move down takes less than the skin and still counts.
            let mut met = 0.0_f64;
            let skin = if feeds { SKIN.min(drop * 0.5) } else { SKIN };
            if down || !feeds {
                met = (0..=n).map(at).map(|(x, y, z)| map.over(x, y, z + skin, r)).fold(0.0, f64::max);
            }
            if feeds {
                (0..=n).map(at).for_each(|(x, y, z)| map.cut(x, y, z, r));
            }
            if met <= 0.0 {
                continue;
            }
            if !feeds {
                out.rapid = out.rapid.max(met);
            } else {
                let deg = drop.atan2(run).to_degrees();
                if m.arc.is_some() {
                    out.helix = out.helix.max(deg);
                } else {
                    out.straight = out.straight.max(deg);
                    out.feeds.extend(m.feed);
                }
            }
        }
    }
    out
}
