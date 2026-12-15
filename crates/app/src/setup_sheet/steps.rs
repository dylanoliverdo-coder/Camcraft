//! The numbered steps for a new operator (#5911), made only from the
//! project data: a step that the data cannot support is left out, never
//! guessed. The run steps follow the active program
//! (`crate::active_program`): the order that posts, without the
//! suppressed operations.
//! Provenance: our own wording; machine-shop setup convention, behaviour
//! only.

use flecs_ecs::prelude::World;

use super::mm;
use crate::{active_program, model, op_time, setup};

/// Operations that run one after the other with the same tool.
struct Run {
    tool: String,
    ops: Vec<String>,
    minutes: f64,
}

/// The runs of one setup's slice of the active program, in program
/// order. Only adjacent operations with the same tool join a run: a tool
/// that comes back later starts a new run, so the steps never move an
/// operation. A suppressed operation is not in the program and gets no
/// step. An operation that mounts no library tool (the wire family) gets
/// none either, and it ends the run before it.
fn runs(world: &World, ctx: Option<&str>) -> Vec<Run> {
    let order = setup::names(world);
    let want = setup::rank(&order, setup::effective(world, ctx).as_deref());
    let mut out: Vec<Run> = Vec::new();
    let mut open = false;
    for (name, entity) in active_program::active(world) {
        let Some(op) = model::operation_of(world, &entity) else {
            continue;
        };
        if setup::rank(&order, op.setup.as_deref()) != want {
            continue;
        }
        if !op.params.kind().info().mounts_tool() {
            open = false;
            continue;
        }
        let minutes = op_time::cached(world, &entity).map_or(0.0, |t| t.secs() / 60.0);
        match out.last_mut() {
            Some(run) if open && run.tool == op.tool => {
                run.ops.push(name);
                run.minutes += minutes;
            }
            _ => out.push(Run { tool: op.tool.clone(), ops: vec![name], minutes }),
        }
        open = true;
    }
    out
}

/// The steps of one setup, unnumbered, in the order of the job: load the
/// tools, set the zero point, run the operations in program order.
pub(super) fn steps(world: &World, ctx: Option<&str>) -> Vec<String> {
    let runs = runs(world, ctx);
    let mut out = Vec::new();
    let mut loaded: Vec<&str> = Vec::new();
    for run in &runs {
        if loaded.contains(&run.tool.as_str()) {
            continue;
        }
        loaded.push(&run.tool);
        if let Some(t) = model::find_by_name(world, &run.tool).and_then(|e| model::tool_of(world, &e)) {
            out.push(format!(
                "Load tool {}: {}, diameter {} mm, flute length {} mm.",
                run.tool,
                t.kind,
                mm(t.diameter),
                mm(t.flute_len)
            ));
        }
    }
    if setup::wcs_entity(world, ctx).is_some() {
        let words = crate::setup_origin::origin_words(world, ctx, &|v| format!("{} mm", mm(v)));
        out.push(format!("Set the work offset {}. Zero point: {words}.", setup::wcs_name(world, ctx)));
    }
    for run in &runs {
        out.push(format!(
            "Run {} with tool {}. Estimated time {} min.",
            run.ops.join(", "),
            run.tool,
            super::minutes(run.minutes)
        ));
    }
    out
}

/// The steps block of one setup's sheet: a title and the numbered steps,
/// or nothing when the data supports no step.
pub(super) fn render_steps(world: &World, ctx: Option<&str>) -> String {
    let list = steps(world, ctx);
    if list.is_empty() {
        return String::new();
    }
    let mut out = String::from("\nSTEPS FOR A NEW OPERATOR (from the project data only)\n");
    for (i, s) in list.iter().enumerate() {
        out.push_str(&format!("  {}. {s}\n", i + 1));
    }
    out
}
