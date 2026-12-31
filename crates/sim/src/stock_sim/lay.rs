//! Two grids of one lattice laid over each other, tile by tile (#9212): the
//! higher or the lower height of each column, and the columns outside a box
//! taken away. An untouched tile is one number, so a grid that a few cuts
//! reached costs a few tiles.
//! Provenance: our own tiled height field (`tiles`).

use super::dexel::Dexel;
use super::tiles::{TILE, Tile};

/// `b` over `a` where it is higher; a height that is not a number is unknown and stays so.
fn higher(a: f64, b: f64) -> f64 {
    if b > a || (b.is_nan() && !a.is_nan()) { b } else { a }
}

fn lower(a: f64, b: f64) -> f64 {
    if b < a || (b.is_nan() && !a.is_nan()) { b } else { a }
}

impl Dexel {
    /// Each column at the higher of the two heights.
    ///
    /// # Errors
    /// Grids that do not stand on one lattice.
    pub fn raise_to(&mut self, other: &Self) -> Result<(), String> {
        self.lay(other, higher)
    }

    /// Each column at the lower of the two heights.
    ///
    /// # Errors
    /// As [`Self::raise_to`].
    pub fn lower_to(&mut self, other: &Self) -> Result<(), String> {
        self.lay(other, lower)
    }

    /// The exact record of one grid is not that of the other: the result has none.
    fn lay(&mut self, other: &Self, pick: impl Fn(f64, f64) -> f64) -> Result<(), String> {
        let lattice = |d: &Self| (d.x0.to_bits(), d.y0.to_bits(), d.cell.to_bits(), d.nx, d.ny);
        if lattice(self) != lattice(other) || self.tiles.len() != other.tiles.len() {
            return Err("two grids do not stand on one lattice".into());
        }
        self.history = None;
        let (own_z, other_z) = (self.stock_z, other.stock_z);
        for (slot, over) in self.tiles.iter_mut().zip(&other.tiles) {
            let b = match over {
                None => other_z,
                Some(Tile::Uniform(z)) => *z,
                Some(Tile::Cut(cells)) => {
                    let mut out = match slot.take() {
                        Some(Tile::Cut(own)) => own,
                        Some(Tile::Uniform(z)) => Box::new([z; TILE * TILE]),
                        None => Box::new([own_z; TILE * TILE]),
                    };
                    out.iter_mut().zip(cells.iter()).for_each(|(a, b)| *a = pick(*a, *b));
                    *slot = Some(Tile::Cut(out));
                    continue;
                }
            };
            match slot {
                Some(Tile::Cut(own)) => own.iter_mut().for_each(|a| *a = pick(*a, b)),
                Some(Tile::Uniform(z)) => *z = pick(*z, b),
                None => {
                    let z = pick(own_z, b);
                    if z.to_bits() != own_z.to_bits() {
                        *slot = Some(Tile::Uniform(z));
                    }
                }
            }
        }
        Ok(())
    }

    /// Takes away each column that is no part of `keep`: the x and the y of its centre decide, one by one.
    pub fn keep_columns(&mut self, keep_x: impl Fn(f64) -> bool, keep_y: impl Fn(f64) -> bool) {
        let xs: Vec<bool> = (0..self.nx).map(|ix| keep_x(self.center(ix, 0).x)).collect();
        let ys: Vec<bool> = (0..self.ny).map(|iy| keep_y(self.center(0, iy).y)).collect();
        self.history = None;
        let (across, stock_z) = (self.nx.div_ceil(TILE), self.stock_z);
        for (t, slot) in self.tiles.iter_mut().enumerate() {
            let (tx, ty) = (t % across, t / across);
            let part = |all: &[bool], at: usize| -> Vec<bool> { all.iter().skip(at * TILE).take(TILE).copied().collect() };
            let (xs, ys) = (part(&xs, tx), part(&ys, ty));
            if xs.iter().chain(&ys).all(|k| *k) {
                continue;
            }
            if !xs.iter().any(|k| *k) || !ys.iter().any(|k| *k) {
                *slot = Some(Tile::Uniform(f64::NEG_INFINITY));
                continue;
            }
            let mut out = match slot.take() {
                Some(Tile::Cut(own)) => own,
                Some(Tile::Uniform(z)) => Box::new([z; TILE * TILE]),
                None => Box::new([stock_z; TILE * TILE]),
            };
            for (iy, y) in ys.iter().enumerate() {
                for (ix, x) in xs.iter().enumerate() {
                    if !(*x && *y) {
                        out[iy * TILE + ix] = f64::NEG_INFINITY;
                    }
                }
            }
            *slot = Some(Tile::Cut(out));
        }
    }
}

#[cfg(test)]
#[path = "lay_tests.rs"]
mod tests;
