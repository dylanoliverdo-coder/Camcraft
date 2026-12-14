//! Provenance: printed size limits tied to exact coaxial STEP bands.
use super::{drawing::Row, *};

fn band(row: &Row, word: &str, tol: Option<&str>, size: f64) -> R<[f64; 2]> {
    let b = row.limits(word, tol)?;
    if size < b[0] - 0.05 || size > b[1] + 0.05 {
        return Err(format!(
            "STEP {size} mm lies outside drawing {:.6}..{:.6} mm. Which governs?",
            b[0], b[1]
        ));
    }
    Ok(b)
}
fn aim(size: f64, b: [f64; 2]) -> f64 {
    if (b[0]..=b[1]).contains(&size) {
        size
    } else {
        (b[0] + b[1]) / 2.
    }
}
fn target(a: &Face, x: f64, y: f64) -> bool {
    close(a[5], TAU) && close(a[0], x) && close(a[1], y)
}
pub(super) fn plan(t: &Input, row: &Row, p: &mut Plan) -> R<()> {
    let h = t.stock[2];
    let mut group = vec![];
    let mut taps = vec![];
    let mut cone_ids = vec![];
    let mut prior = None;
    let mut limits = [0.; 2];
    let mut size = 0.;
    let mut steps = vec![];
    let mut thread = None;
    let mut angle = 0.;
    let mut mouth = 0.;
    let body = row.text.replace(',', "");
    let words: Vec<_> = body.split_whitespace().collect();
    for &[u, v] in &row.centres {
        let eps = if row.scale > 1. { 0.012701 } else { 0.005001 };
        let mut walls: Vec<_> = t
            .faces
            .iter()
            .enumerate()
            .filter(|(_, a)| close(a[5], TAU) && (a[0] - u).abs() <= eps && (a[1] - v).abs() <= eps)
            .collect();
        walls.sort_by(|a, b| a.1[2].total_cmp(&b.1[2]));
        let &(_, a) = walls
            .first()
            .ok_or_else(|| format!("no cylinder at datum point ({u:.4},{v:.4})"))?;
        let [x, y, r, low, high, ..] = *a;
        for &(i, w) in &walls {
            if !target(w, x, y) || p.used.contains(&i) {
                return Err("centre is ambiguous or assigned twice".into());
            }
            p.used.push(i);
        }
        size = 2. * r;
        let mut next = vec![];
        let mut values = vec![size];
        let mut through = true;
        match words.as_slice() {
            ["DIA", d, "THRU", "CBORE", "DIA", b, "x", dep, "DP"] if walls.len() == 2 => {
                limits = band(row, d, None, size)?;
                let s = walls[1].1;
                let depth = if row.back { s[4] } else { h - s[3] };
                if !(if row.back {
                    close(s[3], 0.0) && close(low, depth) && close(high, h)
                } else {
                    close(s[4], h) && close(high, s[3]) && close(low, 0.0)
                }) {
                    return Err("confirm which side opens into the wide seat".into());
                }
                let wide = band(row, b, None, 2. * s[2])?;
                row.same(dep, depth)?;
                next.push((aim(2. * s[2], wide), depth));
            }
            ["DIA", d, tol, "THRU"] | ["DIA", d, tol, "REAM", "THRU"]
                if walls.len() == 1 && close(low, 0.0) && close(high, h) && !row.back =>
            {
                limits = band(row, d, Some(tol), size)?;
            }
            ["DIA", d, "THRU", "CSINK", "DIA", b, "x", deg, "DEG"]
                if walls.len() == 1 && close(low, 0.0) && !row.back =>
            {
                limits = band(row, d, None, size)?;
                let a = one(
                    t.cones.iter().filter(|f| close(f[0], x) && close(f[1], y)),
                    "conical mouth",
                )?;
                mouth = a[4];
                angle = deg.parse().map_err(|_| "seat angle")?;
                band(row, b, None, mouth)?;
                if !close(a[5], angle)
                    || !close(a[2], high)
                    || !close(a[3], h)
                    || !close(
                        mouth - size,
                        2. * (h - high) * (angle.to_radians() / 2.0).tan(),
                    )
                {
                    return Err("confirm the actual countersink angle and intersection".into());
                }
                values.extend([mouth, angle]);
                if close(angle, 90.0) {
                    let chain = one(
                        t.chains.iter().filter(|s| {
                            let at = |k: &str, i: usize, z| {
                                s["bounds"][k][i].as_f64().is_some_and(|a| close(a, z))
                            };
                            s["closed"] == true
                                && at("min", 0, x - r)
                                && at("min", 1, y - r)
                                && at("max", 0, x + r)
                                && at("max", 1, y + r)
                                && at("min", 2, high)
                                && at("max", 2, high)
                        }),
                        "pilot/cone edge",
                    )?;
                    cone_ids.push(json!({"model":"part","id":chain["id"]}));
                }
            }
            [
                "STEPPED",
                "BORE",
                tol,
                "DIA",
                dia1,
                "x",
                dep1,
                "DP",
                "/",
                "DIA",
                dia2,
                "x",
                dep2,
                "DP",
                "/",
                "DIA",
                d,
                "THRU",
            ] if walls.len() == 3 && !row.back && close(low, 0.0) => {
                let tol = Some(tol.trim_matches(['(', ')', ':']));
                limits = band(row, d, tol, size)?;
                let mut entry = h;
                for (w, dia, dep) in [(walls[2].1, dia1, dep1), (walls[1].1, dia2, dep2)] {
                    if !close(w[4], entry) {
                        return Err("step does not meet preceding ring".into());
                    }
                    let wide = band(row, dia, tol, w[2] * 2.0)?;
                    row.same(dep, h - w[3])?;
                    next.push((aim(2. * w[2], wide), h - w[3]));
                    entry = w[3];
                }
                if !close(entry, high) {
                    return Err("step does not meet pilot".into());
                }
            }
            _ if walls.len() == 1 && !row.back && low > 0. && body.contains(" THRD DP ") => {
                let (label, rest) = body.split_once(" THRD DP ").ok_or("class and hand")?;
                let fields: Vec<_> = rest.split_whitespace().collect();
                let [full, "DRILL", d, "x", depth, "FULL-DIA"] = fields.as_slice() else {
                    return Err("need a full diameter and thread depth".into());
                };
                let length = high - low;
                let full_depth = length - t.controls.relief;
                row.same(depth, length)?;
                row.same(full, full_depth)?;
                limits = band(row, d, None, size)?;
                let (ix, _) = one(
                    t.census.iter().enumerate().filter(|(_, m)| {
                        m.recognized
                            && m.floor == "really blind"
                            && close(m.xy[0], x)
                            && close(m.xy[1], y)
                            && close(m.entry_z, high)
                            && close(m.floor_z, low)
                            && close(m.radius, r)
                    }),
                    "blind hole in native census",
                )?;
                taps.push(ix);
                through = false;
                values.extend([length, full_depth]);
                thread = Some(
                    json!({"callout":label,"thread_depth":full_depth,"drill_depth":length,"pilot_limits":limits,"point_space_mm":t.point_space_mm}),
                );
            }
            _ => {
                return Err(format!(
                    "confirm the side, stack and callout for {} at ({x},{y})",
                    row.text
                ));
            }
        }
        if size < limits[0] || size > limits[1] {
            let middle = (limits[0] + limits[1]) / 2.;
            p.work.push(json!({"tag":row.tag,"instruction":"Print governs. Aim at mid-limit.","target_mm":middle,"model_mm":size}));
            size = middle;
        }
        values.extend(next.iter().flat_map(|(d, z)| [*d, *z]));
        if prior.replace(values.clone()).is_some_and(|v: Vec<f64>| {
            v.len() != values.len() || !v.iter().zip(&values).all(|(a, b)| close(*a, *b))
        }) {
            return Err("group members have different sizes".into());
        }
        steps = next;
        group.push([x, y]);
        p.work.push(json!({"tag":row.tag,"print":row.text,"back":row.back,"axis":[x,y],"bands":walls.iter().map(|(_,f)|&f[..5]).collect::<Vec<_>>(),"limits":limits,"through":through,"seat":[mouth,angle]}))
    }
    let ordinary = thread.is_none() && !row.text.contains("REAM");
    let direct = ordinary.then(|| t.through_drill(size, limits)).flatten();
    let fallback = if ordinary && direct.is_none() {
        t.tools
            .iter()
            .filter(|r| {
                let d = &r["definition"];
                t.available(r)
                    && d["kind"] == "end_mill"
                    && d["corner_r"] == 0.
                    && d["center_cutting"] == true
                    && d["diameter"]
                        .as_f64()
                        .is_some_and(|v| v > size / 2. && v < size)
                    && d["flute_len"]
                        .as_f64()
                        .is_some_and(|v| v >= h + camcraft_motion::drilling::THROUGH_CLEAR)
            })
            .filter_map(|r| r["name"].as_str())
            .min()
    } else {
        None
    };
    let drill = if let Some((name, d)) = direct {
        if !close(d, size) {
            p.work
                .push(json!({"tag":row.tag,"target_mm":size,"drill_mm":d,"limits":limits}));
        }
        size = d;
        name
    } else if row.text.contains("REAM") {
        ""
    } else {
        if let Some(mill) = fallback {
            mill
        } else {
            t.tool("drill", size)?
        }
    };
    if let Some(spec) = thread {
        let cutter = if size < 6. {
            "Fine form"
        } else {
            "Coarse form"
        };
        p.front.push(json!({"thread":{"holes":taps,"model":"part","cutter":cutter,"pilot_tool":drill,"print":spec}}));
        return Ok(());
    }
    let holes = |d: f64, z: f64, back: bool| {
        group
            .iter()
            .map(|[x, y]| hole(*x, if back { -y } else { *y }, d, h, h - z))
            .collect::<Vec<_>>()
    };
    if row.text.contains("REAM") {
        let d = size - t.controls.ream_stock;
        camcraft_plan::axial::pilot(d, limits)?;
        p.front.push(op(
            "Pilot for ream",
            "drill",
            t.tool("drill", d)?,
            json!({"holes":holes(d,h,false)}),
        ));
        p.front.push(op(
            "Size dowels",
            "drill",
            t.tool("reamer", size)?,
            json!({"holes":holes(size,h,false),"cycle":"ream"}),
        ));
    } else {
        p.front.push(op(
            &format!(
                "{} {}",
                if fallback.is_some() {
                    "Bore to size, no drill"
                } else {
                    "Through"
                },
                row.tag
            ),
            if fallback.is_some() { "bore" } else { "drill" },
            drill,
            json!({"holes":holes(size,h,false)}),
        ));
    }
    for (i, (d, z)) in steps.into_iter().enumerate() {
        p.work
            .push(json!({"tag":row.tag,"ring":i,"target_mm":d,"depth_mm":z}));
        let label = if row.back {
            "Back rings".to_string()
        } else {
            format!("Ring {} {i}", row.tag)
        };
        let ops = if row.back { &mut p.back } else { &mut p.front };
        ops.push(op(
            &label,
            "bore",
            "Long outside",
            json!({"holes":holes(d,z,row.back)}),
        ));
    }
    if mouth > 0. {
        let land = (mouth - size) / 2.;
        let tip = t.controls.tip_band;
        let cutter = t
            .tools
            .iter()
            .find(|a| {
                let d = &a["definition"];
                t.available(a)
                    && d["kind"] == "taper"
                    && d["tip_angle"] == 90.0
                    && d["corner_r"] == 0.0
                    && d["diameter"].as_f64().is_some_and(|x| x / 2. > land + tip)
                    && d["flute_len"].as_f64().is_some_and(|x| x > land + tip)
            })
            .and_then(|a| a["name"].as_str());
        if !close(angle, 90.0) || cutter.is_none() || tip >= size / 2. || h <= land + tip {
            p.questions.push(format!("{}: supply a measured {angle} degree cutter for {mouth:.3} mm mouth over {size:.3} mm pilot. No matched bench tool.",row.tag));
        } else {
            let mut cut = op(
                "Conical seats",
                "2D Chamfer",
                cutter.ok_or("no sharp cone")?,
                json!({"side":"inside","width":land,"angle_deg":45.0,"top_z":h,"clearance_z":h+12.0,"minimum_cone_radius":tip}),
            );
            cut["picks"] = json!(cone_ids);
            p.front.push(cut);
        }
    }
    Ok(())
}
