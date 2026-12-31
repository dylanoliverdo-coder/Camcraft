//! The door to the copies of a pattern folder (#9212).
//!
//! All that a folder changes for its member goes through [`Placing::of`]. While the door is closed it knows no folder, so each
//! reading of the program ahead is the one of an operation in no folder: its list, its grid, its holes, and no cut of a folder with
//! copy 1 off (#9101). A member is made that way first, and a refusal there stands. Then it is made with its copies, which can
//! refuse too. So a folder never ends a refusal, whatever is wrong in the reading of the copies.
//!
//! The reading with the door open credits no more than the closed one: the first place has the whole list of the closed one, and the
//! copies only take from it. The tests here read both for many programs.
//!
//! Provenance: our own design notes.

use std::cell::Cell;

use flecs_ecs::prelude::World;

use super::across::{Chain, chain_of};
use super::copies::{Credited, Placing, credited, declares};

thread_local! {
    static CLOSED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn closed() -> bool {
    CLOSED.get()
}

/// `read` with the door closed: each operation is in no folder.
pub(crate) fn as_alone<T>(read: impl FnOnce() -> T) -> T {
    with_door(true, read)
}

/// `read` with the door open, also while a member is made as if it were in no folder: the status of a path that is there already is
/// the one of the program that posts, with its folders (#9299).
pub(crate) fn as_posted<T>(read: impl FnOnce() -> T) -> T {
    with_door(false, read)
}

fn with_door<T>(closed: bool, read: impl FnOnce() -> T) -> T {
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            CLOSED.set(self.0);
        }
    }
    let _before = Before(CLOSED.replace(closed));
    read()
}

/// Is the program ahead of `name` the same data with the door open and closed? Then one reading gives the two answers. What cannot be
/// compared is not the same.
pub(crate) fn same_as_alone(world: &World, name: &str, setup: Option<&str>) -> bool {
    if Placing::of(world, name).is_none() {
        return true;
    }
    let Ok(Credited::Whole(open)) = credited(world, name, setup, false) else { return false };
    let Ok(shut) = as_alone(|| chain_of(world, name, setup, false)) else { return false };
    declares(world, &open).is_none() && same(&open, &shut)
}

/// The largest stock to leave of all that is cut ahead of a member of a folder, also of an operation that does not count: the skin that
/// it left on a wall of the first place stands (#5680). 0 for an operation in no folder: its plan knows it.
pub(crate) fn leave_ahead(world: &World, name: &str, setup: Option<&str>) -> f64 {
    if Placing::of(world, name).is_none() {
        return 0.0;
    }
    chain_of(world, name, setup, false).map_or(0.0, |chain| chain.ops().filter(|a| a.cut).map(|a| a.leave).fold(0.0, f64::max))
}

/// The tool that the cell of a grid for `name` must resolve, not larger than `tool_r`. For a member of a folder it is the least one of
/// the whole program ahead, also of an operation that does not count: so the grid has the cell of an operation in no folder.
pub(super) fn least_radius(world: &World, name: &str, setup: Option<&str>, tool_r: f64) -> f64 {
    if Placing::of(world, name).is_none() {
        return tool_r;
    }
    let Ok(chain) = chain_of(world, name, setup, false) else { return tool_r };
    chain.ops().filter(|a| a.cut).map(|a| a.nose.unwrap_or(a.radius)).filter(|r| *r > 0.0).fold(tool_r, f64::min)
}

fn same(a: &Chain, b: &Chain) -> bool {
    a.segments.len() == b.segments.len() && a.segments.iter().zip(&b.segments).all(|(a, b)| a.setup == b.setup && a.turn == b.turn && a.ops == b.ops)
}

#[cfg(test)]
#[path = "alone_tests.rs"]
mod tests;
