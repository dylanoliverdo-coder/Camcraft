//! Work on the part as a whole. Provenance: process-planning operation inventory.
//! A view is in work coordinates. Depths are in millimetres along the tool axis.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    axis: [f64; 3],
    top: f64,
    bottom: f64,
    stock_top: Option<f64>,
    outer: bool,
    edge_count: usize,
    stations: Vec<[f64; 3]>,
}

/// These are alternatives. Select only the required instances for a finished plan.
pub fn expand(views: &[View]) -> Result<Value, String> {
    let mut moves = Vec::new();
    for v in views {
        if !crate::table::aligned(v.axis, v.axis)
            || !v.top.is_finite()
            || !v.bottom.is_finite()
            || v.bottom >= v.top
            || v.stock_top.is_some_and(|z| !z.is_finite())
            || v.stations.iter().flatten().any(|x| !x.is_finite())
        {
            return Err("invalid work view".into());
        }
        let make = |kind: &str, label: &str, requires: &str, leaves: &str| {
            json!({
             "axis":v.axis,"kind":kind,"label":label,"requires":requires,"leaves":leaves
            })
        };
        if v.stock_top.is_none_or(|z| z > v.top) {
            let mut f = make(
                "face",
                "face top",
                "material above top plane",
                "top at model level",
            );
            f["depth_mm"] = json!(v.stock_top.map(|z| z - v.top));
            f["blind"] = json!(true);
            moves.push(f);
        }
        if v.outer {
            for (pass, need, leaves) in [
                (
                    "rough",
                    "side stock and finish allowance",
                    "outside wall with stock to finish",
                ),
                ("finish", "outside wall accessible", "wall on size"),
                (
                    "depth",
                    "accessible wall and stop depth",
                    "wall to specified depth",
                ),
            ] {
                let mut op = make("outline", &format!("outside {pass}"), need, leaves);
                op["pass"] = json!(pass);
                if pass == "finish" {
                    op["depth_mm"] = json!(v.stock_top.unwrap_or(v.top).max(v.top) - v.bottom);
                }
                moves.push(op);
            }
        }
        if v.edge_count > 0 {
            moves.push(make(
                "deburr",
                "break edges",
                "formed exposed edges and print note",
                "specified break on selected edges",
            ));
        }
        for &station in &v.stations {
            let mut op = make(
                "spot",
                "spot entrance",
                "undrilled station",
                "centred entry for drill",
            );
            op["center_mm"] = json!(station);
            op["blind"] = json!(true);
            moves.push(op);
        }
    }
    Ok(json!(moves))
}
