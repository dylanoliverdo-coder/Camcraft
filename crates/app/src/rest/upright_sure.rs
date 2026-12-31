//! #9395: the sure grid of the upright operations ahead, where a leaning one is among them - the program ahead without the operations that the column engine refuses; our own design notes (an upper bound of the material stays an upper bound when cuts are left out), no vendor material consulted.
//!
//! [`PriorPlan::simulate_sure`] refuses the whole list at the first cut that
//! leans, so a Face ahead of two leaning operations was lost to the second one.
//! This grid leaves each operation with a leaning cut out whole and keeps the
//! others. It keeps more stock than there is, never less. What only a leaning
//! operation cut still stands in it.

use super::{Ahead, PriorPlan, stock_state};
use crate::schema::Toolpath;
use crate::stock_sim::{Dexel, first_posed};

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

/// The upright operations of `ahead` as their own stock chain, on the lattice
/// of the whole list (`min_r`). `None` when none of them leans, when all do, or
/// when the chain cannot model the stock: the caller has then no such grid.
pub(super) fn stage(world: &World, setup: Option<&str>, min_r: f64, ahead: &[&Ahead]) -> Result<Option<Box<stock_state::Plan>>, String> {
    let leans = |a: &Ahead| {
        let path = crate::model::find_by_name(world, &a.name);
        path.and_then(|e| e.entity_view(world).try_get::<&Toolpath>(|p| first_posed(&p.path.moves).is_some())).unwrap_or(true)
    };
    let upright: Vec<&Ahead> = ahead.iter().copied().filter(|a| !leans(a)).collect();
    if upright.is_empty() || upright.len() == ahead.len() {
        return Ok(None);
    }
    Ok(stock_state::stage(world, setup, min_r, &upright)?.map(Box::new))
}

impl PriorPlan {
    /// The grid that the upright operations ahead in this setup surely cut; an
    /// error when no operation ahead leans ([`Self::simulate_sure`] has the grid
    /// then), or no such grid can be read. The caller reads the raw stock.
    pub fn simulate_upright_sure(&self) -> Result<Dexel, String> {
        self.upright.as_ref().ok_or("no sure grid of the upright operations ahead")?.simulate(stock_state::Kind::Sure, true)
    }
}
