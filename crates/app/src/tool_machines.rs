//! Which machine carries which tool (flow v2 4.6): the tools of the document
//! under the machine that their operations run on, in the order of the setups.
//! A tool that two machines use stands under both. Reading only: the tool
//! library groups its rows by it; no gate asks it (the clash law is
//! `tool_numbers::clash_per_machine`).
//! Provenance: our own design notes (flow v2 4.6).

use flecs_ecs::prelude::World;

use crate::{model, setup, setup_mount};

/// One machine of the document, the setups that run on it and the tools that
/// their operations use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carrier {
    /// The machine as the document names it (`""`: none): two files can state
    /// one model, and they stay apart.
    pub path: String,
    /// The machine's display name.
    pub machine: String,
    /// The setups on it, in the order of the work. Empty for a document that
    /// names no setup.
    pub setups: Vec<String>,
    /// The tools by name, in the order of their first use.
    pub tools: Vec<String>,
}

impl Carrier {
    /// The words of the group row: "Fehlmann Picomax 55 · Setup1, Setup2".
    #[must_use]
    pub fn label(&self) -> String {
        if self.setups.is_empty() { self.machine.clone() } else { format!("{} \u{b7} {}", self.machine, self.setups.join(", ")) }
    }
}

/// The machines of the document that carry a tool, in the order of its setups.
/// A suppressed operation counts: its tool stays on the machine while the
/// operation can come back.
#[must_use]
pub fn of(world: &World) -> Vec<Carrier> {
    let names = setup::names(world);
    let contexts: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let mut out: Vec<Carrier> = Vec::new();
    for ctx in contexts {
        let mount = setup_mount::machine_of(world, ctx);
        let machine = setup_mount::machine_label(&mount);
        let at = out.iter().position(|c| c.path == mount.0 && c.machine == machine).unwrap_or_else(|| {
            out.push(Carrier { path: mount.0, machine, setups: Vec::new(), tools: Vec::new() });
            out.len() - 1
        });
        if let Some(c) = out.get_mut(at) {
            c.setups.extend(ctx.map(str::to_owned));
        }
    }
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| !op.tool.is_empty()) else { continue };
        let here = setup::effective(world, op.setup.as_deref());
        let on = |c: &&mut Carrier| here.as_ref().map_or(c.setups.is_empty(), |s| c.setups.contains(s));
        if let Some(c) = out.iter_mut().find(on)
            && !c.tools.contains(&op.tool)
        {
            c.tools.push(op.tool);
        }
    }
    out.retain(|c| !c.tools.is_empty());
    out
}
