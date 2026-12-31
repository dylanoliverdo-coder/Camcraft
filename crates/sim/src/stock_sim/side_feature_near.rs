//! What the search of `side_feature` keeps so that it does no work two times (#10188): the
//! cuts near a block of cells, and the crossings that are done.
//!
//! Provenance: elementary plane geometry (the distance to a path changes by no more than the
//! step between two places) and a uniform grid as the broad phase.

use std::collections::HashMap;

use super::side_feature::{BESIDE, Cells, Group, ROUNDING, leaves_out};

/// The cells on one side of a block that shares its cuts.
const BLOCK: usize = 8;
/// Two crossings that are closer than this in X and in Y are one, mm.
const ONE: f64 = 1e-5;

/// The crossings of one cell that have their line of metal, on a grid of [`ONE`] (#10188).
#[derive(Default)]
pub(super) struct Done(HashMap<(i64, i64), Vec<(f64, f64)>>);

impl Done {
    fn square((x, y): (f64, f64)) -> (i64, i64) {
        ((x / ONE).floor() as i64, (y / ONE).floor() as i64)
    }

    pub(super) fn push(&mut self, at: (f64, f64)) {
        self.0.entry(Self::square(at)).or_default().push(at);
    }

    /// A crossing closer than [`ONE`] is in the same square or in one beside it.
    pub(super) fn has(&self, at: (f64, f64)) -> bool {
        let (x, y) = Self::square(at);
        let squares = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x.saturating_add(i), y.saturating_add(j))));
        squares.filter_map(|s| self.0.get(&s)).flatten().any(|d| (d.0 - at.0).abs() < ONE && (d.1 - at.1).abs() < ONE)
    }
}

/// The cuts that can reach into each block of [`BLOCK`] x [`BLOCK`] cells, for one row of
/// blocks (#10188). It is [`Group::reaching`] for the block: a cut that it leaves out is left
/// out for each cell of the block too.
#[derive(Default)]
pub(super) struct Blocks {
    row: usize,
    near: HashMap<usize, Vec<bool>>,
}

impl Blocks {
    pub(super) fn of(&mut self, group: &Group, cells: &Cells, k: usize) -> &[bool] {
        let (ix, iy) = ((k % cells.n.0) / BLOCK, (k / cells.n.0) / BLOCK);
        if self.row != iy {
            self.near.clear();
            self.row = iy;
        }
        self.near.entry(ix).or_insert_with(|| {
            let half = 0.5 * BLOCK as f64 * cells.side;
            let middle = |from: f64, i: usize| from + (i * BLOCK) as f64 * cells.side + half;
            let at = (middle(cells.from.0, ix), middle(cells.from.1, iy));
            let far = half * std::f64::consts::SQRT_2 + BESIDE[1] + ROUNDING;
            (0..group.own.cuts.len()).map(|i| !leaves_out() || group.over(i, at, -far).is_finite()).collect()
        })
    }
}
