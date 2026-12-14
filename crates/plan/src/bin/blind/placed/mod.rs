//! Placed, read-only planning from the existing drafter's setup and census.
//! These requests never post. Stock preparation is separate from access to a hole.
use camcraft_plan::axial::Bore;
use serde::Deserialize;
use serde_json::{Value, json};
mod cutting;

#[derive(Deserialize)]
pub(super) struct Input {
    #[serde(rename = "box")]
    bounds: [f64; 6],
    stock: [f64; 3],
    setup_stock: Option<Bounds>,
    held: bool,
    metal: String,
    metal_source: String,
    census: Vec<Bore>,
    cutters: Vec<cutting::Cutter>,
    point_room: Vec<Option<f64>>,
    breakout: f64,
    metric_mills: Vec<f64>,
    bore_step: f64,
}
#[derive(Deserialize)]
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
}

fn stock_work(input: &Input) -> Result<Value, &'static str> {
    let b = input
        .setup_stock
        .as_ref()
        .ok_or("missing setup stock position")?;
    let mut prep = Vec::new();
    for i in 0..3 {
        let (a, z) = (input.bounds[i], input.bounds[i + 3]);
        let (lo, hi) = (b.min[i], b.max[i]);
        // Memo stock sizes are displayed to hundredths of a millimetre.
        if hi <= lo || a >= z || (hi - lo - input.stock[i]).abs() > 0.005001 {
            return Err("check blank size and placement");
        }
        if a < lo - 1e-5 || z > hi + 1e-5 {
            return Err("part stands outside the declared blank");
        }
        for (side, excess) in [("-", a - lo), ("+", hi - z)] {
            if excess > 1e-5 {
                prep.push(json!({"side":format!("{side}{}",["X","Y","Z"][i]),
                       "allowance_mm":excess,"requires":if i==2{"face"}else{"outside"},
                       "status":"stock to remove, no path yet"}));
            }
        }
    }
    Ok(json!(prep))
}
pub(super) fn plan(input: Input) -> Value {
    let prep = stock_work(&input);
    let hold = if !input.held {
        Some("need a checked vise and parallels")
    } else {
        prep.as_ref().err().copied()
    };
    let mut planned = Vec::new();
    let mut missing = Vec::new();
    for (i, h) in input.census.iter().enumerate() {
        let op = if h.entry_z <= h.floor_z || h.radius <= 0. {
            Err("invalid hole dimensions")
        } else if !h.recognized {
            Err("census not recognized")
        } else if let Some(reason) = hold {
            Err(reason)
        } else {
            cutting::choose(&input, i, h)
        };
        match op {
            Ok(row) => planned.push(row),
            Err(reason) => missing.push(json!({"index":i,"reason":reason})),
        }
    }
    let buy: Vec<_> = planned
        .iter()
        .filter(|p| p["tool"]["status"] != "at the shop")
        .map(|p| &p["tool"])
        .collect();
    let stop = hold
        .or_else(|| missing.first().and_then(|m| m["reason"].as_str()))
        .unwrap_or("verify stock preparation and whole job");
    json!({"ready":false,"buy":buy,"pending":["blank preparation and feature access","confirm diameters and thread or fit requirements from print","settle catalogue items, assembly projections, rates and machine limits","check each rapid, breakthrough, carrier and fixture in complete job"],"tool_states":["at the shop","to buy","standard size, maker open","special"],"question":stop,"preparation":prep.ok(),"metal":input.metal,
        "metal_source":input.metal_source,"planned":planned,"missing":missing})
}
