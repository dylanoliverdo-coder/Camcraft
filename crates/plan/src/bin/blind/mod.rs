//! Provenance: plan graph plate bench. All geometry in part mm, origin bottom centre.
use camcraft_plan::axial::Bore;
use serde::Deserialize;
use serde_json::{Value, json};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
mod cuts;
mod drawing;
mod holes;
mod recess;
#[cfg(test)]
mod tests;
type R<T> = Result<T, String>;
type Face = [f64; 10]; // x y radius low high span xmin ymin xmax ymax
#[derive(Deserialize)]
pub struct Input {
    stock: [f64; 3],
    metal: String,
    #[serde(rename = "box")]
    bounds: [f64; 6],
    faces: Vec<Face>,
    #[serde(default)]
    cones: Vec<[f64; 6]>,
    census: Vec<Bore>,
    #[serde(rename = "pockets")]
    _pockets: Vec<Value>,
    #[serde(default)]
    chains: Vec<Value>,
    #[serde(default)]
    drawing: String,
    /// Print reader output independent of the title-block layout. Each group
    /// points into the same placed B-rep as faces, never drawing coordinates.
    #[serde(default)]
    callouts: Vec<drawing::Indexed>,
    #[serde(default)]
    point_space_mm: Option<f64>,
    general: String,
    controls: Controls,
    tools: Vec<Value>,
}
#[derive(Deserialize, serde::Serialize)]
struct Controls {
    #[serde(default)]
    jaw_span_mm: Option<f64>,
    #[serde(default)]
    jaw_opening_mm: Option<f64>,
    grip: f64,
    parallel_width: f64,
    overlap: f64,
    relief: f64,
    ream_stock: f64,
    tip_band: f64,
    slot_step: f64,
    slot_fraction: f64,
}
#[derive(Default)]
struct Plan {
    front: Vec<Value>,
    back: Vec<Value>,
    work: Vec<Value>,
    questions: Vec<String>,
    used: Vec<usize>,
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}
fn one<T>(mut it: impl Iterator<Item = T>, what: &str) -> R<T> {
    let a = it.next().ok_or_else(|| format!("missing {what}"))?;
    if it.next().is_some() {
        return Err(format!("ambiguous {what}"));
    }
    Ok(a)
}
fn hole(x: f64, y: f64, d: f64, h: f64, z: f64) -> Value {
    json!({"xy":[x,y],"radius":d*0.5,"entry_z":h,"floor_z":z,"through":close(z,0.0),"stepped":false})
}
fn op(name: &str, kind: &str, tool: &str, params: Value) -> Value {
    json!({"name":name,"kind":kind,"tool":tool,"params":params,"source":"part"})
}
pub fn plan(t: Input) -> R<Value> {
    let [l, w, h] = t.stock;
    let c = &t.controls;
    if [l, w, h].iter().any(|n| *n <= 0.0)
        || !t
            .bounds
            .iter()
            .zip([-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h])
            .all(|(a, b)| close(*a, b))
    {
        return Err("Which prepared blank fits the bottom-centred solid?".into());
    }
    if !(c.parallel_width > 0.
        && c.grip > 0.
        && c.overlap > 0.
        && c.grip + c.overlap < h / 2.
        && c.relief > 0.
        && c.slot_step > 0.
        && c.slot_fraction > 0.
        && c.slot_fraction < 1.
        && c.tip_band >= 0.0)
    {
        return Err("Check grip, overlap, depth and cutter settings".into());
    }
    if !c
        .jaw_span_mm
        .is_some_and(|span| span >= l && span.is_finite())
        || !c
            .jaw_opening_mm
            .is_some_and(|span| span >= w && span.is_finite())
    {
        return Err(format!(
            "Confirm jaw span and opening for {l} by {w} mm stock"
        ));
    }
    let rows = drawing::rows(&t)?;
    let mut p = Plan::default();
    let outside: Vec<_> = t
        .faces
        .iter()
        .filter(|a| close(a[5], FRAC_PI_2) && close(a[3], 0.0) && close(a[4], h))
        .collect();
    if outside.len() != 4
        || !outside.iter().all(|a| {
            close(a[0].abs() + a[2], l / 2.0)
                && close(a[1].abs() + a[2], w / 2.0)
                && close(a[2], outside[0][2])
        })
    {
        return Err("Confirm the four outer corner radii".into());
    }
    let top = rows.iter().any(|r| {
        !r.back
            && (r.text.starts_with("POCKET")
                || r.text.contains("THRD")
                || r.text.contains("THRU")
                || r.text.contains("BOSS"))
    });
    if !top {
        return Err("Which face establishes the first hold?".into());
    }
    let bottom = h / 2. - c.overlap / 2.;
    p.front.push(op(
        "Outside",
        "contour",
        "Long outside",
        json!({"side":"outside","bottom_z":bottom}),
    ));
    p.back.push(op(
        "Reverse outside",
        "contour",
        "Long outside",
        json!({"side":"outside","bottom_z":bottom}),
    ));
    // A model-wide contour also runs down the internal walls. Pin the
    // outer boundary on the lower face so a blind slot cannot extend through.
    let opening = rows
        .iter()
        .find(|r| r.text.starts_with("OPEN SLOT (") && r.text.ends_with("THRU"));
    let split = opening.is_some();
    let outer = one(
        t.chains.iter().filter(|edge| {
            let falls = |key: &str, x: f64, y: f64| {
                [x, y, 0.].iter().enumerate().all(|(i, z)| {
                    edge["bounds"][key][i]
                        .as_f64()
                        .is_some_and(|a| close(a, *z))
                })
            };
            edge["closed"] == !split
                && edge["id"].is_string()
                && falls("min", -l / 2., -w / 2.)
                && falls("max", l / 2., w / 2.)
        }),
        "outside chain on the base",
    )?;
    let mut picks = vec![json!({"model":"part","id":outer["id"]})];
    if split {
        let slot = one(
            t.chains.iter().filter(|edge| {
                edge["closed"] == false
                    && edge["id"].is_string()
                    && edge["id"] != outer["id"]
                    && edge["bounds"]["min"][2] == 0.0
                    && edge["bounds"]["max"][2] == 0.0
                    && opening.is_some_and(|row| {
                        let (key, axis, wall) = if row.text.contains("(-X)") {
                            ("min", 0, -l / 2.)
                        } else if row.text.contains("(+Y)") {
                            ("max", 1, w / 2.)
                        } else if row.text.contains("(-Y)") {
                            ("min", 1, -w / 2.)
                        } else {
                            ("max", 0, l / 2.)
                        };
                        edge["bounds"][key][axis]
                            .as_f64()
                            .is_some_and(|v| close(v, wall))
                    })
            }),
            "open slot return",
        )?;
        picks.push(json!({"model":"part","id":slot["id"]}));
    }
    for op in p.front.iter_mut().chain(&mut p.back) {
        op["picks"] = json!(picks);
    }
    recess::plan(&t, &rows, &mut p)?;
    for row in rows.iter().filter(|r| !r.centres.is_empty()) {
        holes::plan(&t, row, &mut p).map_err(|e| format!("{}: {e}", row.tag))?;
    }
    if let Some((_, a)) = t
        .faces
        .iter()
        .enumerate()
        .find(|(i, a)| close(a[5], TAU) && !p.used.contains(i))
    {
        return Err(format!(
            "Which callout covers the cylinder at X{} Y{}?",
            a[0], a[1]
        ));
    }
    t.assign_mills(&mut p)?;
    let buy = t.validate_tools(&p)?;
    Ok(
        json!({"buy":buy,"first":"+Z","why":"Start on the drawing datum side with top work accessible, keep the lower band in plain jaws and overlap the outline after the flip.",
 "fixture":{"size":"6 in","jaws":"standard","grip":c.grip,"parallel_above":h-c.grip,"parallel_width":c.parallel_width,"flip_x":180,"second_offset":2},
 "metal":t.metal,"stock":t.stock,"controls":c,"work":p.work,"front":p.front,"back":p.back,"questions":p.questions}),
    )
}
