//! `ReorderSetup` (#3484): move a setup to a new place in the program.
//! Provenance: our own design over this repo's setup order law (#3447); no vendor implementation inspected.
//!
//! ## The laws this command keeps
//!
//! - **Validated and snapshotted at construction.** The new order is
//!   judged before anything is written; a refusal changes nothing.
//! - **Each setup keeps its sources.** No setup may end before the setup
//!   its datum came from (`datum_from`), and each setup carries stock from
//!   the same setup as before (or from none, as before) - the stock the
//!   simulation and the gouge check start from never changes behind the
//!   user's back. A datum order that a legacy file already broke is not
//!   held against a move; only a pair the move itself turns round is.
//! - **The implicit first setup stays put.** Rows, profiles and fixtures
//!   that name no setup belong to the first one; a move that changes the
//!   first setup is refused while any of them exists. When no active setup
//!   is stored (it falls back to the first), the old first setup is stored
//!   as the active one, so the context a user works in does not move.
//! - **Pure writes.** `apply` / `invert` write the stored `order` values
//!   (and the stored active setup) and nothing else, one History step.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::schema::SetupDef;
use crate::setup;
use crate::setup_stock::{self, StockSource};

/// (setup, stored order before, stored order after).
type OrderChange = (String, Option<u32>, Option<u32>);

/// Move one setup to a new place in the program.
#[derive(Debug)]
pub struct ReorderSetup {
    name: String,
    /// (setup, stored order before, stored order after), only the setups
    /// whose value changes.
    changes: Vec<OrderChange>,
    /// (stored active setup before, after) when the move pins it.
    active: Option<(Option<String>, Option<String>)>,
}

impl ReorderSetup {
    /// Move `name` to `index` - 0-based: 0 is the first setup of the
    /// program. (The MCP tool `reorder_setup` takes a 1-based position.)
    /// Refused by name: an unknown setup, an index past the last setup,
    /// the place it already holds, a setup before its datum source, a
    /// changed stock carry, and a new first setup while anything follows
    /// the first setup without naming it.
    pub fn new(world: &World, name: &str, index: usize) -> Result<Self, CommandError> {
        let old = setup::names(world);
        let Some(from) = old.iter().position(|n| n == name) else {
            return Err(match model::find_by_name(world, name) {
                Some(_) => CommandError::Invalid(format!("'{name}' is not a setup")),
                None => CommandError::NotFound(name.to_owned()),
            });
        };
        if index >= old.len() {
            return Err(CommandError::Invalid(format!(
                "there are {} setups - setup '{name}' cannot move to place {}",
                old.len(),
                index.saturating_add(1)
            )));
        }
        if index == from {
            return Err(CommandError::Invalid(format!("setup '{name}' is already in that place")));
        }
        let mut new = old.clone();
        let moved = new.remove(from);
        new.insert(index, moved);
        datum_refusal(world, &old, &new)?;
        carry_refusal(world, &old, &new)?;
        let active = match (old.first(), new.first()) {
            (Some(first), Some(next_first)) if first != next_first => {
                implicit_first_refusal(world, first, next_first)?;
                let stored = setup::stored_active(world);
                let resolves = stored.as_deref().is_some_and(|s| setup::exists(world, s));
                (!resolves).then(|| (stored, Some(first.clone())))
            }
            _ => None,
        };
        Ok(Self { name: name.to_owned(), changes: order_changes(world, &old, &new)?, active })
    }

    /// The setup this command moves.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A setup's stored `order`.
fn stored_order(world: &World, name: &str) -> Option<u32> {
    setup::def_of(world, name).and_then(|d| d.order)
}

/// The values to write: the new list's i-th setup takes the i-th
/// smallest stored value, so only the setups between the two places
/// change. When a setup has none (a pre-#3447 file) or two values tie,
/// every setup is numbered 0..n-1 - `None` sorts first and a tie by name,
/// so no partial write could express the new order.
fn order_changes(world: &World, old: &[String], new: &[String]) -> Result<Vec<OrderChange>, CommandError> {
    let stored: Vec<Option<u32>> = old.iter().map(|n| stored_order(world, n)).collect();
    let mut values: Vec<u32> = stored.iter().flatten().copied().collect();
    values.sort_unstable();
    let distinct = values.len() == old.len() && values.windows(2).all(|w| matches!(w, [a, b] if a < b));
    let mut changes = Vec::new();
    for (i, n) in new.iter().enumerate() {
        let next = if distinct {
            values.get(i).copied()
        } else {
            Some(u32::try_from(i).map_err(|_| CommandError::Invalid("too many setups".into()))?)
        };
        let before = stored_order(world, n);
        if before != next {
            changes.push((n.clone(), before, next));
        }
    }
    Ok(changes)
}

/// A setup that would end before the setup its datum came from, when it
/// did not already stand there before the move.
fn datum_refusal(world: &World, old: &[String], new: &[String]) -> Result<(), CommandError> {
    let at = |list: &[String], n: &str| list.iter().position(|x| x == n);
    for (i, s) in new.iter().enumerate() {
        let Some(source) = setup::def_of(world, s).map(|d| d.datum_from).filter(|d| !d.is_empty()) else {
            continue;
        };
        let (Some(now), Some(was), Some(was_s)) = (at(new, &source), at(old, &source), at(old, s)) else {
            continue;
        };
        if now > i && was < was_s {
            return Err(CommandError::Invalid(format!(
                "setup '{s}' takes its datum from '{source}' - '{s}' cannot post before '{source}'"
            )));
        }
    }
    Ok(())
}

/// The setup `s` carries stock from when `prev` stands before it.
fn carrier(world: &World, prev: Option<&String>, s: &str) -> Option<String> {
    let p = prev?;
    (setup_stock::between(world, p, s) == StockSource::FromPrevious).then(|| p.clone())
}

/// A setup that would carry stock from another setup than before (or
/// start or stop carrying stock).
fn carry_refusal(world: &World, old: &[String], new: &[String]) -> Result<(), CommandError> {
    for (i, s) in new.iter().enumerate() {
        let Some(j) = old.iter().position(|x| x == s) else {
            continue;
        };
        let before = carrier(world, j.checked_sub(1).and_then(|k| old.get(k)), s);
        let after = carrier(world, i.checked_sub(1).and_then(|k| new.get(k)), s);
        if before == after {
            continue;
        }
        return Err(CommandError::Invalid(match (before, after) {
            (Some(p), _) => format!(
                "setup '{s}' carries the stock that '{p}' leaves - '{s}' must stay right after '{p}'"
            ),
            (None, q) => format!(
                "setup '{s}' would take the stock that '{}' leaves instead of its own - set its stock source to its own stock first",
                q.unwrap_or_default()
            ),
        }));
    }
    Ok(())
}

/// A row, profile or fixture that names no setup: it belongs to the first
/// setup and would move with a new first setup.
fn implicit_first_refusal(world: &World, first: &str, next_first: &str) -> Result<(), CommandError> {
    for (n, e) in model::named_entities(world) {
        let implicit = (crate::program_entry::is_sequenced(world, &e) && crate::program_entry::declared_setup(world, &e).is_none())
            || crate::sketch::sketch_of(world, &e).is_some_and(|s| s.setup.is_none())
            || (model::is_fixture(world, &e) && crate::fixture::def_of(world, &e).is_some_and(|d| d.setup.is_none()));
        if implicit {
            return Err(CommandError::Invalid(format!(
                "'{n}' names no setup, so it belongs to the first setup '{first}' - give it a setup by name before '{next_first}' becomes the first setup"
            )));
        }
    }
    Ok(())
}

/// Pure write of one setup's stored `order`; a missing setup is a no-op.
fn write(world: &World, name: &str, value: Option<u32>) {
    let Some(entity) = model::find_by_name(world, name) else {
        return;
    };
    let view = entity.entity_view(world);
    if let Some(mut def) = view.try_get::<&SetupDef>(|d| d.clone()) {
        def.order = value;
        view.set(def);
    }
}

impl Command for ReorderSetup {
    fn apply(&self, world: &World) {
        for (n, _, next) in &self.changes {
            write(world, n, *next);
        }
        if let Some((_, next)) = &self.active {
            setup::set_active(world, next.clone());
        }
    }

    fn invert(&self, world: &World) {
        for (n, prev, _) in &self.changes {
            write(world, n, *prev);
        }
        if let Some((prev, _)) = &self.active {
            setup::set_active(world, prev.clone());
        }
    }
}
