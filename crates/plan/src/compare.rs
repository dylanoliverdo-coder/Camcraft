//! Provenance: ex-post process graph replay. Observation IDs are never added as options.
use crate::{Graph, Pick, State, table::Block};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

#[derive(Deserialize)]
pub struct Observation {
    pub side: usize,
    pub pieces: Vec<usize>,
    pub tool: Option<usize>,
    pub footprint: Option<crate::coverage::Work>,
}

impl Graph {
    // A compact list for ranking; expand a row with why_not only on demand.
    pub fn ranked(&self, s: State) -> Vec<(Pick, bool, u64)> {
        let mut v: Vec<_> = self
            .candidates(s)
            .into_iter()
            .filter_map(|p| {
                let known = match self.block(s, p) {
                    Some(Block("unknown", _)) => false,
                    Some(_) => return None,
                    None => {
                        let r = self.outcome(s, p);
                        if !r.found && r.complete {
                            return None;
                        }
                        r.found
                    }
                };
                Some((p, known, self.frequency(s, p)))
            })
            .collect();
        v.sort_by_key(|r| (!r.1, std::cmp::Reverse(r.2)));
        v
    }

    fn rank(&self, s: State, wanted: &[Pick]) -> Value {
        let start = Instant::now();
        let ordered = self.ranked(s);
        let global = |p: Pick| match p {
            Pick::Tool(t) => self.job.tools[t]
                .uses
                .get("all")
                .copied()
                .unwrap_or_default(),
            _ => 0,
        };
        let base = if s.pending.is_some() {
            let mut same = ordered.clone();
            // Resolve equal-count tools by original inventory order in both lists.
            same.sort_by_key(|&(p, known, _)| {
                (
                    !known,
                    std::cmp::Reverse(global(p)),
                    if let Pick::Tool(t) = p { t } else { usize::MAX },
                )
            });
            same.iter()
                .position(|x| wanted.contains(&x.0))
                .map(|p| p + 1)
        } else {
            None
        };
        let seconds = start.elapsed().as_secs_f64();
        let first = ordered.iter().position(|x| wanted.contains(&x.0));
        let rank = first.map(|i| i + 1);
        let pick = first
            .map(|i| ordered[i].0)
            .or_else(|| wanted.first().copied());
        let open = first.is_some_and(|i| ordered[i].1);
        let mut reason = None;
        let mut note = None;
        if let Some(k) = pick {
            if let Some(Block(key, text)) = self.block(s, k) {
                reason = Some(format!("{key}: {text}"))
            } else if !open {
                reason = Some(
                    if first.is_none() {
                        "no complete path"
                    } else {
                        "downstream facts or search incomplete"
                    }
                    .to_string(),
                );
            }
            if let (Some(i), Pick::Tool(t), Some(shared)) =
                (s.pending, k, self.policy.shared.as_ref())
            {
                let f = &self.job.features[i];
                if self.policy.holes.contains(&f.kind)
                    && f.band().is_none()
                    && f.nominal_mm
                        .is_some_and(|d| self.job.tools[t].diameter_mm > d)
                {
                    note = Some(&shared.no_print_note);
                }
            }
        } else {
            reason = Some("absent from inventory".into())
        }
        json!({"choice":pick,"rank":rank,"global_rank":base,"tied":first.map(|i| ordered.iter().filter(|r|r.1==ordered[i].1&&r.2==ordered[i].2).count()),"open":open,"reason":reason,"note":note,"train_uses":first.map(|i|ordered[i].2),
 "listed":ordered.len(),"legal":ordered.iter().filter(|r|r.1).count(),"seconds":seconds})
    }

    /// Consume observed material removals even after an unavailable choice.
    /// Never turn the resulting state into a valid prefix.
    pub fn compare(&self, obs: &[Observation]) -> Result<Value, String> {
        let mut state = State::default();
        let mut rows = vec![];
        let mut prefix = true;
        let mut contact = 0;
        let mut covered = 0;
        for a in obs {
            if a.side >= self.job.sides.len()
                || a.pieces.iter().any(|&i| i >= self.job.features.len())
                || a.tool.is_some_and(|i| i >= self.job.tools.len())
            {
                return Err("observation outside job".into());
            }
            if state.side != Some(a.side) {
                let mut row = self.rank(state, &[Pick::Side(a.side)]);
                row["legal_prefix"] = json!(prefix);
                prefix &= row["open"] == true;
                rows.push(row);
                state = state.advance(Pick::Side(a.side));
            }
            let proof = a.footprint.as_ref().map(|w| w.measure()).transpose()?;
            let touches = !a.pieces.is_empty() && proof.as_ref().is_none_or(|x| x.contact);
            // One compound milling piece may have several required patches.
            // Keep hole cycles one station group per distinct feature.
            let cycle = a.footprint.as_ref().is_some_and(|w| {
                w.pieces
                    .iter()
                    .any(|p| matches!(p, crate::coverage::Surface::Hole { .. }))
            });
            let distinct = a
                .pieces
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == a.pieces.len();
            let full = touches
                && distinct
                && a.pieces
                    .iter()
                    .all(|&i| self.policy.holes.contains(&self.job.features[i].kind) == cycle)
                && proof.as_ref().is_some_and(|x| {
                    x.covered && (x.required == a.pieces.len() || (!cycle && a.pieces.len() == 1))
                });
            contact += usize::from(touches);
            covered += usize::from(full);
            let choices = a
                .pieces
                .first()
                .copied()
                .into_iter()
                .map(Pick::Feature)
                .collect::<Vec<_>>();
            let mut row = self.rank(state, &choices);
            row["legal_prefix"] = json!(prefix);
            prefix &= row["open"] == true;
            row["contact"] = json!(touches);
            row["covered"] = json!(full);
            row["measurement"] = json!(proof);
            let picked = serde_json::from_value::<Pick>(row["choice"].clone()).ok();
            rows.push(row);
            if let Some(Pick::Feature(i)) = picked {
                let pending = state.advance(Pick::Feature(i));
                let mut tool = self.rank(
                    pending,
                    &a.tool.map(Pick::Tool).into_iter().collect::<Vec<_>>(),
                );
                tool["legal_prefix"] = json!(prefix);
                prefix &= tool["open"] == true;
                rows.push(tool);
                prefix &= full;
                if full {
                    for &f in &a.pieces {
                        state.gone[f / 64] |= 1 << (f % 64)
                    }
                }
                state.spindle = a.tool;
            } else {
                rows.push(json!({"rank":null,"legal_prefix":false,"open":false,"reason":"no matching work"}));
            }
        }
        Ok(
            json!({"stats":self.stats(),"steps":rows,"covered":covered,"contact":contact,"observations":obs.len()}),
        )
    }
}
