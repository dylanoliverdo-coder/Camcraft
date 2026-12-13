//! Next operation on a specified side. Provenance: planning options and TRAIN sequences.
//! Rank before matching the observation. No credited stock removal from partial contacts.
use crate::{Graph, Pick, State, table::Block};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BTreeMap};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    /// One sequence per independent reference program, already separated by part.
    donors: Vec<Vec<String>>,
    cuts: Vec<Cut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    side: Option<usize>,
    kind: String,
    pieces: Vec<usize>,
    tool: Option<usize>,
    missing: Option<String>,
    /// No evidence that this recording shares the preceding setup's stock.
    #[serde(default)]
    unlinked_setup: bool,
    /// Local identity of a setup/offset. A return restores its own stations.
    stock_group: Option<usize>,
    /// Requires external feed evidence of a centre-clearing orbit at this station.
    #[serde(default)]
    center_cleared: bool,
}

// Votes per program, not per repetition. The baseline uses the last move.
// Similar work also matches the preceding move and the set of kinds attempted.
fn support(donors: &[Vec<String>], history: &[String], kind: &str) -> [usize; 3] {
    let mut votes = [0; 3];
    for donor in donors {
        let mut level = 0;
        for (i, k) in donor.iter().enumerate() {
            let before = &donor[..i];
            if k != kind || before.last() != history.last() {
                continue;
            }
            level = level.max(1);
            if before[i.saturating_sub(2)..] != history[history.len().saturating_sub(2)..] {
                continue;
            }
            level = level.max(2);
            if history.iter().all(|x| before.contains(x))
                && before.iter().all(|x| history.contains(x))
            {
                level = 3;
                break;
            }
        }
        for v in votes.iter_mut().rev().take(level) {
            *v += 1;
        }
    }
    votes
}

fn hard(b: &Block) -> bool {
    b.0 != "unknown"
}

impl Graph {
    /// A mode may be repeated for different depths and locations. Only the
    /// pilot/spot order is advanced by station here, not the physical footprint.
    fn next_block(&self, state: State, i: usize, tool: Option<usize>) -> Option<Block> {
        // A prior drill event supplies pilot evidence. Its diameter and name do
        // not prove through stock. Only the downstream simulator can close it.
        let mut offered = state;
        if matches!(self.job.features[i].kind.as_str(), "drill" | "pilot") {
            offered.gone[i / 64] &= !(1 << (i % 64));
        }
        if let Some(b) = self.block(offered, Pick::Feature(i)).filter(hard) {
            return Some(b);
        }
        let cells = &self.tables[state.side?][i].cells;
        if let Some(t) = tool {
            return cells[t].block.clone().filter(hard);
        }
        if cells.iter().any(|c| !c.block.as_ref().is_some_and(hard)) {
            return None;
        }
        Some(Block(
            "family",
            "no applicable assembly in the independent list".into(),
        ))
    }
    pub fn next_steps(&self, request: Sequence) -> Result<Value, String> {
        let mut history = vec![];
        let mut out = vec![];
        let mut stocks = BTreeMap::new();
        let mut unlinked = false;
        for cut in request.cuts {
            let gone = stocks.entry(cut.stock_group).or_insert_with(State::default);
            if cut.unlinked_setup {
                *gone = State::default();
                unlinked = true;
            }
            let Some(side) = cut.side else {
                out.push(json!({"status":"unmatched","reason":cut.missing,"menu":[]}));
                history.push(cut.kind);
                continue;
            };
            if side >= self.job.sides.len()
                || cut.pieces.iter().any(|&i| i >= self.job.features.len())
                || cut.tool.is_some_and(|i| i >= self.job.tools.len())
            {
                return Err("observation outside job".into());
            }
            let setup = self.block(*gone, Pick::Side(side));
            let state = gone.advance(Pick::Side(side));
            let mut menu = BTreeMap::new();
            let mut available = Vec::new();
            if !setup.as_ref().is_some_and(hard) {
                for (i, f) in self.job.features.iter().enumerate() {
                    if !self.tables[side][i].aligned || self.next_block(state, i, None).is_some() {
                        continue;
                    }
                    let kind = if f.kind == "pilot" { "drill" } else { &f.kind };
                    available.push(i);
                    menu.entry(kind)
                        .or_insert_with(|| support(&request.donors, &history, kind));
                }
            }
            let mut similar: Vec<_> = menu.keys().copied().collect();
            similar.sort_by_key(|&k| (Reverse(menu[k]), k));
            let mut common = similar.clone();
            common.sort_by_key(|&k| (Reverse(menu[k][2]), k));
            let mut checks = vec!["full footprint and remaining material".to_owned()];
            if unlinked {
                checks.push("check stock identity and previous setup".into());
            }
            if let Some(Block("unknown", msg)) = &setup {
                checks.push(msg.clone());
            }
            if cut.tool.is_none() {
                checks.push(
                    "tool size and assembly outside donor list, check reach, stickout and holder"
                        .into(),
                );
            }
            let mut reasons = vec![];
            for &i in &cut.pieces {
                let f = &self.job.features[i];
                if f.kind != cut.kind && !(cut.kind == "drill" && f.kind == "pilot") {
                    return Err("association has wrong work kind".into());
                }
                if let Some(Block(rule, reading)) = setup
                    .clone()
                    .filter(hard)
                    .or_else(|| self.next_block(state, i, cut.tool))
                {
                    reasons.push(json!({"piece":i,"rule":rule,"reading":reading}));
                    continue;
                }
                if let Some(Block("unknown", msg)) = self.block(state, Pick::Feature(i)) {
                    checks.push(msg);
                }
                if let Some(t) = cut.tool
                    && let Some(Block("unknown", msg)) = &self.tables[side][i].cells[t].block
                {
                    checks.extend(msg.split(", ").map(str::to_owned));
                }
            }
            checks.sort();
            checks.dedup();
            let status = if cut.pieces.is_empty() {
                "unmatched"
            } else if reasons.is_empty() {
                "open"
            } else {
                "forbidden"
            };
            let rank = |l: &[&str]| {
                l.iter()
                    .position(|k| *k == cut.kind && status == "open")
                    .map(|i| i + 1)
            };
            out.push(
                json!({"available":available, "menu":common,"support":menu,"baseline":common,"rank":rank(&common),
                "similar":similar,"similar_rank":rank(&similar),
                "base":rank(&common),"status":status,"reason":cut.missing,"blocks":reasons,
                "to_check":checks}),
            );
            if (cut.kind == "drill" || (cut.kind == "interpolate" && cut.center_cleared))
                && status == "open"
            {
                for i in cut.pieces {
                    // Drill or centre-clearing interpolation. Order evidence only.
                    // The pilot check still requires a size, axis and entry side.
                    for (j, f) in self.job.features.iter().enumerate() {
                        if (f.kind == "pilot" || (cut.kind == "drill" && f.kind == "drill"))
                            && self.tables[side][j].aligned
                            && f.center_mm.is_some()
                            && f.center_mm == self.job.features[i].center_mm
                        {
                            gone.gone[j / 64] |= 1 << (j % 64);
                        }
                    }
                }
            }
            history.push(cut.kind);
        }
        Ok(json!(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_histories_and_repeats() {
        let seq = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        let d = [seq("a b c b c"), seq("b c")];
        assert_eq!(support(&d, &seq("a b"), "c"), [1, 1, 2]);
        assert_eq!(support(&d, &[], "c"), [0, 0, 0]);
        assert_eq!(support(&d, &[], "a"), [1, 1, 1]);
    }
}
