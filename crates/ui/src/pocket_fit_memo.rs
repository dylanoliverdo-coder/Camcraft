//! Display cache for the committed 2D Pocket's existing fit advice (#3859).
//! Provenance: our own pocket-fit advice and display-cache rules.

use std::cell::{Cell, RefCell};

use camcraft_app::machine::{self, Kind};
use camcraft_app::operation::{self, OpParams};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_body::{self, BodyFrame};
use camcraft_app::tools::Tool;
use camcraft_app::units::{self, Unit};
use camcraft_app::{model, rest, setup};
use flecs_ecs::prelude::World;

use super::Key;

#[derive(PartialEq)]
struct Inputs {
    geometry: Key,
    stock: Option<StockShape>,
    machine: Kind,
    carried_stock: Option<u64>,
    name: String,
    operation: Operation,
    tool: Option<Tool>,
    holder: Option<(BodyFrame, bool)>,
    unit: Unit,
}

thread_local! {
    static MEMO: RefCell<Option<(Inputs, Option<String>)>> = const { RefCell::new(None) };
    static BUILDS: Cell<u64> = const { Cell::new(0) };
}

/// Use the committed operation, the same one the MCP advice reads.
pub(crate) fn advice(world: &World, name: &str, op: &Operation) -> Option<String> {
    if !matches!(op.params, OpParams::Pocket { .. }) {
        return None;
    }
    let setup = op.setup.as_deref();
    let geometry = Key::of(world, setup, op.params.tilt());
    let tool = model::find_by_name(world, &op.tool);
    let inputs = Inputs {
        geometry,
        stock: setup::stock_entity(world, setup).and_then(|e| model::stock_def_of(world, &e)),
        machine: machine::kind_of_setup(world, setup),
        // A refused carry stops job collection before it can return advice.
        carried_stock: rest::carried_digest(world, name, setup),
        name: name.to_owned(),
        operation: op.clone(),
        tool: tool.as_ref().and_then(|e| model::tool_of(world, e)),
        // Job collection checks the holder's envelope, which can change without a tool edit.
        holder: tool
            .and_then(|e| tool_body::body_of(world, &e))
            .map(|body| (body.frame, body.machine_default)),
        unit: units::of(world),
    };
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if let Some((old, note)) = memo.as_ref()
            && *old == inputs
        {
            return note.clone();
        }
        let _span = crate::frame_cost::span("display/pocket_fit.advice");
        BUILDS.with(|n| n.set(n.get().saturating_add(1)));
        let note = operation::pocket_fit_advice(world, name);
        *memo = Some((inputs, note.clone()));
        note
    })
}

#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(Cell::get)
}
