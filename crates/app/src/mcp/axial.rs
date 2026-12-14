//! Provenance: read-only planning over the active CamCraft model, tools and STEP census.
use super::tools::{Tool, req_str};
use crate::{model, script::Env};
use camcraft_plan::axial::{Bore, REAM_STOCK_MM, Seat, Thread, check_pilot};
use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "plan_reverse",
        description: "Read back exactly two setups with a verified program, a named second fixture and real carried stock. Explicit prior and targets are ordered operation keys. No clamping or dimensional certification.",
        schema: reverse::schema,
        run: reverse::run,
    },
    Tool {
        name: "plan_countersink",
        description: "Check the included angle and envelope for a through pilot against a print. World mm, zero-based plan_hole_floors index if recognized. No operation or cutting credit.",
        schema: sink_schema,
        run: sink,
    },
    Tool {
        name: "plan_hole_guard",
        description: "Check wide seats on this side and pilot sizes before finishing. World mm. An empty issue list is not operation verification.",
        schema: guard_schema,
        run: guard,
    },
    Tool {
        name: "plan_thread",
        description: "One blind internal thread group from print data and document tools. Zero-based plan_hole_floors indices. Returns add_operation inputs for generation and verification, never edits.",
        schema: thread_schema,
        run: thread,
    },
];
fn guard_schema() -> Value {
    json!({"type":"object","required":["model","seats","pilots"],"properties":{
 "model":{"type":"string"},"seats":{"type":"array","items":{"type":"object","required":["xy","diameter","entry_z","depth"]}},
 "pilots":{"type":"array","items":{"type":"object","required":["diameter","finished_limits"],"properties":{"diameter":{"type":"number"},"finished_limits":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2},"max_ream_stock_mm":{"type":"number","exclusiveMinimum":0,"default":REAM_STOCK_MM,"description":"Maximum diametral stock at largest finish. Use a supported reamer limit."}}}}}})
}
fn thread_schema() -> Value {
    json!({"type":"object","required":["model","holes","pilot_tool","cutter","print"],"properties":{
 "model":{"type":"string"},"holes":{"type":"array","minItems":1,"uniqueItems":true,"items":{"type":"integer","minimum":0}},
 "pilot_tool":{"type":"string","description":"Pointed drill with measured point space, flat drill or square centre-cutting end mill for a bore. Mill diameter must be above half and below the pilot diameter."},"cutter":{"type":"string"},"print":{"type":"object","required":["callout","thread_depth","drill_depth","pilot_limits"],
 "properties":{"callout":{"type":"string"},"thread_depth":{"type":"number"},"drill_depth":{"type":"number","description":"Depth at full diameter"},"point_space_mm":{"type":"number","exclusiveMinimum":0,"description":"Minimum clear depth below full diameter across all pilots. Required for pointed drills."},"pilot_limits":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2},
 "climb":{"type":"boolean","default":true},"tap_lead":{"type":"number"},"infeed":{"type":"number"}}}}})
}

fn census(env: &mut Env, name: &str) -> Result<Vec<Bore>, String> {
    let args = Map::from_iter([("model".to_owned(), json!(name))]);
    let mut read = super::plan::floors(env, &args)?;
    serde_json::from_value(read["holes"].take()).map_err(|e| e.to_string())
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pilot {
    diameter: f64,
    finished_limits: [f64; 2],
    #[serde(default = "ream_default")]
    max_ream_stock_mm: f64,
}
fn ream_default() -> f64 {
    REAM_STOCK_MM
}
fn field<T: serde::de::DeserializeOwned>(a: &Map<String, Value>, key: &str) -> Result<T, String> {
    serde_json::from_value(a.get(key).ok_or_else(|| format!("missing {key}"))?.clone())
        .map_err(|e| format!("{key}: {e}"))
}
fn guard(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let seats: Vec<Seat> = field(a, "seats")?;
    let pilots: Vec<Pilot> = field(a, "pilots")?;
    if seats.is_empty() && pilots.is_empty() {
        return Err("no seats or pilots to check".into());
    }
    let holes = census(env, req_str(a, "model")?)?;
    let report = |r: Result<(), String>| json!({"offered":r.is_ok(),"reason":r.err()});
    Ok(
        json!({"seats":seats.iter().map(|s|report(s.check(&holes))).collect::<Vec<_>>(),
 "pilots":pilots.iter().map(|p|report(check_pilot(p.diameter,p.finished_limits,Some(p.max_ream_stock_mm)))).collect::<Vec<_>>()}),
    )
}
fn thread(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let model = req_str(a, "model")?;
    let ids: Vec<usize> = field(a, "holes")?;
    let spec: Thread = field(a, "print")?;
    let holes = census(env, model)?;
    let mut selected = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) {
            return Err(format!("duplicate bore {id}"));
        }
        selected.push(
            holes
                .get(*id)
                .ok_or_else(|| format!("no bore {id} in this pose"))?,
        );
    }
    let find = |name: &str| {
        model::find_by_name(&env.world, name)
            .and_then(|e| model::tool_of(&env.world, &e))
            .ok_or_else(|| format!("need document tool {name}"))
    };
    let d = req_str(a, "pilot_tool")?;
    let t = req_str(a, "cutter")?;
    let recipe = spec.recipe(&selected, &find(d)?, &find(t)?)?;
    Ok(json!({"recipe":recipe,"operations":[
 {"kind":recipe["pilot_kind"],"tool":d,"source":model,"params":recipe["pilot"]},
 {"kind":"thread","tool":t,"source":model,"params":recipe["finish"]}]}))
}

fn sink_schema() -> Value {
    json!({"type":"object","required":["model","print"],"properties":{
        "model":{"type":"string"},"hole":{"type":"integer","minimum":0},
        "print":{"type":"object","required":["pilot","mouth","surface_z","included_deg"]},
        "cutter":{"type":"object","required":["diameter","included_deg"],"properties":{
            "diameter":{"type":"number"},"included_deg":{"type":"number"},
            "tip":{"type":"number"},"flute":{"type":"number"},"stickout":{"type":"number"}}}}})
}
fn sink(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let holes = census(env, req_str(a, "model")?)?;
    let spec: camcraft_plan::sink::Demand = field(a, "print")?;
    let hole = if a.contains_key("hole") {
        let i: usize = field(a, "hole")?;
        Some(
            holes
                .get(i)
                .ok_or_else(|| format!("no bore {i} in this pose"))?,
        )
    } else {
        None
    };
    let cutter = if a.contains_key("cutter") {
        Some(field(a, "cutter")?)
    } else {
        None
    };
    spec.check(hole, cutter.as_ref())
}

mod reverse;
