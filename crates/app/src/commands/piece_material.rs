//! The answers to a piece whose setups do not say the same material (#9632, `stock_one_piece`). Each
//! one is one undo step of commands that were there: a pick on each stock of the piece, or the own
//! stock for a setup. No answer changes anything beside the piece. It names the piece that the user
//! saw. When the setups, the stocks or the materials are not those any more, nothing is written.
//!
//! Provenance: our own use of `SetStockMaterial` and `SetSetupStockSource`.

use flecs_ecs::prelude::World;

use crate::commands::{CommandError, History, SetSetupStockSource, SetStockMaterial};
use crate::setup_stock::StockSource;
use crate::stock_one_piece::{self, Piece};
use crate::tools::WorkMaterial;

/// Why an answer to an older reading writes nothing.
pub const CHANGED: &str = "the setups, their stocks or the materials changed before the click. Nothing was written - read the row again";

/// Refused when `seen` is not a piece of the document now.
fn still(world: &World, seen: &Piece) -> Result<(), CommandError> {
    if stock_one_piece::pieces(world).contains(seen) {
        return Ok(());
    }
    Err(CommandError::Invalid(CHANGED.to_owned()))
}

/// Give `material` to the stocks of the piece that say another one, or none: the picks of the stock
/// page one after the other, and nothing beside the piece. The active setup stays. Returns how many
/// operations the rows of the material re-seeded.
pub fn give_material(world: &World, history: &mut History, seen: &Piece, material: WorkMaterial) -> Result<usize, CommandError> {
    still(world, seen)?;
    if let Some(why) = seen.why_not(material) {
        return Err(CommandError::Invalid(why));
    }
    history.begin_group("One material");
    let done = pick_each(world, history, seen, material);
    if done.is_ok() {
        history.commit_group();
    } else {
        history.rollback_group(world);
    }
    done
}

fn pick_each(world: &World, history: &mut History, seen: &Piece, material: WorkMaterial) -> Result<usize, CommandError> {
    let (mut seeded, mut done) = (0, Vec::new());
    for said in seen.to_change(material) {
        // Two setups of the piece can have one stock.
        if done.contains(&&said.stock) {
            continue;
        }
        done.push(&said.stock);
        let pick = SetStockMaterial::of(world, Some(&said.setup), Some(material))?;
        seeded += pick.seeded();
        history.execute(world, pick);
    }
    Ok(seeded)
}

/// Let `setup` start from its own stock: it is another piece.
pub fn keep_own_stock(world: &World, history: &mut History, seen: &Piece, setup: &str) -> Result<(), CommandError> {
    still(world, seen)?;
    if seen.with_own_stock() != Some(setup) {
        return Err(CommandError::Invalid(format!("'{setup}' cannot start from its own stock here")));
    }
    history.execute(world, SetSetupStockSource::new(world, setup, StockSource::Own)?);
    Ok(())
}
