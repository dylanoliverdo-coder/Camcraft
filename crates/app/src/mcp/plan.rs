//! Provenance: read-only process evidence using the same world holes as detect_holes.
use super::{pick::req_model, tools::req_str};
use crate::{
    model,
    operation::{self, SrcRef},
    script::Env,
    setup, step_source,
};
mod memo;

pub(super) fn clear_document() {
    memo::clear();
}
use serde_json::{Map, Value, json};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    xy: [f64; 2],
    radius: f64,
    entry_z: f64,
    floor_z: f64,
    through: bool,
    #[serde(default)]
    stepped: bool,
}

pub(super) fn schema() -> Value {
    json!({"type":"object","properties":{"model":{"type":"string"},
    "sections":{"type":"array","maxItems":512,"description":"Optional world-mm bore sections from a previous census. Tests sections, not recognition.",
    "items":{"type":"object","properties":{"xy":{"type":"array","items":{"type":"number"},"minItems":2,"maxItems":2},
    "radius":{"type":"number"},"entry_z":{"type":"number"},"floor_z":{"type":"number"},"through":{"type":"boolean"},"stepped":{"type":"boolean"}},
    "required":["xy","radius","entry_z","floor_z","through"],"additionalProperties":false}}},"required":["model"],"additionalProperties":false})
}

pub(super) fn floors(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(args, "model")?;
    let e = req_model(env, name)?;
    let world = &env.world;
    let setup = setup::active(world).ok_or("need an active setup")?;
    if Some(&setup) != setup::first(world).as_ref()
        || setup::def_of(world, &setup)
            .ok_or("unknown setup")?
            .part_alignment
            .is_some()
    {
        return Err("floor readings require the first unindexed setup".into());
    }
    let step = step_source::of(world, &e).ok_or("need the original STEP solid")?;
    let pose = model::transform_of(world, &e).ok_or("model placement unavailable")?;
    let src = SrcRef::Entity(name.to_owned());
    let mut detected = operation::detect_hole_groups(world, Some(&setup), &src)?
        .into_iter()
        .flat_map(|g| g.holes)
        .collect::<Vec<_>>();
    let mut mouths = Vec::new();
    if detected.iter().any(|h| h.stepped) {
        let rings =
            operation::counterbores_of(world, Some(&setup), &src).map_err(|e| e.to_string())?;
        let mut shoulders = Vec::new();
        for h in detected.iter_mut().filter(|h| h.stepped) {
            // The operation detector folds a coaxial stack to the minimum
            // radius with the overall entry height. A top counterbore has
            // another local floor, distinct from the exit of the pilot.
            let mut candidates = rings.iter().filter(|r| {
                r.at_mouth
                    && (r.xy.x - h.xy.x).abs() <= 1e-5
                    && (r.xy.y - h.xy.y).abs() <= 1e-5
                    && (r.hole_radius - h.radius).abs() <= 1e-5
                    && (r.entry_z - h.entry_z).abs() <= 1e-5
                    && r.floor_z > h.floor_z
                    && r.floor_z < h.entry_z
            });
            if let Some(r) = candidates.next().filter(|_| candidates.next().is_none()) {
                shoulders.push(crate::drilling::Hole {
                    xy: r.xy,
                    radius: r.radius,
                    entry_z: r.entry_z,
                    floor_z: r.floor_z,
                    through: false,
                    stepped: true,
                });
                h.entry_z = r.floor_z;
            }
        }
        mouths = shoulders.clone();
        detected.extend(shoulders);
    }
    let holes = if let Some(rows) = args.get("sections") {
        if !rows.as_array().is_some_and(|v| v.len() <= 512) {
            return Err("expected at most 512 sections".into());
        }
        serde_json::from_value::<Vec<Section>>(rows.clone())
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|s| crate::drilling::Hole {
                xy: crate::geo2d::Point2::new(s.xy[0], s.xy[1]),
                radius: s.radius,
                entry_z: s.entry_z,
                floor_z: s.floor_z,
                through: s.through,
                stepped: s.stepped,
            })
            .collect::<Vec<_>>()
    } else {
        detected.clone()
    };
    let mut rows = Vec::new();
    let (readings, measures) = memo::read(step, pose.pos, pose.rot, &holes);
    for (h, mut read) in holes.iter().zip(readings) {
        // A supplied flag alone cannot prove that a bore exists here.
        let confirmed = detected.iter().any(|d| {
            d.through == h.through
                && [
                    (d.xy.x - h.xy.x),
                    (d.xy.y - h.xy.y),
                    d.radius - h.radius,
                    d.floor_z - h.floor_z,
                    d.entry_z - h.entry_z,
                ]
                .iter()
                .all(|x| x.abs() <= 1e-5)
        });
        if !confirmed && read.floor == "through" {
            read.floor = "opens below";
            read.reason = "empty section only; no matching through bore in this pose".into();
        }
        rows.push(
            json!({"mouth":confirmed && mouths.iter().any(|m|m.xy==h.xy && m.radius==h.radius && m.entry_z==h.entry_z && m.floor_z==h.floor_z),"recognized":confirmed,"xy":[h.xy.x,h.xy.y],"radius":h.radius,"entry_z":h.entry_z,
            "floor_z":h.floor_z,"through":h.through,"stepped":h.stepped,
            "floor":read.floor,"reason":read.reason}),
        );
    }
    Ok(
        json!({"model":name,"source":if args.contains_key("sections"){"requested sections"}else{"detected"},"frame":"world","units":"mm","holes":rows,
        "solid":measures.map(|(area,volume)| json!({"area_estimate_mm2":area,"volume_mm3":volume}))}),
    )
}

// The stdio server owns one session. There is no separate close_project verb.
impl Drop for super::Server {
    fn drop(&mut self) {
        clear_document();
    }
}
