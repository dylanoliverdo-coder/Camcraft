//! #9357: the note about the block of an earlier setup that the program runs no
//! operation in. Such a setup is not in the program, so no law holds the post for
//! its block (#9164, #9220). But the hold is the same, and the document says that
//! the block is there. When a later setup comes in under its top, or goes at rapid
//! or with a probe into it, the user is told, and decides.
//!
//! What stands of the block is read as the two holding laws read it: a later own
//! stock takes the material over its own outline away.
//!
//! Provenance: our own design (`docs/decisions/9357-uncut-earlier-block.md`); no
//! vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use super::standing_path::{Met, by_setup, into_block};
use super::standing_top::{Block, blocks};
use super::standing_way::walk;
use crate::model;
use crate::posting::GateWarning;
use crate::setup_stock::effective_stock_setup;

/// The kind of the note, as a client reads it.
pub const EMPTY_SETUP_BLOCK: &str = "empty_setup_block";

/// The notes of the program: at most one for each operation and each block.
#[must_use]
pub fn warnings(world: &World) -> Vec<GateWarning> {
    let mut out = Vec::new();
    by_setup(world, |before, ops, setup| {
        let Some(((first, _), into)) = ops.first().zip(setup) else { return };
        let names = crate::setup::names(world);
        for block in blocks(world, first, into).iter().filter(|b| b.clipped) {
            let Some(name) = names.get(block.rank).filter(|name| is_empty(world, before, name)) else { continue };
            of_block(world, (name, block), before, ops, into, &mut out);
        }
    });
    out
}

/// [`warnings`] as lines, of the operations `ops` or of all.
#[must_use]
pub fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    let of = |w: &GateWarning| ops.is_none_or(|o| o.contains(&w.op));
    warnings(world).into_iter().filter(of).map(|w| format!("{}: {}", w.op, w.message)).collect()
}

/// Whether no operation before stands on the block of `name`: none in that setup,
/// and none in a later one that takes its stock. The simulation has it then.
fn is_empty(world: &World, before: &[(String, Entity)], name: &str) -> bool {
    !before.iter().any(|(_, e)| {
        let setup = crate::program_entry::effective_setup(world, e);
        setup.as_deref() == Some(name) || effective_stock_setup(world, setup.as_deref()).as_deref() == Some(name)
    })
}

fn of_block(world: &World, (name, block): (&str, &Block), before: &[(String, Entity)], ops: &[(String, Entity)], into: &str, out: &mut Vec<GateWarning>) {
    let mut note = |op: &str, top: f64, what: &str| {
        let message = format!(
            "setup '{name}' has a stock block and no operation, so the program is not judged against that block: it \
             ends at Z {}, and {what} - if the block is on the machine, raise the clearance above it; if it is not, \
             delete setup '{name}' or its stock",
            mm(top)
        );
        out.push(GateWarning { op: op.to_owned(), kind: EMPTY_SETUP_BLOCK, message });
    };
    let mut told: Vec<&str> = Vec::new();
    // The law of the first traverse holds the post for a block that it reads.
    for (op_name, e) in ops.iter().filter(|_| !block.read) {
        let (Some(op), Some(cache)) = (model::operation_of(world, e), model::toolpath_of(world, e)) else { continue };
        if let Some((height, top)) = super::first_traverse_live::low_over(world, op_name, &op, &cache.path, &block.corners) {
            note(op_name, top, &format!("the first rapid comes in at Z {}, not above it", mm(height)));
            told.push(op_name);
        }
    }
    // What cannot be walked or judged gives no note: this holds nothing.
    let Ok(Some(stock)) = walk(world, before, Some(into), block.rank) else { return };
    let top = block.corners.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
    for Met { op, label, why } in into_block(world, before, ops, into, &stock) {
        if !told.contains(&op.as_str()) {
            let copy = if label == op { String::new() } else { format!("{label}: ") };
            note(&op, top, &format!("{copy}{why}"));
        }
    }
}

fn mm(v: f64) -> String {
    crate::setup_stock_copy::length(v)
}
