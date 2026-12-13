//! Concrete, prefix-only planning options. Provenance: local process-plan graph.
//! Intent and observed passes are evidence about order, never proof of stock removal.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    /// Features already filtered for this setup by the graph.
    features: Vec<Site>,
    /// Only earlier actions in this stock group and approach.
    prior: Vec<Action>,
    /// Program-level requirement for scoring ONLY, never used to select or group.
    spot_required: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    id: String,
    size: String,
    kinds: BTreeSet<String>,
    /// If this break is on a specified exterior wall.
    wall: Option<String>,
    /// Model hole diameter, if a single diameter is known.
    diameter_mm: Option<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    sites: Vec<String>,
    kind: String,
    pass: String,
    /// Programmed allowance on this surface, never inferred from the nominal size.
    left_mm: Option<f64>,
    drill_mm: Option<f64>,
}
#[derive(Default)]
struct Stage {
    final_hole: bool,
    spot: bool,
    pilot: bool,
    rough: bool,
    finished: bool,
    edge: bool,
    detail: String,
}
impl Stage {
    fn observe(&mut self, a: &Action, site: &Site) {
        let after = a
            .left_mm
            .map(|d| format!(" leave {d:.4}"))
            .unwrap_or_default();
        self.detail = format!("{} {}{}", a.pass, a.kind, after);
        match a.kind.as_str() {
            "spot" => self.spot = true,
            "drill" | "interpolate" => {
                self.pilot = true;
                self.finished |= a
                    .drill_mm
                    .zip(site.diameter_mm)
                    .is_some_and(|(d, b)| d >= b);
                self.detail = match (a.kind.as_str(), a.drill_mm) {
                    ("drill", Some(d)) => format!("drilled {d:.4}"),
                    ("drill", None) => "drilled, size not known".into(),
                    _ => "orbited, size not known".into(),
                };
            }
            "chamfer" | "deburr" => self.edge = true,
            _ => match a.pass.as_str() {
                "rough" => self.rough = true,
                "finish" => {
                    self.finished = true;
                    self.final_hole = true;
                }
                _ => {}
            },
        }
    }
    fn exclude(&self, kind: &str) -> bool {
        match kind {
            "spot" => self.spot || self.pilot || self.finished,
            "chamfer" | "deburr" => self.edge,
            "drill" | "interpolate" => self.pilot || self.finished,
            // A pilot at the nominal cylinder size may still need a thread.
            "tap" => self.final_hole,
            _ => self.finished,
        }
    }
}

/// Order is graded independently. In particular, a selectable finish can be
/// premature. Stock, fixtures and the need for optional work remain open.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderCheck {
    name: String,
    kinds: BTreeSet<String>,
    needs: Prior,
    pub why: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Prior {
    SpotIfUsed,
    Pilot,
    Hole,
    Wall,
    Rough,
}

impl OrderCheck {
    fn fails(
        &self,
        kind: &str,
        pass: &str,
        stage: &Stage,
        needs_spot: bool,
        wall_ready: bool,
    ) -> bool {
        self.kinds.contains(kind)
            && match self.needs {
                Prior::SpotIfUsed => needs_spot && !stage.spot,
                Prior::Pilot => !stage.pilot,
                Prior::Hole => !stage.pilot && !stage.finished,
                Prior::Wall => !wall_ready,
                Prior::Rough => pass == "finish" && !stage.rough,
            }
    }
}

fn effect(kind: &str, pass: &str) -> &'static str {
    match kind {
        "spot" => "centred entry",
        "drill" | "interpolate" => "opening, remaining allowance not known",
        "chamfer" | "deburr" => "broken edge, size requires print",
        "tap" => "thread, size requires print",
        _ if pass == "rough" => "stock left for finish, amount not known",
        _ => "target surface, zero planned allowance",
    }
}

impl Question {
    pub fn menu(&self, checks: &[OrderCheck]) -> Result<Value, String> {
        if checks.is_empty() {
            return Err("missing order checks".into());
        }
        let mut states = BTreeMap::new();
        for f in &self.features {
            if f.id.is_empty()
                || f.diameter_mm.is_some_and(|d| !d.is_finite() || d <= 0.)
                || states.contains_key(&f.id)
            {
                return Err("invalid or repeated feature".into());
            }
            let mut stage = Stage::default();
            for action in &self.prior {
                if action.sites.contains(&f.id) {
                    if action.drill_mm.is_some_and(|d| !d.is_finite() || d <= 0.)
                        || action.left_mm.is_some_and(|d| !d.is_finite())
                    {
                        return Err("invalid prior size".into());
                    }
                    stage.observe(action, f);
                }
            }
            states.insert(f.id.clone(), stage);
        }
        let mut groups = BTreeMap::<_, Vec<&Site>>::new();
        for f in &self.features {
            let st = &states[&f.id];
            let wall = f
                .wall
                .as_ref()
                .and_then(|w| states.get(w))
                .is_some_and(|s| s.finished);
            let kinds = f
                .kinds
                .iter()
                .filter(|k| !st.exclude(k))
                .collect::<Vec<_>>();
            if kinds.is_empty() {
                continue;
            }
            groups
                .entry((
                    &f.size,
                    &st.detail,
                    kinds,
                    st.rough,
                    st.spot,
                    st.pilot,
                    st.finished,
                    wall,
                ))
                .or_default()
                .push(f);
        }
        let mut menu = vec![];
        for ((size, before, kinds, rough, _, _, _, wall), sites) in groups {
            let ids = sites.iter().map(|s| &s.id).collect::<Vec<_>>();
            let mut choices = vec![];
            for kind in kinds {
                let passes: &[&str] = match kind.as_str() {
                    "outline" | "slot" | "step" | "pocket" if !rough => &["rough", "finish"],
                    "spot" | "drill" | "interpolate" => &["prepare"],
                    _ => &["finish"],
                };
                for pass in passes {
                    let bad = checks
                        .iter()
                        .find(|check| {
                            sites.iter().any(|s| {
                                check.fails(
                                    kind,
                                    pass,
                                    &states[&s.id],
                                    self.spot_required.contains(&s.id),
                                    wall,
                                )
                            })
                        })
                        .map(|c| &c.name);
                    choices.push(
                        json!({"kind":kind,"pass":pass,"violation":bad,"after":effect(kind,pass)}),
                    );
                }
            }
            menu.push(json!({"sites":ids,"size":size,"before":before,"choices":choices}));
        }
        Ok(json!(menu))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn checks() -> Vec<OrderCheck> {
        serde_json::from_str::<crate::Policy>(include_str!("../rules.json"))
            .unwrap()
            .order_checks
    }
    fn grade(prior: Value, required: Value) -> Value {
        let q:Question=serde_json::from_value(json!({
        "features":[{"id":"H","size":"D6x8","diameter_mm":6,"kinds":["spot","drill","tap","ream","chamfer"]},
        {"id":"W","size":"30x40","kinds":["outline"]},{"id":"E","size":"outside","wall":"W","kinds":["deburr"]}],
        "prior":prior,"spot_required":required
    })).unwrap();
        q.menu(&checks())
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["choices"].as_array().unwrap())
            .map(|c| {
                (
                    format!(
                        "{} {}",
                        c["pass"].as_str().unwrap(),
                        c["kind"].as_str().unwrap()
                    ),
                    c["violation"].clone(),
                )
            })
            .collect::<serde_json::Map<String, Value>>()
            .into()
    }
    #[test]
    fn precedence() {
        let m = grade(json!([]), json!(["H"]));
        for k in [
            "finish outline",
            "finish deburr",
            "prepare drill",
            "finish tap",
            "finish ream",
            "finish chamfer",
        ] {
            assert!(m[k].is_string());
        }
        assert_eq!(grade(json!([]), json!([]))["prepare drill"], Value::Null);
    }
    #[test]
    fn progression() {
        let a = json!([{"kind":"outline","pass":"rough","sites":["W"],"left_mm":1},{"kind":"spot","pass":"prepare","sites":["H"]}]);
        let m = grade(a.clone(), json!(["H"]));
        assert!(m.get("prepare spot").is_none() && m.get("rough outline").is_none());
        assert_eq!(m.get("prepare drill"), Some(&Value::Null));
        assert_eq!(m.get("finish outline"), Some(&Value::Null));
        let m = grade(
            json!([{"kind":"outline","pass":"finish","sites":["W"]},{"kind":"drill","pass":"prepare","sites":["H"],"drill_mm":5}]),
            json!([]),
        );
        assert!(m.get("finish outline").is_none() && m.get("prepare drill").is_none());
        for k in [
            "finish tap",
            "finish ream",
            "finish deburr",
            "finish chamfer",
        ] {
            assert_eq!(m.get(k), Some(&Value::Null));
        }
    }
    #[test]
    fn group_without_using_label() {
        let mut q:Question=serde_json::from_value(json!({"features":[{"id":"a","size":"D3","kinds":["drill"]},{"id":"b","size":"D3","kinds":["drill"]}],"prior":[],"spot_required":[]})).unwrap();
        let a = q.menu(&checks()).unwrap();
        assert_eq!(a[0]["sites"], json!(["a", "b"]));
        q.spot_required.insert("b".into());
        let b = q.menu(&checks()).unwrap();
        assert_eq!(a[0]["sites"], b[0]["sites"]);
        assert!(b[0]["choices"][0]["violation"].is_string());
    }

    #[test]
    fn no_recut_on_finished_face_or_tapped_station() {
        let q: Question = serde_json::from_value(json!({
            "features":[{"id":"top","size":"10x10","kinds":["face"]},
                        {"id":"a","size":"D4","kinds":["tap","drill","spot","ream"]}],
            "prior":[{"sites":["top"],"kind":"face","pass":"finish","left_mm":0},
                     {"sites":["a"],"kind":"drill","pass":"prepare","drill_mm":3},
                     {"sites":["a"],"kind":"tap","pass":"finish"}],
            "spot_required":[]
        }))
        .unwrap();
        assert_eq!(q.menu(&checks()).unwrap(), json!([]));
    }
    #[test]
    fn pilot_only_at_its_station() {
        let q: Question = serde_json::from_value(json!({
            "features":[{"id":"a","size":"D4","kinds":["tap"]},
                        {"id":"b","size":"D4","kinds":["tap"]}],
            "prior":[{"sites":["a"],"kind":"drill","pass":"prepare","drill_mm":3}],
            "spot_required":[]
        }))
        .unwrap();
        let out = q.menu(&checks()).unwrap();
        assert_eq!(out[0]["sites"], json!(["b"]));
        assert_eq!(out[0]["choices"][0]["violation"], "pilot before final hole");
        assert_eq!(out[1]["choices"][0]["violation"], Value::Null);
        assert!(q.menu(&[]).is_err());
    }
}
