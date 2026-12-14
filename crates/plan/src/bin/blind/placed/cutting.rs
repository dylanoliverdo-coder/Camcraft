//! Operation policy, in mm. The macro still owns the installed cutter definition.
use super::*;
use camcraft_motion::drilling::THROUGH_CLEAR;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Tool {
    name: String,
    kind: String,
    d: f64,
    flute: Option<f64>,
    source: String,
    #[serde(default)]
    request: bool,
}
#[derive(Deserialize)]
struct Target {
    d: f64,
    reach: f64,
    band: Option<[f64; 2]>,
    flat: bool,
    #[serde(default)]
    pilot: bool,
}
fn select<'a>(h: &Target, tools: &'a [Tool]) -> Result<(&'a Tool, &'static str), &'static str> {
    // The 0.05 mm script search band is an assumption, never a print tolerance.
    let [lo, hi] = h.band.unwrap_or([h.d - 0.05, h.d + 0.05]);
    if lo <= 0. || lo > hi || h.reach <= 0. || h.d <= 0. || h.flat && h.pilot {
        return Err("invalid depth or band");
    }
    let valid = |t: &&Tool| t.d > 0. && !t.name.is_empty() && !t.source.is_empty();
    let drills = tools.iter().filter(valid).filter(|t| t.kind == "drill");
    let fits = |t: &&Tool| {
        if h.pilot {
            t.d < lo - 1e-9
        } else {
            t.d >= lo - 1e-9 && t.d <= hi + 1e-9
        }
    };
    if !h.flat {
        let mut matches: Vec<_> = drills.clone().filter(fits).collect();
        matches.sort_by(|a, b| {
            let rank = |t: &Tool| (!t.flute.is_some_and(|l| l >= h.reach), t.request);
            let dist = |t: &Tool| {
                if h.pilot {
                    lo - t.d
                } else {
                    (t.d - (lo + hi) / 2.).abs()
                }
            };
            let cmp = dist(a).total_cmp(&dist(b));
            if h.pilot {
                cmp.then(rank(a).cmp(&rank(b)))
            } else {
                rank(a).cmp(&rank(b)).then(cmp)
            }
        });
        if let Some(t) = matches.first() {
            return Ok((
                t,
                if h.pilot {
                    "nearest pilot below finish band"
                } else {
                    "drill in size band"
                },
            ));
        }
        if h.pilot {
            return Err("no pilot below finish band");
        }
    }
    let why = if h.flat {
        "flat bottom"
    } else if drills.clone().all(|t| t.d < lo) {
        "above listed drill range"
    } else {
        "no listed drill in band"
    };
    let t = tools
        .iter()
        .filter(valid)
        .filter(|t| t.kind == "bore" && t.d <= 0.85 * h.d && t.flute.is_some_and(|l| l >= h.reach))
        .max_by(|a, b| a.d.total_cmp(&b.d))
        .ok_or("need a suitable drill or reachable boring tool")?;
    Ok((t, why))
}
pub(super) fn offer(input: &Value) -> Result<Value, &'static str> {
    let tools: Vec<Tool> =
        serde_json::from_value(input["tools"].clone()).map_err(|_| "need tool table")?;
    let targets: Vec<Target> = serde_json::from_value(input["targets"].clone())
        .map_err(|_| "need placed sizes and depths")?;
    let mut choices = vec![];
    let mut ops = vec![];
    let mut requests = BTreeMap::new();
    for (i, h) in targets.iter().enumerate() {
        let (t, why) = match select(h, &tools) {
            Ok(pair) => pair,
            Err(reason) => {
                choices.push(json!({"index":i,"reason":reason}));
                continue;
            }
        };
        let short = !t.flute.is_some_and(|l| l >= h.reach);
        let buy = t.request || short;
        let name = match t.flute {
            None => format!("{} (confirm point and flute length)", t.name),
            Some(_) if short => format!("long series {} (confirm point and flute)", t.name),
            _ => t.name.clone(),
        };
        if buy {
            let row = requests.entry(name.clone()).or_insert((0, 0_f64));
            row.0 += 1;
            row.1 = row.1.max(h.reach);
        } else if !ops.iter().any(|v: &Value| v["tool"] == t.name) {
            ops.push(json!({"kind":t.kind,"tool":t.name}));
        }
        choices.push(
            json!({"index":i,"kind":t.kind,"tool":name,"reason":why,"request":buy,"source":t.source,
        "assumed":h.band.is_none()||buy,"diameter":t.d,"flute":t.flute}),
        );
    }
    let buy:Vec<_>=requests.into_iter().map(|(name,(n,reach))|
   json!({"tool":name,"holes":n,"minimum_to_floor_mm":reach,"assumed":true,"check":"add point and exit before choosing flute"})).collect();
    Ok(json!({"planned":ops,"choices":choices,"buy":buy}))
}

#[derive(Deserialize)]
struct Motion {
    xy: [f64; 2],
    entry: f64,
    floor: f64,
    diameter: f64,
    flute: f64,
    through: bool,
    section: String,
    point_allowed: bool,
    pad: bool,
    air: f64,
    angle: f64,
    kind: String,
    breakout: f64,
}
pub(super) fn travel(s: &Setup, limit: f64, row: &Value) -> Result<Value, &'static str> {
    let h: Motion = serde_json::from_value(row.clone())
        .map_err(|_| "need complete point, exit and tool facts")?;
    let b = &s.stock;
    if h.entry <= h.floor
        || h.diameter <= 0.
        || h.entry > b.max[2] + 1e-6
        || h.xy
            .iter()
            .enumerate()
            .any(|(i, v)| *v - h.diameter / 2. <= b.min[i] || *v + h.diameter / 2. >= b.max[i])
    {
        return Err("outside blank or unknown hole");
    }
    let drill = h.kind == "drill";
    if (!drill && h.kind != "bore") || !(1.0..=180.).contains(&h.angle) || h.breakout < 0. {
        return Err("unknown cycle, angle or breakout");
    }
    let point = if drill && h.angle < 180. {
        h.diameter / 2. / (h.angle / 2.).to_radians().tan()
    } else {
        0.
    };
    let (run, reason) = match (h.section.as_str(), h.through) {
        ("really blind", false) if point == 0. || (h.point_allowed && h.pad) => {
            (point, "blind full diameter, no breakthrough")
        }
        ("really blind", false) => {
            return Err("blind point needs print permission and supporting metal");
        }
        ("opens below", declared) => {
            if drill && declared && (h.breakout - THROUGH_CLEAR).abs() > 1e-8 {
                return Err("through cycle travel changed");
            }
            let extra = h.breakout;
            if h.air + 1e-8 < point + extra {
                return Err("exit sweep not empty");
            }
            (
                point + extra,
                if declared {
                    "declared through exit"
                } else {
                    "checked local opening"
                },
            )
        }
        ("opens partly", _) => return Err("partial opening, inspect seat"),
        _ => return Err("recognition conflicts with floor or floor unknown"),
    };
    let tip = h.floor - run;
    if tip <= limit + 0.001 {
        return Err("jaw, parallel or carrier below hole, use other side or spacer");
    }
    if b.max[2] - tip > h.flute {
        return Err("need long series tool or other side");
    }
    // The native through cycle already adds its point and breakout once.
    Ok(
        json!({"tip":tip,"floor_z":if drill&&!h.through{tip}else{h.floor},"reason":reason,"point":point}),
    )
}
