//! Provenance: CamCraft setup source, alignment, verification and program sim.
//! Read-only. Refuse a new block, hidden operations or an ambiguous part.
use super::{Env, Map, Value, field, json, req_str};
use crate::{fixture, model, setup, setup_align, setup_stock, stock_sim};

pub(super) fn schema() -> Value {
    json!({"type":"object","required":["model","prior","targets","hold"],
    "properties":{"model":{"type":"string"},"hold":{"type":"string"},
    "prior":{"type":"array","minItems":1,"items":{"type":"string"}},
    "targets":{"type":"array","minItems":1,"items":{"type":"string"}}}})
}

pub(super) fn run(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let hold = req_str(a, "hold")?;
    let prior: Vec<String> = field(a, "prior")?;
    let targets: Vec<String> = field(a, "targets")?;
    if prior.is_empty() || targets.is_empty() {
        return Err("give every operation in both holds".into());
    }
    let names = setup::names(&env.world);
    let [first, last] = names.as_slice() else {
        return Err("need exactly two declared setups".into());
    };
    let w = &env.world;
    let parts = model::model_entities(w)
        .into_iter()
        .filter(|(_, e)| !model::is_stock(w, e) && !model::is_fixture(w, e))
        .map(|(n, _)| n)
        .collect::<Vec<_>>();
    if parts.len() != 1 || parts[0] != name {
        return Err("need one named part".into());
    }
    if setup_stock::effective(w, last) != Some(setup_stock::StockSource::FromPrevious) {
        return Err("second setup must take the previous stock".into());
    }
    if !fixture::tagged(w, Some(last))
        .iter()
        .any(|(n, _)| n == hold)
    {
        return Err(format!("missing fixture '{hold}' in {last}"));
    }
    let loc = setup_align::alignment(w, Some(last)).ok_or("second hold has no part alignment")?;
    if setup_align::alignment(w, Some(first)).is_some()
        || ((loc.rot[0].abs() - 1.).abs() > 1e-9 || loc.rot[1..].iter().any(|d| d.abs() > 1e-9))
    {
        return Err("need front as modelled then a half turn around X".into());
    }
    let check = super::super::job::verify(env, &Map::new())?;
    if check["ok"] != true
        || check["gate"]["ok"] != true
        || check["held_by"] != json!([])
        || check["not_in_program"] != json!([])
    {
        return Err("verification held, suppressed or absent operations. Inspect verify".into());
    }
    let ops = check["operations"]
        .as_array()
        .ok_or("missing verification details")?;
    let expected = prior
        .iter()
        .map(|k| (first, k))
        .chain(targets.iter().map(|k| (last, k)));
    if ops.len() != prior.len() + targets.len()
        || !ops.iter().zip(expected).all(|(o, (s, k))| {
            o["setup"].as_str() == Some(s.as_str())
                && o["key"].as_str() == Some(k.as_str())
                && o["status"] == "ok"
        })
    {
        return Err("ordered operation keys do not cover the two verified setups".into());
    }
    // The program simulation, rather than an independent back-only rest read,
    // walks through CarriedStock and preserves front-side findings.
    let (d, grid, _, _, _) = stock_sim::simulate_program(&env.world, false)?;
    // Signed differences at cell centres in the final setup. Preserve
    // the simulator's counts even if a pair of sides share a column.
    let mut rest = d
        .dev
        .iter()
        .enumerate()
        .filter(|(_, z)| **z > d.tol)
        .map(|(i, z)| {
            let p = grid.center(i % d.cells_x, i / d.cells_x);
            [p.x, p.y, *z]
        });
    let cells: Vec<_> = rest.by_ref().take(2048).collect();
    let judged = d.dev.iter().filter(|v| v.is_finite()).count();
    if judged == 0 {
        return Err("no stock columns judged".into());
    }
    Ok(
        json!({"model":name,"prior":prior,"targets":targets,"hold":hold,
      "source":"from_previous","turn_deg":[180,0,0],
      "translation_mm":[loc.pos.x,loc.pos.y,loc.pos.z],"judged":judged,
      "cell_mm":d.cell,"tolerance_mm":d.tol,"gouge_cells":d.gouge_cells,
      "rest_xy_depth_mm":cells, "more_columns":rest.next().is_some(),
      "rest_cells":d.rest_cells,"rest_mm3":d.rest_volume,"clean":d.is_clean(),
      "scope":"program simulation only, check individual features and grip separately"}),
    )
}
