//! Provenance: discrete remaining stock and dead ends in chain search.
//! Picking a feature reserves its piece. Only a tool pick removes it.
use crate::{
    Job, Policy,
    table::{Block, Tables},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, time::Instant};

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    Side(usize),
    Feature(usize),
    Tool(usize),
}
#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq, Serialize, Default)]
pub struct State {
    pub(crate) gone: [u64; 16],
    pub(crate) side: Option<usize>,
    pub(crate) pending: Option<usize>,
    pub(crate) spindle: Option<usize>,
    loads: usize,
    pub(crate) conditional: bool,
}
impl State {
    pub(crate) fn cut(self, i: usize) -> bool {
        self.gone[i / 64] & (1 << (i % 64)) != 0
    }
    pub(crate) fn advance(mut self, pick: Pick) -> Self {
        match pick {
            Pick::Side(s) => {
                self.side = Some(s);
                self.loads += 1;
            }
            Pick::Feature(f) => self.pending = Some(f),
            Pick::Tool(t) => {
                if let Some(f) = self.pending.take() {
                    self.gone[f / 64] |= 1 << (f % 64);
                }
                self.spindle = Some(t);
            }
        }
        self
    }
}

#[derive(Copy, Clone, Default)]
pub(crate) struct ResultPath {
    pub first: Option<Pick>,
    pub tie: bool,
    pub minutes: Option<f64>,
    pub complete: bool,
    pub priced: bool,
    pub found: bool,
}
impl ResultPath {
    pub fn status(self) -> &'static str {
        if self.found {
            "open"
        } else if self.complete {
            "dead end"
        } else {
            "not known"
        }
    }
    pub fn best(self) -> Option<f64> {
        if self.complete && self.priced {
            self.minutes
        } else {
            None
        }
    }
}
pub struct Graph {
    pub(crate) job: Job,
    pub(crate) policy: Policy,
    pub(crate) tables: Tables,
    pub(crate) memo: HashMap<State, ResultPath>,
    pub(crate) started: Instant,
    pub(crate) links: usize,
    pub(crate) table_s: f64,
    pub(crate) graph_s: f64,
}
impl Graph {
    pub fn build(job: Job, policy: Policy) -> Result<Self, String> {
        let clock = Instant::now();
        let tables = job.tables(&policy)?;
        let table_s = clock.elapsed().as_secs_f64();
        let mut graph = Self {
            job,
            policy,
            tables,
            table_s,
            started: Instant::now(),
            links: 0,
            graph_s: 0.,
            memo: HashMap::new(),
        };
        graph.search(State::default());
        graph.graph_s = graph.started.elapsed().as_secs_f64();
        Ok(graph)
    }
    pub(crate) fn finished(&self, s: State) -> bool {
        s.gone
            .iter()
            .map(|v| v.count_ones() as usize)
            .sum::<usize>()
            == self.job.features.len()
    }
    pub(crate) fn compatible(&self, s: State) -> bool {
        s.pending.is_none_or(|i| i < self.job.features.len())
            && s.side.is_none_or(|i| i < self.job.sides.len())
            && s.spindle.is_none_or(|i| i < self.job.tools.len())
            && s.gone.iter().enumerate().all(|(i, w)| {
                w.checked_shr(self.job.features.len().saturating_sub(i * 64) as u32)
                    .unwrap_or_default()
                    == 0
            })
    }
    pub(crate) fn candidates(&self, s: State) -> Vec<Pick> {
        if !self.compatible(s) {
            return vec![];
        }
        if self.finished(s) {
            return vec![];
        }
        if s.pending.is_some() {
            return (0..self.job.tools.len()).map(Pick::Tool).collect();
        }
        let mut out: Vec<_> = (0..self.job.sides.len()).map(Pick::Side).collect();
        if s.side.is_some() {
            out.extend((0..self.job.features.len()).map(Pick::Feature))
        }
        out
    }
    pub(crate) fn block(&self, s: State, p: Pick) -> Option<Block> {
        let j = &self.job;
        match p {
            Pick::Side(i) => {
                let side = &j.sides[i];
                if s.side == Some(i) {
                    return Some(Block("repeat", format!("setup {i}")));
                }
                if s.loads >= self.policy.max_setups {
                    return Some(Block(
                        "limit",
                        format!("{} of {}", s.loads, self.policy.max_setups),
                    ));
                }
                if let Some(f) = side.loses_grip_after.iter().find(|&&x| s.cut(x)) {
                    return Some(Block("grip", format!("piece {f} gone")));
                }
                if let Some(f) = side.needs.iter().find(|&&x| !s.cut(x)) {
                    return Some(Block("seat", format!("need piece {f}")));
                }
                if !self.tables[i]
                    .iter()
                    .enumerate()
                    .any(|(f, r)| !s.cut(f) && r.aligned)
                {
                    return Some(Block("empty", "0 facing pieces".into()));
                }
                let Some(grip) = side.grip.as_ref().and_then(|x| x.facts()) else {
                    return Some(Block("unknown", "grip not stated".into()));
                };
                if side.axis.get(grip.jaw_axis).is_none_or(|x| *x != 0.) {
                    return Some(Block("unknown", "clamp axis not across the load".into()));
                }
                if let Some(why) = grip.conflict(&self.policy.vise) {
                    return Some(Block("grip", why));
                }
                if let Some(why) = grip.issue(&self.policy.vise) {
                    return Some(Block("unknown", why));
                }
                None
            }
            Pick::Feature(i) => {
                let side = s.side?;
                let f = &j.features[i];
                if s.cut(i) {
                    return Some(Block("done", format!("piece {i} gone")));
                }
                if !self.tables[side][i].aligned {
                    return Some(Block(
                        "axis",
                        format!("{:?} vs {:?}", f.axis, j.sides[side].axis),
                    ));
                }
                if j.sides[side].jaws.contains(&i) {
                    return Some(Block("jaws", format!("setup {side}, piece {i}")));
                }
                if f.kind == "face"
                    && let Some(b) = self.policy.check("face_stock", f.depth_mm, Some(0.))
                {
                    return Some(b);
                }
                if let Some(b) = self.policy.check("stock", f.through_clearance_mm, Some(0.)) {
                    return Some(b);
                }
                let pilot = self
                    .policy
                    .pilots
                    .contains(&f.kind)
                    .then(|| self.pilot(s, i))
                    .flatten();
                if pilot.as_ref().is_some_and(|b| b.0 != "unknown") {
                    return pilot;
                }
                if let Some(x) = f.needs.iter().find(|&&x| !s.cut(x)) {
                    return Some(Block("prior", format!("need piece {x}")));
                }
                if pilot.is_some() {
                    return pilot;
                }
                if f.kind == "spot"
                    && f.center_mm.is_some()
                    && j.features.iter().enumerate().any(|(k, h)| {
                        s.cut(k)
                            && self.policy.pilot_kinds.contains(&h.kind)
                            && h.center_mm == f.center_mm
                            && self.tables[side][k].aligned
                    })
                {
                    return Some(Block("done", "station already drilled".into()));
                }
                if f.through_clearance_mm.is_none() && !f.blind {
                    return Some(Block(
                        "unknown",
                        "exit clearance or blind termination".into(),
                    ));
                }
                None
            }
            Pick::Tool(t) => self.tables[s.side?][s.pending?].cells.get(t).map_or_else(
                || Some(Block("axis", "wrong entry side".into())),
                |cell| cell.block.clone(),
            ),
        }
    }
    pub(crate) fn quote(&self, s: State, t: usize) -> Option<&crate::Quote> {
        let i = self.tables[s.side?][s.pending?].cells.get(t)?.quote?;
        self.job.quotes.get(i)
    }
    pub(crate) fn cost(&self, s: State, p: Pick) -> Option<f64> {
        match p {
            Pick::Side(i) => self.job.sides[i].setup_minutes,
            Pick::Feature(_) => Some(0.), // reservation; the subsequent tool pick pays the cycle
            Pick::Tool(t) => {
                let minutes = self.quote(s, t)?.minutes?;
                if s.spindle.is_some_and(|i| i != t) {
                    Some(minutes + self.policy.change_minutes?)
                } else {
                    Some(minutes)
                }
            }
        }
    }
    pub(crate) fn outcome(&self, s: State, p: Pick) -> ResultPath {
        let mut r = self.memo.get(&s.advance(p)).copied().unwrap_or_default();
        r.minutes = r.minutes.zip(self.cost(s, p)).map(|(a, b)| a + b);
        r.minutes = r.minutes.filter(|v| v.is_finite());
        r.priced &= r.minutes.is_some();
        r
    }
    pub(crate) fn search(&mut self, s: State) {
        if self.memo.contains_key(&s)
            || self.memo.len() >= self.policy.max_states
            || self.started.elapsed().as_millis() >= u128::from(self.policy.max_ms)
        {
            return;
        }
        // Reserve the state before descending. Each edge increases loads, pending or gone.
        self.memo.insert(s, ResultPath::default());
        let mut r = ResultPath {
            complete: true,
            priced: true,
            ..ResultPath::default()
        };
        if self.finished(s) {
            r.found = true;
            r.minutes = Some(0.);
        }
        for p in self.candidates(s) {
            if let Some(Block(rule, _)) = self.block(s, p) {
                if rule == "unknown" {
                    r.complete = false
                }
                continue;
            }
            self.links += 1;
            self.search(s.advance(p));
            let child = self.outcome(s, p);
            r.complete &= child.complete;
            if !child.found {
                continue;
            }
            r.priced &= child.priced;
            if r.found && child.minutes.is_some() && child.minutes == r.minutes {
                r.tie = true;
            }
            if !r.found
                || child
                    .minutes
                    .is_some_and(|x| r.minutes.is_none_or(|y| x < y))
            {
                r.minutes = child.minutes;
                r.first = Some(p);
                r.tie = child.tie;
            }
            r.found = true;
        }
        self.memo.insert(s, r);
    }
    pub fn pick(&self, s: State, p: Pick) -> Result<State, String> {
        if !self.candidates(s).contains(&p) {
            return Err("pick absent at this stage".into());
        }
        let mut next = s.advance(p);
        if let Some(b) = self.block(s, p) {
            if b.0 == "unknown" {
                next.conditional = true;
                return Ok(next);
            }
            return Err(format!("{}: {}", self.policy.rules[b.0].why, b.1));
        }
        if self.outcome(s, p).status() == "dead end" {
            return Err(self.policy.rules["future"].why.clone());
        }
        next.conditional |= !self.outcome(s, p).found;
        Ok(next)
    }
}
