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
    /// Complete registered posted prefix only. Never fill from native diagnostics.
    stock: Option<crate::remaining::Prefix>,
    /// Only earlier actions in this stock group and approach.
    prior: Vec<Action>,
    /// Program-level requirement for scoring ONLY, never used to select or group.
    #[serde(default)]
    spot_required: BTreeSet<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    id: String,
    size: String,
    kinds: BTreeSet<String>,
    /// Independent route requirements. Never learn these from later moves.
    #[serde(default)]
    requires: BTreeSet<Prior>,
    xy_mm: Option<[f64; 2]>,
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
    done: bool,
    final_hole: bool,
    spot: bool,
    pilot: bool,
    rough: bool,
    finished: bool,
    edge: bool,
    detail: String,
}
impl Stage {
    fn observe(&mut self, a: &Action) {
        let after = a
            .left_mm
            .map(|d| format!(" leave {d:.4}"))
            .unwrap_or_default();
        self.detail = format!("{} {}{}", a.pass, a.kind, after);
        match a.kind.as_str() {
            "spot" => self.spot = true,
            "drill" | "interpolate" => {
                self.pilot = true;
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
            "drill" | "interpolate" => self.finished,
            // A pilot at the nominal cylinder size may still need a thread.
            "tap" => self.final_hole,
            _ => self.finished,
        }
    }
}

/// A mandatory predecessor blocks. A conventional order with known exceptions
/// produces an attention point when the route does not require it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderCheck {
    name: String,
    kinds: BTreeSet<String>,
    needs: Prior,
    policy: Missing,
    pub why: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Missing {
    Ban,
    NoteUnlessRequired,
}
#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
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
        self.build(checks, false)
    }
    /// Retrospective order test only. Includes moves withheld from the menu.
    pub fn audit(&self, checks: &[OrderCheck]) -> Result<Value, String> {
        self.build(checks, true)
    }
    fn build(&self, checks: &[OrderCheck], audit: bool) -> Result<Value, String> {
        if checks.is_empty() {
            return Err("missing order checks".into());
        }
        let snapshot = self
            .stock
            .as_ref()
            .map(|p| p.replay())
            .transpose()?
            .and_then(|mut r| r.pop())
            .unwrap_or_default();
        let mut states = BTreeMap::new();
        for f in &self.features {
            if f.id.is_empty()
                || f.diameter_mm.is_some_and(|d| !d.is_finite() || d <= 0.)
                || f.requires
                    .iter()
                    .any(|r| !checks.iter().any(|c| c.needs == *r))
                || f.xy_mm.is_some_and(|q| q.iter().any(|x| !x.is_finite()))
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
                    stage.observe(action);
                }
            }
            if let Some(read) = snapshot.get(&f.id) {
                if Some(read.xy) != f.xy_mm
                    || (read.through_mm.is_some() && read.through_mm != f.diameter_mm)
                {
                    return Err(format!("stock station mismatch at {}", f.id));
                }
                if read.through {
                    stage.done = true;
                }
            }
            states.insert(f.id.clone(), stage);
        }
        let mut groups = BTreeMap::<_, Vec<&Site>>::new();
        for f in &self.features {
            let st = &states[&f.id];
            if st.done {
                continue;
            }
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
                    &f.requires,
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
        for ((size, requires, before, kinds, rough, _, _, _, wall), sites) in groups {
            let ids = sites.iter().map(|s| &s.id).collect::<Vec<_>>();
            let mut choices = vec![];
            for kind in kinds {
                let passes: &[&str] = match kind.as_str() {
                    "outline" | "slot" | "step" | "pocket" if !rough => &["rough", "finish"],
                    "spot" | "drill" | "interpolate" => &["prepare"],
                    _ => &["finish"],
                };
                for pass in passes {
                    let mut blocked = Vec::new();
                    let mut notes = Vec::new();
                    let mut violation = None;
                    for check in checks {
                        if !sites.iter().any(|s| {
                            check.fails(
                                kind,
                                pass,
                                &states[&s.id],
                                requires.contains(&Prior::SpotIfUsed)
                                    || (audit && self.spot_required.contains(&s.id)),
                                wall,
                            )
                        }) {
                            continue;
                        }
                        violation.get_or_insert(&check.name);
                        if matches!(check.policy, Missing::Ban) || requires.contains(&check.needs) {
                            blocked.push(&check.name);
                        } else {
                            notes.push(&check.why);
                        }
                    }
                    if !audit && !blocked.is_empty() {
                        continue;
                    }
                    let mut choice =
                        json!({"kind":kind,"pass":pass,"notes":notes,"after":effect(kind,pass)});
                    if audit {
                        choice["violation"] = json!(violation);
                        choice["blocked"] = json!(blocked);
                    }
                    choices.push(choice);
                }
            }
            if choices.is_empty() {
                continue;
            }
            let stock = ids
                .iter()
                .filter_map(|id| snapshot.get(*id).map(|reading| (*id, reading)))
                .collect::<BTreeMap<_, _>>();
            menu.push(
                json!({"sites":ids,"size":size,"before":before,"stock":stock,"choices":choices}),
            );
        }
        Ok(json!(menu))
    }
}

#[cfg(test)]
#[path = "moves_tests.rs"]
mod tests;
