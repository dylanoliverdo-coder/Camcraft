//! Provenance: use only a supplied tool at the required diameter.
use super::*;
impl Input {
    pub(super) fn available(&self, t: &Value) -> bool {
        let text = |field: &str| t[field].as_str().is_some_and(|s| !s.trim().is_empty());
        let d = &t["definition"];
        let identified = match t["source"].as_str() {
            Some("shop list") => text("inventory_ref"),
            Some("maker") => {
                text("maker")
                    && text("number")
                    && ["page", "cut_data_page"].iter().all(|k| {
                        t[*k]
                            .as_str()
                            .is_some_and(|s| s.starts_with("https://") && s.len() > 8)
                    })
            }
            _ => false,
        };
        identified
            && text("name")
            && d["material_group"] == self.metal
            && ["feed", "rpm", "diameter", "flute_len"]
                .iter()
                .all(|k| d[*k].as_f64().is_some_and(|v| v.is_finite() && v > 0.))
            && if d["kind"] == "drill" {
                d["tip_angle"].as_f64().is_some_and(|a| a > 0. && a <= 180.)
            } else {
                d["center_cutting"].is_boolean()
            }
    }
    pub(super) fn through_drill(&self, target: f64, limits: [f64; 2]) -> Option<(&str, f64)> {
        let pick = self
            .tools
            .iter()
            .filter_map(|t| {
                let d = &t["definition"];
                let diameter = d["diameter"].as_f64()?;
                let reach = self.stock[2]
                    + camcraft_motion::drilling::THROUGH_CLEAR
                    + point(diameter, d).ok()?;
                (self.available(t)
                    && d["kind"] == "drill"
                    && (limits[0]..=limits[1]).contains(&diameter)
                    && d["flute_len"].as_f64()? >= reach
                    && !t["max_depth_mm"].as_f64().is_some_and(|v| v < reach))
                .then_some((t, diameter))
            })
            .min_by(|(a, x), (b, y)| {
                (x - target)
                    .abs()
                    .total_cmp(&(y - target).abs())
                    .then((a["source"] != "shop list").cmp(&(b["source"] != "shop list")))
                    .then_with(|| a["name"].as_str().cmp(&b["name"].as_str()))
            })?;
        Some((pick.0["name"].as_str()?, pick.1))
    }
    pub(super) fn tool(&self, kind: &str, d: f64) -> R<&str> {
        let tool = self
            .tools
            .iter()
            .filter(|t| {
                t["definition"]["kind"] == kind
                    && t["definition"]["diameter"]
                        .as_f64()
                        .is_some_and(|v| close(v, d))
                    && matches!(t["source"].as_str(), Some("shop list" | "maker"))
            })
            .min_by_key(|t| {
                (
                    !self.available(t),
                    t["source"] != "shop list",
                    t["name"].as_str(),
                )
            })
            .ok_or_else(|| format!("missing {d:.4} mm {kind}: source not known"))?;
        tool["name"]
            .as_str()
            .ok_or_else(|| "tool record needs a name".into())
    }
}
impl Input {
    // Names route the recipe. The tool definition must establish the shape.
    pub(super) fn assign_mills(&self, p: &mut Plan) -> R<()> {
        // A recipe label is a role, never a tool identity. In particular a
        // 3-flute cutter must not be installed under a 4-flute catalogue ID.
        for op in p.front.iter_mut().chain(&mut p.back) {
            let pocket = op.get("pocket").is_some();
            let slot = op["kind"] == "slot";
            let outer = op["kind"] == "contour";
            let ring = op["kind"] == "bore" && op["tool"] == "Long outside";
            if !(slot || outer || pocket || ring) {
                continue;
            }
            let target = if slot { 6. } else { 8. };
            let bottom = if pocket {
                op["pocket"][4].as_f64()
            } else if ring {
                op["params"]["holes"]
                    .as_array()
                    .and_then(|holes| {
                        holes
                            .iter()
                            .map(|h| h["floor_z"].as_f64())
                            .collect::<Option<Vec<_>>>()
                    })
                    .and_then(|floors| floors.into_iter().min_by(f64::total_cmp))
            } else {
                op["params"]["bottom_z"].as_f64()
            };
            let depth = self.stock[2] - bottom.ok_or("mill floor not known")?;
            let pick = self
                .tools
                .iter()
                .filter(|row| {
                    let d = &row["definition"];
                    self.available(row)
                        && d["kind"] == "end_mill"
                        && d["corner_r"] == 0.
                        && d["diameter"].as_f64().is_some_and(|v| close(v, target))
                        && d["flute_len"].as_f64().is_some_and(|v| v >= depth)
                        && (outer && !pocket && !slot || d["center_cutting"] == true)
                })
                .min_by_key(|r| (r["source"] != "shop list", r["name"].as_str()));
            if let Some(row) = pick {
                op["tool"] = row["name"].clone();
            } else if pocket {
                return Err(format!(
                    "need {target} mm square centre cutting mill for pocket, reach {depth} mm"
                ));
            }
        }
        Ok(())
    }
    pub(super) fn validate_tools(&self, p: &Plan) -> R<Vec<Value>> {
        let mut buy = std::collections::BTreeMap::new();
        let mut definition = |name: &str| -> R<&Value> {
            let t = one(self.tools.iter().filter(|t| t["name"] == name), name)?;
            let text = |field: &str| {
                t[field]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| format!("{name}: {field} not known"))
            };
            match t["source"].as_str() {
                Some("shop list") => {
                    text("inventory_ref")?;
                }
                Some("maker") => {
                    for field in ["maker", "number", "page", "cut_data_page"] {
                        let v = text(field)?;
                        if field.ends_with("page") && !v.starts_with("https://") {
                            return Err(format!("{name}: need published {field}"));
                        }
                    }
                    buy.insert(name.to_owned(), t.clone());
                }
                _ => {
                    return Err(format!(
                        "{name}: source not known, need inventory or published maker record"
                    ));
                }
            }
            if let Some(max) = t["max_depth_mm"].as_f64() {
                if !max.is_finite() || max <= 0. {
                    return Err(format!("{name}: maximum reach not known"));
                }
            }
            if t["definition"]["material_group"] != self.metal {
                return Err(format!("{name}: cutting data not known for {}", self.metal));
            }
            Ok(&t["definition"])
        };
        for a in p.front.iter().chain(&p.back) {
            let names = if let Some(req) = a.get("thread") {
                vec![
                    req["pilot_tool"].as_str().ok_or("missing pilot")?,
                    req["cutter"].as_str().ok_or("missing thread mill")?,
                ]
            } else {
                vec![a["tool"].as_str().ok_or("missing tool")?]
            };
            for n in names {
                let d = definition(n)?;
                for field in ["flute_len", "feed", "rpm", "diameter"] {
                    if !d[field].as_f64().is_some_and(|v| v.is_finite() && v > 0.) {
                        return Err(format!("{n}: {field} not known"));
                    }
                }
                if let Some(req) = a.get("thread") {
                    let spec = &req["print"];
                    if req["pilot_tool"] == n && d["kind"] == "drill" {
                        let extra = point(d["diameter"].as_f64().ok_or("pilot diameter")?, d)?;
                        if extra > 0. && !spec["point_space_mm"].as_f64().is_some_and(|v| v > extra)
                        {
                            return Err(format!(
                                "{n}: confirm space for {extra:.4} mm point below full diameter"
                            ));
                        }
                        if d["flute_len"].as_f64().ok_or("pilot length")?
                            < spec["drill_depth"].as_f64().ok_or("pilot depth")? + extra
                        {
                            return Err(format!("{n}: short pilot flute"));
                        }
                    }
                }
                if d["kind"] != "drill" {
                    let centre = d["center_cutting"]
                        .as_bool()
                        .ok_or_else(|| format!("{n}: center_cutting not known"))?;
                    if !centre && (n == "Slot mill" || a.get("pocket").is_some()) {
                        return Err(format!("{n}: no centre cutting for entry"));
                    }
                }
                let mm = d["diameter"].as_f64().ok_or("missing cutting diameter")?;
                let ok = match n {
                    _ if a.get("pocket").is_some()
                        || a["kind"] == "contour"
                        || a["kind"] == "slot" =>
                    {
                        d["kind"] == "end_mill"
                            && d["corner_r"] == 0.
                            && close(mm, if a["kind"] == "slot" { 6. } else { 8. })
                            && (a["kind"] == "contour" || d["center_cutting"] == true)
                    }
                    _ if a["kind"] == "bore" => {
                        d["kind"] == "end_mill"
                            && d["corner_r"] == 0.
                            && d["center_cutting"] == true
                            && a["params"]["holes"].as_array().is_some_and(|holes| {
                                !holes.is_empty()
                                    && holes
                                        .iter()
                                        .all(|h| h["radius"].as_f64().is_some_and(|r| mm < 2. * r))
                            })
                    }
                    "Fine form" | "Coarse form" => {
                        d["kind"] == "thread_mill_single"
                            && d["tip_angle"] == 60.0
                            && d["pitch_min"].as_f64().is_some_and(|x| x > 0.)
                            && d["pitch"].as_f64().is_some_and(|x| x > 0.)
                    }
                    _ if a["kind"] == "2D Chamfer" => d["kind"] == "taper" && d["tip_angle"] == 90.,
                    _ if a["params"]["cycle"] == "ream" => d["kind"] == "reamer",
                    _ => {
                        d["kind"] == "drill"
                            && d["tip_angle"].as_f64().is_some_and(|a| a > 0. && a <= 180.)
                    }
                };
                if ok {
                    let flute = d["flute_len"].as_f64().ok_or("flute length")?;
                    let h = self.stock[2];
                    if let Some(holes) = a["params"]["holes"].as_array() {
                        for hole in holes {
                            let through = hole["through"] == true;
                            let tip = if d["kind"] == "drill" {
                                point(mm, d)?
                            } else {
                                0.
                            };
                            let reach = h - hole["floor_z"].as_f64().ok_or("floor")?
                                + tip
                                + if through {
                                    camcraft_motion::drilling::THROUGH_CLEAR
                                } else {
                                    0.
                                };
                            if self
                                .tools
                                .iter()
                                .find(|t| t["name"] == n)
                                .and_then(|t| t["max_depth_mm"].as_f64())
                                .is_some_and(|r| r < reach)
                            {
                                return Err(format!(
                                    "{n}: required reach {reach} mm exceeds maker limit"
                                ));
                            }
                            if flute < reach {
                                return Err(format!(
                                    "{n}: reach {flute} mm below required {reach} mm"
                                ));
                            }
                            if through
                                && (hole["xy"][1].as_f64().ok_or("position")?.abs()
                                    + hole["radius"]
                                        .as_f64()
                                        .ok_or("through radius")?
                                        .max(mm / 2.)
                                    + self.controls.parallel_width
                                    >= self.stock[1] / 2.)
                            {
                                return Err(format!("{n}: through cut intersects a parallel"));
                            }
                        }
                    } else if let Some(z) = a["params"]["bottom_z"]
                        .as_f64()
                        .or_else(|| a["pocket"][4].as_f64())
                    {
                        if flute < h - z {
                            return Err(format!(
                                "{n}: reach {flute} mm below required {} mm",
                                h - z
                            ));
                        }
                    }
                }
                if !ok || mm <= 0. {
                    return Err(format!(
                        "Confirm type, diameter, active length and profile for {n}"
                    ));
                }
            }
        }
        Ok(buy.into_values().collect())
    }
}

// Same full-diameter convention as motion::drilling::drill_point_length.
// Here the record is still JSON, before a native Tool has been admitted.
fn point(dia: f64, record: &Value) -> R<f64> {
    let a = record["tip_angle"]
        .as_f64()
        .filter(|a| *a > 0. && *a <= 180.)
        .ok_or("missing drill angle")?;
    Ok(if a == 180. {
        0.
    } else {
        dia * 0.5 / (a.to_radians() * 0.5).tan()
    })
}
