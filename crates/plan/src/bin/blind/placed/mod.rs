//! Placed operation choices for the existing job driver. No stand-alone toolpaths.
//! Provenance: orientation and grouping from script_plan, exit lengths from
//! camcraft_motion. Only the shared driver may generate and verify a job.
use serde::Deserialize;
use serde_json::{Value, json};
mod cutting;
#[cfg(test)]
mod tests;
pub(super) type Input = Value;

pub(super) fn plan(input: Input) -> Value {
    let result = match input["action"].as_str() {
        Some("side") => side(&input),
        Some("offer") => cutting::offer(&input),
        Some("travel") => travel(&input),
        _ => Err("need the active job, pose and fixtures, not a held flag"),
    };
    result.unwrap_or_else(|reason| json!({"question":reason,"planned":[]}))
}

fn side(req: &Value) -> Result<Value, &'static str> {
    let rows = req["orientations"].as_array().ok_or("need orientations")?;
    let mut fit = rows.iter().filter(|r| r["dx6_fits"] == true);
    let first = fit
        .next()
        .or_else(|| rows.first())
        .ok_or("no orientation")?;
    let tied = std::iter::once(first).chain(fit.filter(|r| {
        [
            "height_mm",
            "xy_mm",
            "flute_ok",
            "up_pct",
            "bot_pct",
            "round_faces_facing",
            "recommended_mode",
        ]
        .iter()
        .all(|k| first[*k] == r[*k])
    }));
    let i = req["index"].as_u64().ok_or("missing side index")?;
    let pick = tied
        .into_iter()
        .nth(i as usize)
        .ok_or("not a tied orientation")?;
    if !matches!(
        pick["axis"].as_str(),
        Some("+X" | "-X" | "+Y" | "-Y" | "+Z" | "-Z")
    ) {
        return Err("unknown setup side");
    }
    Ok(json!({"choice":pick}))
}
#[derive(Deserialize)]
struct Pose {
    pos: [f64; 3],
    rot: [f64; 4],
}
#[derive(Deserialize)]
struct Stock {
    min: [f64; 3],
    max: [f64; 3],
}
#[derive(Deserialize)]
struct Setup {
    active: String,
    census: String,
    name: String,
    side: String,
    placed_side: String,
    held: bool,
    pose: Pose,
    snapshot: Pose,
    stock: Stock,
    sizes: [f64; 3],
    mode: String,
    inside: bool,
    fixtures: Vec<Value>,
    faced: bool,
}
fn point(v: &Value) -> Result<[f64; 3], &'static str> {
    serde_json::from_value(v.clone()).map_err(|_| "missing fixture position")
}
fn positive(v: &Value) -> Result<f64, &'static str> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x > 0.)
        .ok_or("need positive dimension")
}
impl Setup {
    fn limit(&self) -> Result<f64, &'static str> {
        let b = &self.stock;
        if !self.held
            || !self.inside
            || self.active != "Setup1"
            || self.active != self.name
            || self.census != self.name
            || self.side != self.placed_side
            || !matches!(self.side.as_str(), "+X" | "-X" | "+Y" | "-Y" | "+Z" | "-Z")
        {
            return Err("stock, side, hold and census must share the active setup");
        }
        // The driver displays rounded components. Validate and use the saved quaternion.
        if !camcraft_geometry::geometry::is_unit_quat(self.snapshot.rot)
            || self
                .pose
                .pos
                .iter()
                .chain(&self.pose.rot)
                .zip(self.snapshot.pos.iter().chain(&self.snapshot.rot))
                .any(|(a, b)| (a - b).abs() > 1e-9)
        {
            return Err("model pose differs from saved setup");
        }
        use camcraft_geometry::geometry::{Point3, transform_point};
        let sign = if self.side.starts_with('-') { -1. } else { 1. };
        let axis = match self.side.as_bytes()[1] {
            b'X' => Point3::new(sign, 0., 0.),
            b'Y' => Point3::new(0., sign, 0.),
            _ => Point3::new(0., 0., sign),
        };
        let up = transform_point(axis, Point3::new(0., 0., 0.), self.snapshot.rot);
        if (up.z - 1.).abs() > 1e-9 {
            return Err("side not aligned to spindle");
        }
        if !self.faced {
            return Err("face the top first in this setup");
        }
        if (0..3)
            .any(|i| b.max[i] <= b.min[i] || (b.max[i] - b.min[i] - self.sizes[i]).abs() > 0.005001)
        {
            return Err("check stock bounds");
        }
        let mut jaw = None;
        let mut support = None;
        for item in &self.fixtures {
            let fix = &item["fixture"];
            if fix["setup"] != self.name || item["rotation"] != json!([0.0, 0.0, 0.0, 1.0]) {
                return Err("unsupported fixture placement");
            }
            let pos = point(&item["translation"])?;
            if let Some(v) = fix.get("vise").filter(|v| v.is_object()) {
                let opening = positive(&v["opening"])?;
                if jaw.is_some()
                    || opening > positive(&v["max_opening"])? + 1e-6
                    || (pos[1] - b.max[1]).abs() > 1e-5
                    || (pos[1] - opening - b.min[1]).abs() > 1e-5
                    || pos[0] < b.min[0]
                    || pos[0] > b.max[0]
                {
                    return Err("jaw placement not proved");
                }
                jaw = Some(pos[2] + positive(&v["jaw_height"])?);
            } else if fix["accessory"]["kind"] == "parallels" {
                let a = &fix["accessory"];
                if support.is_some()
                    || positive(&a["spacing"])? + 2. * positive(&a["thickness"])?
                        > b.max[1] - b.min[1] + 1e-6
                    || (pos[1] - (b.max[1] + b.min[1]) / 2.).abs() > 1e-5
                    || pos[0] < b.min[0]
                    || pos[0] > b.max[0]
                    || positive(&a["length"])? < positive(&a["thickness"])?
                {
                    return Err("check parallel placement");
                }
                support = Some(pos[2] + positive(&a["height"])?);
            } else {
                return Err("unrecognized fixture");
            }
        }
        let jaw = jaw.ok_or("vise missing")?;
        let base = support.ok_or("parallels missing")?;
        if (base - b.min[2]).abs() > 1e-5 || jaw <= base || jaw >= b.max[2] {
            return Err("stock does not sit on parallels inside jaws");
        }
        // Bound the entire jaw plane even between the bars. Keep the driver carrier intact.
        match self.mode.as_str() {
            "flush" => Ok(jaw),
            "carrier" => Ok(jaw.max(base + 8.)),
            _ => Err("unknown holding mode"),
        }
    }
}

fn travel(input: &Value) -> Result<Value, &'static str> {
    let s: Setup = serde_json::from_value(input["setup"].clone())
        .map_err(|_| "incomplete fixture or stock facts")?;
    let limit = s.limit()?;
    let result: Vec<_> = input["rows"]
        .as_array()
        .ok_or("missing hole rows")?
        .iter()
        .map(|r| cutting::travel(&s, limit, r).unwrap_or_else(|why| json!({"reason":why})))
        .collect();
    Ok(json!({"rows":result,"keep_above":limit}))
}
