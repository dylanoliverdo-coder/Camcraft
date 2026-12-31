//! The cuts of the program ahead as moves, for the proof that a rapid down is clear (#9581): the sure grid has one height for a
//! cell, and the place of a wall is only in the moves that cut it.
//! Provenance: our own design (`verify::DiveProof`).

use super::plate::Plate;
use super::stock_state::Source;
use super::{PriorPlan, atoms, nose_tips};
use crate::cl::Move;
use crate::stock_sim::SimOp;
use crate::verify::Place;

/// The cuts of `plan` alone, without its copies. `tips` are the nose tips of its operations.
fn cuts<'a>(plan: &'a PriorPlan, tips: Option<&'a Vec<Vec<Move>>>) -> Vec<SimOp<'a>> {
    match (&plan.source, tips) {
        (Source::Chain(chain), _) => chain.atoms().collect(),
        (Source::Batch(_), Some(tips)) => atoms(&plan.ahead, tips).into_iter().map(|(op, _)| op).collect(),
        (Source::Batch(_), None) => Vec::new(),
    }
}

impl PriorPlan {
    /// `read` with what was cut at each place of the path: what cuts all of them, and the rest as each copy of a pattern folder
    /// sees it. The moves are those that [`PriorPlan::simulate_sure`] cuts, also when its grid came from the cache.
    pub(crate) fn at_each_place<T>(&self, read: impl FnOnce(&[Place<'_>]) -> T) -> T {
        let tips: Vec<Vec<Vec<Move>>> = std::iter::once(self).chain(&self.copies).map(|p| nose_tips(&p.ahead)).collect();
        let all = cuts(self, tips.first());
        if self.copies.is_empty() {
            return read(&[Place { cuts: all, parts: Vec::new(), top: self.top }]);
        }
        let places: Vec<Place<'_>> = self.copies.iter().enumerate().map(|(k, copy)| Place {
            cuts: all.iter().copied().chain(cuts(copy, tips.get(k + 1))).collect(),
            parts: copy.plate.as_ref().map_or_else(Vec::new, |p| Plate::parts(p).to_vec()),
            top: copy.top,
        }).collect();
        read(&places)
    }
}
