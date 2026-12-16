//! Provenance: separate the #6125 pair's wall verdict from physical stock.
//! Never feed a judgement sweep into stock, carry, replay or later cuts.

use super::{Deviation, Dexel, Triangle, carry, plan, plan_program};
use crate::{
    model,
    operation::{self, OpParams},
};
use flecs_ecs::prelude::World;

pub(super) fn judge(
    world: &World,
    facets: &[Triangle],
    actual: &Dexel,
    dev: &mut Deviation,
    // The verdict's own credits that ran before this band (a declared
    // insert's bore), applied to the replay the same way.
    credit: impl Fn(&mut Deviation, &Dexel),
) -> Result<(), String> {
    let mut comparison = plan_program(world)?;
    let resolution = comparison
        .iter()
        .map(|p| p.radius)
        .fold(f64::INFINITY, f64::min);
    let mut walls = Vec::new();
    for p in &mut comparison {
        let Some(op) =
            model::find_by_name(world, &p.name).and_then(|e| model::operation_of(world, &e))
        else {
            return Err(format!("{}: missing operation in pilot comparison", p.name));
        };
        let OpParams::Drill { holes, .. } = &op.params else {
            continue;
        };
        let setup = op.setup.as_deref();
        let Some(d) =
            operation::tap_pair::paired_allowance(world, &p.name, &op.tool, &op.params, setup)
        else {
            continue;
        };
        if !model::find_by_name(world, &op.tool)
            .and_then(|e| model::tool_of(world, &e))
            .is_some_and(|t| t.kind == crate::tools::ToolKind::Drill)
        {
            continue;
        }
        // If the pilot itself is modelled at size there is no basic-minor
        // discrepancy. Any gouge, including one by another cutter, stands.
        let Ok(model) = operation::holes_of(world, setup, &op.src) else {
            continue;
        };
        if plan::matching_pilots(holes, &model, p.radius)
            || !operation::tap_pair::basic_minor_walls(world, &p.name, setup, holes, &model)
        {
            continue;
        }
        let core = p.radius - d * 0.5;
        for h in holes {
            walls.push((h.xy, h.floor_z, core, p.radius));
        }
        p.radius = core;
    }
    if walls.is_empty() {
        return Ok(());
    }
    // Never grant relief outside this drill annulus or below its floor.
    // An unrelated finding keeps the original full verdict.
    let mut band = vec![];
    for (k, &delta) in dev.dev.iter().enumerate() {
        if !delta.is_finite() || delta >= -dev.tol {
            continue;
        }
        let xy = actual.center(k % dev.cells_x, k / dev.cells_x);
        let z = actual.top_at(k);
        if !walls.iter().any(|(pt, floor, inner, outer)| {
            let rho = (pt.x - xy.x).hypot(pt.y - xy.y);
            rho > *inner && rho <= *outer && z >= floor - dev.tol
        }) {
            return Ok(());
        }
        band.push(k);
    }
    if band.len() != dev.gouge_cells {
        return Ok(());
    }
    // Replay all other operations unchanged. No credit unless reducing
    // only the in-band drill clears every offending column on this grid.
    let trial = carry::walk_at(world, &comparison, None, resolution)?;
    if trial.spanned || trial.left.is_some() {
        return Ok(());
    }
    let (mut guard, grid, _) = trial.held.verdict(facets, dev.tol)?;
    credit(&mut guard, &grid);
    if (grid.x0, grid.y0, grid.cell, grid.nx, grid.ny)
        != (actual.x0, actual.y0, actual.cell, actual.nx, actual.ny)
        || guard.gouge_cells != 0
        || band.iter().any(|&k| {
            !guard.dev[k].is_finite()
                || guard.dev[k].abs() > dev.tol
                || grid.top_at(k) <= actual.top_at(k)
        })
    {
        return Ok(());
    }
    for k in band {
        dev.dev[k] = guard.dev[k].min(0.);
    }
    dev.max_gouge = 0.;
    dev.max_gouge_at = None;
    dev.gouge_volume = 0.;
    dev.gouge_cells = 0;
    Ok(())
}
