//! Provenance: use only a supplied tool at the required diameter.
use super::*;
impl Input {
    pub(super) fn tool(&self, kind: &str, d: f64) -> R<&str> {
        let tool = one(
            self.tools.iter().filter(|t| {
                t["definition"]["kind"] == kind
                    && t["definition"]["diameter"]
                        .as_f64()
                        .is_some_and(|v| close(v, d))
            }),
            &format!("{d:.4} mm {kind}"),
        )?;
        tool["name"]
            .as_str()
            .ok_or_else(|| "tool record needs a name".into())
    }
}
impl Input {
    // Names route the recipe. The tool definition must establish the shape.
    pub(super) fn validate_tools(&self, p: &Plan) -> R<()> {
        let definition = |name: &str| -> R<&Value> {
            let t = one(self.tools.iter().filter(|t| t["name"] == name), name)?;
            if !matches!(t["source"].as_str(), Some("tool list" | "released table")) {
                return Err(format!(
                    "{name}: source not known, need a tool list or released table"
                ));
            }
            Ok(&t["definition"])
        };
        for a in p.front.iter().chain(&p.back) {
            let names = if a.get("pocket").is_some() {
                vec!["EM-0800-4FL"]
            } else if let Some(req) = a.get("thread") {
                vec![
                    req["pilot_tool"].as_str().ok_or("missing pilot")?,
                    req["cutter"].as_str().ok_or("missing thread mill")?,
                ]
            } else {
                vec![a["tool"].as_str().ok_or("missing tool")?]
            };
            for n in names {
                let d = definition(n)?;
                for field in ["flute_len", "feed"] {
                    if !d[field].as_f64().is_some_and(|v| v.is_finite() && v > 0.) {
                        return Err(format!("{n}: {field} not known"));
                    }
                }
                let centre = d["center_cutting"]
                    .as_bool()
                    .ok_or_else(|| format!("{n}: center_cutting not known"))?;
                if !centre
                    && (d["kind"] == "drill" || n == "Slot mill" || a.get("pocket").is_some())
                {
                    return Err(format!("{n}: no centre cutting for entry"));
                }
                let mm = d["diameter"].as_f64().ok_or("missing cutting diameter")?;
                let ok = match n {
                    "Slot mill" | "Long outside" | "EM-0800-4FL" => {
                        d["kind"] == "end_mill"
                            && d["corner_r"] == 0.0
                            && close(mm, if n == "Slot mill" { 6. } else { 8. })
                    }
                    "Fine form" | "Coarse form" => {
                        d["kind"] == "thread_mill_single"
                            && d["tip_angle"] == 60.0
                            && d["pitch_min"].as_f64().is_some_and(|x| x > 0.)
                            && d["pitch"].as_f64().is_some_and(|x| x > 0.)
                    }
                    _ if a["kind"] == "2D Chamfer" => d["kind"] == "taper" && d["tip_angle"] == 90.,
                    _ if a["params"]["cycle"] == "ream" => d["kind"] == "reamer",
                    _ => d["kind"] == "drill" && d["tip_angle"] == 180.,
                };
                if !ok || mm <= 0. {
                    return Err(format!(
                        "Confirm type, diameter, active length and profile for {n}"
                    ));
                }
            }
        }
        Ok(())
    }
}
