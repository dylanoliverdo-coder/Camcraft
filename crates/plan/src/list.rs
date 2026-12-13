//! Provenance: options graph operator questions and ex-post coverage.
//! Replay joins observations only after constructing the graph.
use crate::{Graph, Pick, State, table::Block};
use serde_json::{Value, json};
use std::time::Instant;

fn number(x: Option<f64>) -> Value {
    x.map_or(json!("not known"), Value::from)
}
impl Graph {
    fn label(&self, p: Pick) -> &str {
        match p {
            Pick::Side(i) => &self.job.sides[i].label,
            Pick::Feature(i) => &self.job.features[i].label,
            Pick::Tool(i) => &self.job.tools[i].label,
        }
    }
    fn available(&self, s: State) -> Vec<Pick> {
        self.candidates(s)
            .into_iter()
            .filter(|&p| self.block(s, p).is_none() && self.outcome(s, p).found)
            .collect()
    }
    // Only claim an unavoidable size or reach failure if no facing setup has
    // even one usable assembly. This certificate cannot hide an alternative grip.
    fn no_fit(&self, s: State) -> Vec<Value> {
        let mut out = Vec::new();
        for (i, f) in self.job.features.iter().enumerate() {
            if s.cut(i) {
                continue;
            }
            if self.tables.iter().enumerate().any(|(a, r)| {
                r[i].aligned
                    && !self.job.sides[a].jaws.contains(&i)
                    && r[i].cells.iter().any(|c| c.block.is_none())
            }) {
                continue;
            }
            let mut reasons = Vec::new();
            for (side, row) in self.tables.iter().enumerate().filter(|(_, r)| r[i].aligned) {
                if self.job.sides[side].jaws.contains(&i) {
                    reasons.push(
                        json!({"side":side,"rule":"jaws","reading":self.job.sides[side].label}),
                    );
                    continue;
                }
                for (tool, cell) in row[i].cells.iter().enumerate() {
                    if let Some(Block(rule, reading)) = &cell.block {
                        reasons
                            .push(json!({"side":side,"tool":tool,"rule":rule,"reading":reading}));
                    }
                }
            }
            if reasons.is_empty() {
                reasons.push(json!({"rule":"axis","reading":f.axis}));
            }
            out.push(json!({"feature":i,"name":f.label,"unusable_assemblies":reasons}));
        }
        if out.is_empty() {
            // A concrete stranded descendant is more useful than an empty certificate.
            let mut state = s;
            while let Some(next) = self.candidates(state).into_iter().find(|&p| {
                self.block(state, p).is_none() && self.outcome(state, p).status() == "dead end"
            }) {
                state = state.advance(next);
            }
            for p in self.candidates(state) {
                if let Some(Block(rule, reading)) = self.block(state, p) {
                    out.push(json!({"at":state,"pick":p,"rule":rule,"reading":reading}));
                }
            }
            if out.is_empty() {
                out.push(json!({"rule":"future","reading":"all reachable successor states exhausted without a finish"}));
            }
        }
        out
    }
    fn row(&self, s: State, p: Pick, previous: &[Pick]) -> Value {
        let mut row = self.evidence(s, p, previous);
        let status = match row["status"].as_str() {
            Some("dead end") => "forbidden",
            Some("open") if !s.conditional => "confirmed",
            _ => "open",
        };
        let mut checks = vec![];
        if status == "open" {
            if s.conditional {
                checks.push("prior choices still need checks".to_string());
            }
            if let Some(text) = row["missing"].as_str() {
                checks.extend(text.split(", ").map(str::to_owned));
            }
        }
        if let Pick::Feature(i) = p {
            let f = &self.job.features[i];
            row["requires"] = json!(f.requires);
            row["leaves"] = json!(f.leaves);
            row["pass"] = json!(f.pass);
        }
        row["to_check"] = json!(checks);
        row["status"] = json!(status);
        row
    }
    fn evidence(&self, s: State, p: Pick, previous: &[Pick]) -> Value {
        let child = self.outcome(s, p);
        let block = self.block(s, p).or_else(|| {
            (child.status() == "dead end").then(|| Block("future", "0 finishing paths".into()))
        });
        if let Some(Block("unknown", missing)) = block {
            return json!({"pick":p,"name":self.label(p),"status":"not known","missing":missing,"count_train":self.frequency(s,p),"minutes_now":number(self.cost(s,p)),"source":self.job.source, "tool_source":match p{Pick::Tool(t)=>self.job.tools[t].source.as_deref(),_=>None},"opens":"not known","closes":"not known"});
        }
        if let Some(Block(k, actual)) = block {
            return json!({"pick":p,"name":self.label(p),"status":"dead end","rule":k,"reason":self.policy.rules[k],"reading":actual});
        }
        if !child.found {
            return json!({"pick":p,"name":self.label(p),"status":"not known","count_train":self.frequency(s,p),"missing":"downstream facts missing or state budget reached","minutes_now":number(self.cost(s,p)),"opens":"not known","closes":"not known","source":self.job.source});
        }
        let next = s.advance(p);
        let after = self.available(next);
        let base = self.memo.get(&s).and_then(|r| r.best());
        let delta = child.best().zip(base).map(|(v, b)| v - b);
        let evidence = match p {
            Pick::Side(i) => json!({"grip":self.job.sides[i].grip,"side":self.job.sides[i].axis}),
            Pick::Feature(i) => {
                let f = &self.job.features[i];
                json!({"depth_mm":number(f.depth_mm),"width_mm":number(f.max_diameter_mm),"corner_mm":number(f.corner_mm),"billing":"selection only; cycle charged at tool pick"})
            }
            Pick::Tool(i) => {
                let q = self.quote(s, i);
                let t = &self.job.tools[i];
                json!({
                    "assembly": t,
                    "load_pct": number(q.and_then(|v|v.load_pct)),
                    "stickout_mm": number(t.stickout_mm),
                    "cycle_minutes": number(q.and_then(|v|v.minutes)),
                    "cycle_source": q.map(|v|&v.source),
                    "clearance_mm": number(q.and_then(|v|v.clearance_mm))
                })
            }
        };
        let difference = |a: &[Pick], b: &[Pick]| {
            a.iter()
                .filter(|k| !b.contains(k))
                .map(|&k| self.label(k))
                .collect::<Vec<_>>()
        };
        json!({
            "pick":p, "name":self.label(p), "status":child.status(),
            "count_train":self.frequency(s,p), "missing":if child.found {None}else{Some("downstream facts missing or state budget reached")},
            "minutes_now":number(self.cost(s,p)),
            "best_total_minutes":number(child.best()),
            "priced_witness_minutes":number(child.minutes),
            "behind_best_minutes":number(delta),
            "opens":difference(&after,previous),
            "closes":difference(previous,&after),
            "facts":evidence, "source":self.job.source, "cost_source":self.policy.cost_source,
            "proof":"discrete finish only. Verify physical clearance separately."
        })
    }
    /// Walk a tentative plan without losing unresolved evidence along its prefix.
    pub fn plan(&self, picks: &[Pick]) -> Result<(State, Vec<Value>), String> {
        let mut state = State::default();
        let mut checks = vec![];
        for &p in picks {
            let row = self.why_not(state, p)?;
            if row["status"] == "open" {
                checks.push(json!({"pick":p,"name":row["name"],"to_check":row["to_check"]}));
            }
            state = self.pick(state, p)?;
        }
        Ok((state, checks))
    }
    pub fn options(&self, s: State) -> Value {
        if !self.compatible(s) {
            return json!({"error":"state indices outside this job"});
        }
        let start = Instant::now();
        let available = self.available(s);
        let rows: Vec<_> = self
            .candidates(s)
            .into_iter()
            .map(|p| self.row(s, p, &available))
            .collect();
        let (blocked, mut listed): (Vec<_>, Vec<_>) =
            rows.into_iter().partition(|r| r["status"] == "forbidden");
        listed.sort_by_key(|r| {
            (
                r["status"] != "confirmed",
                std::cmp::Reverse(r["count_train"].as_u64().unwrap_or_default()),
            )
        });
        let confirmed = listed.iter().filter(|r| r["status"] == "confirmed").count();
        let unknown = listed.len() - confirmed;
        let complete = self.memo.get(&s).is_some_and(|r| r.complete);
        let equal = available
            .first()
            .and_then(|&p| self.outcome(s, p).best())
            .is_some_and(|v| {
                available
                    .iter()
                    .all(|&k| self.outcome(s, k).best() == Some(v))
            });
        let choice = match listed.len() {
            _ if unknown != 0 => "not known",
            0 => "none",
            _ if !complete => "not known",
            1 => "forced",
            _ if equal => "equal time",
            _ => "choice",
        };
        let mut result = json!({"options":listed,"blocked":blocked,"count":listed.len(),"confirmed":confirmed,"open":unknown,"class":choice,"state":s});
        result["seconds"] = json!(start.elapsed().as_secs_f64());
        result
    }
    pub fn why_not(&self, s: State, p: Pick) -> Result<Value, String> {
        if !self.candidates(s).contains(&p) {
            return Err("unknown choice or wrong stage".into());
        }
        let mut row = self.row(s, p, &self.available(s));
        if row["rule"] == "future" {
            row["features_without_a_fit"] = json!(self.no_fit(s.advance(p)));
        }
        Ok(row)
    }
    pub fn best(&self, mut s: State) -> Value {
        let r = self.memo.get(&s).copied().unwrap_or_default();
        let mut path = vec![];
        while let Some(p) = self.memo.get(&s).and_then(|n| n.first) {
            path.push(json!({"pick":p,"name":self.label(p),"minutes":number(self.cost(s,p))}));
            s = s.advance(p);
        }
        json!({"status":r.status(),"exhaustive":r.complete,"minimum_certified":r.best().is_some(),
 "best_total_minutes":number(r.best()),"priced_witness_minutes":number(r.minutes),"tied_minimum":r.best().is_some()&&r.tie,"witness":path})
    }
    pub fn stats(&self) -> Value {
        json!({"exhaustive":self.memo.get(&State::default()).is_some_and(|n|n.complete),"tables_s":self.table_s,"graph_s":self.graph_s,"states":self.memo.len(),"links":self.links,
 "cells":self.job.sides.len()*self.job.features.len()*self.job.tools.len()})
    }
    /// Advance on the observed action even after a miss; never use this to validate a plan.
    pub fn replay(&mut self) -> Result<Value, String> {
        let mut steps = Vec::new();
        let mut s = State::default();
        let initial = self.stats();
        let mut legal = true;
        for p in self.job.trace.clone() {
            if !self.candidates(s).contains(&p) {
                return Err(format!("invalid stage or index {p:?}"));
            }
            // Observations can leave the graph. Check the residual work separately,
            // within the original budget. Never add an illegal edge to its parent.
            if !self.memo.contains_key(&s) {
                self.search(s);
            }
            let mut list = self.options(s);
            let answer = self.why_not(s, p)?;
            list["recorded"] = json!(p);
            list["name"] = json!(self.label(p));
            list["result"] = answer["status"].clone();
            list["miss"] = answer["rule"].clone();
            list["features_without_a_fit"] = answer["features_without_a_fit"].clone();
            list["local_block"] = json!(self.block(s, p).is_some());
            list["reading"] = answer["reading"].clone();
            list["missing"] = answer["missing"].clone();
            list["legal_prefix"] = json!(legal);
            legal &= answer["status"] == "confirmed";
            s.conditional |= !legal;
            steps.push(list);
            s = s.advance(p);
        }
        Ok(
            json!({"stats":initial,"including_recovery_states":self.memo.len(),"best":self.best(State::default()),"steps":steps,"trace_complete":self.finished(s)}),
        )
    }
}
