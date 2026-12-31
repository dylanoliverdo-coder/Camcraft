//! The Issues rows of a setup whose "What <previous setup> leaves behind"
//! stock cannot be carried (#6300, UI audit #6292, group B). The setup
//! page shows a state word and "see Issues"; the reason and the way out
//! are here.
//!
//! The refusals are built once per input (the #2238 frame-cost rule in
//! `crates/ui/AGENTS.md`), not on each frame: the key holds, for each
//! setup in program order, what the carry reads of its record (stock
//! pick, alignment, the setup it is placed relative to) and the kind of
//! its machine, plus the edit revision for the rest (the machines
//! themselves, the datum chain). Only the page gate of the Note is read
//! on each frame.
//! Provenance: our own code; no HSMWorks material involved.

use std::sync::{Arc, Mutex};

use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::machine::Kind;
use camcraft_app::{part_in_spindle, setup, setup_mount, stock_fit, stock_proposal};

use super::rows::{Fix, IssueRow, Level, Say};
use crate::state::{SetupPage, State, UiTarget};

/// A setup whose carry the stock simulation refuses.
#[derive(Debug, PartialEq)]
pub(crate) struct Refusal {
    setup: String,
    prev: String,
    why: String,
    /// The setup takes the carried stock (so the program fails), not its own.
    taking: bool,
}

impl Refusal {
    /// The refusal stops the setup `name`, which takes the carried stock.
    pub(crate) fn stops(&self, name: &str) -> bool {
        self.taking && self.setup == name
    }
}

/// What a setup's carry reads of its record: pick, alignment, relative-to.
type Inputs = Option<(Option<StockSource>, Option<camcraft_app::schema::Location>, Option<String>)>;

/// What the refusals were built from.
#[derive(PartialEq)]
struct Key {
    docs: u64,
    setups: Vec<(String, Inputs, camcraft_app::machine::Kind)>,
}

impl Key {
    fn of(state: &State) -> Self {
        let w = &state.world;
        let setups = setup::names(w)
            .into_iter()
            .map(|n| {
                let inputs = setup_stock::carry_inputs(w, &n);
                let kind = setup_mount::kind_of_setup(w, Some(&n));
                (n, inputs, kind)
            })
            .collect();
        Self { docs: state.doc_version, setups }
    }
}

/// The document, its revision, and the setups whose stock misses the parts.
type Outside = (u64, u64, Arc<Vec<String>>);

/// The one slot: the key, the refusals built from it, and how often they were built.
#[derive(Default)]
pub(crate) struct StockReasons {
    slot: Mutex<Option<(Key, Arc<Vec<Refusal>>)>>,
    /// The setups whose stated stock does not hold their parts, for the
    /// document revision that they were read at.
    outside: Mutex<Option<Outside>>,
    #[cfg_attr(not(test), allow(dead_code))]
    builds: Mutex<usize>,
}

impl StockReasons {
    /// How many times the refusals were built (the counter test reads it).
    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds.lock().map_or(0, |n| *n)
    }
}

fn build(state: &State) -> Vec<Refusal> {
    let _span = crate::frame_cost::span("issues_stock_reasons");
    if let Ok(mut n) = state.checks_cache.stock.builds.lock() {
        *n += 1;
    }
    let w = &state.world;
    let mut out = Vec::new();
    for name in setup::names(w) {
        let (Some(prev), Some(why)) = (setup_stock::previous(w, &name), setup_stock::carry_refusal(w, &name)) else { continue };
        let taking = setup_stock::effective(w, &name) == Some(StockSource::FromPrevious);
        out.push(Refusal { setup: name, prev, why, taking });
    }
    out
}

/// The refusals of the document, from the cache while the key stands.
pub(crate) fn refusals(state: &State) -> Arc<Vec<Refusal>> {
    let key = {
        let _span = crate::frame_cost::span("issues_stock_key");
        Key::of(state)
    };
    match state.checks_cache.stock.slot.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((k, r)) if *k == key => Arc::clone(r),
            _ => {
                let r = Arc::new(build(state));
                *slot = Some((key, Arc::clone(&r)));
                r
            }
        },
        Err(_) => Arc::new(build(state)),
    }
}

/// The setups with a stock that somebody stated and that does not hold their
/// parts. Read once for each change of the document: it measures the parts.
pub(crate) fn outside(state: &State) -> Arc<Vec<String>> {
    let (id, docs) = (state.history.identity(), state.doc_version);
    let read = || {
        let w = &state.world;
        contexts(w)
            .into_iter()
            .filter(|n| {
                let ctx = Some(n.as_str()).filter(|n| !n.is_empty());
                part_in_spindle::work_kind(w, ctx) == Kind::Mill && !stock_proposal::of_setup(w, ctx) && stock_fit::holds_parts(w, ctx) == Some(false)
            })
            .collect::<Vec<_>>()
    };
    match state.checks_cache.stock.outside.lock() {
        Ok(mut slot) => match slot.as_ref() {
            Some((i, d, names)) if (*i, *d) == (id, docs) => Arc::clone(names),
            _ => {
                let names = Arc::new(read());
                *slot = Some((id, docs, Arc::clone(&names)));
                names
            }
        },
        Err(_) => Arc::new(read()),
    }
}

/// The setups of the document; `""` is the one of a project that names none.
fn contexts(w: &camcraft_app::world::World) -> Vec<String> {
    let names = setup::names(w);
    if names.is_empty() { vec![String::new()] } else { names }
}

/// A stock that somebody stated does not follow the parts (flow slice 6): one
/// review row says that they are not inside it any more. A part that is larger
/// than its stock can be what the user wants, so the post is not held.
fn misfits(state: &State) -> Vec<IssueRow> {
    outside(state)
        .iter()
        .map(|n| {
            let whose = if n.is_empty() { String::new() } else { format!("{n}: ") };
            let cause = format!("{whose}the model is not inside its stock. Fit the stock around the model, or move the model back.");
            IssueRow { level: Level::Review, cause, fix: Fix::CheckStock(n.clone()), op: None, say: Default::default() }
        })
        .collect()
}

/// The reasons of the setups that take the carried stock: the stock
/// simulation says the same reason, and does not say it again.
pub(crate) fn taken_reasons(state: &State) -> Vec<String> {
    refusals(state).iter().filter(|r| r.taking).map(|r| r.why.clone()).collect()
}

/// Does the program have an operation of `setup`? No path is made there while
/// the stock is refused, so the post refuses the program for it.
fn posts_from(state: &State, name: &str) -> bool {
    let w = &state.world;
    setup::operation_order(w)
        .into_iter()
        .filter_map(|(_, e)| camcraft_app::model::operation_of(w, &e))
        .any(|op| !op.suppressed && setup::belongs(w, op.setup.as_deref(), name))
}

/// Does the program need the stock that `name` takes: an operation of it, or
/// one of a later setup that takes its stock through it?
fn posts_through(state: &State, name: &str) -> bool {
    let w = &state.world;
    setup::names(w)
        .iter()
        .skip_while(|n| *n != name)
        .enumerate()
        .take_while(|(i, n)| *i == 0 || setup_stock::effective(w, n) == Some(StockSource::FromPrevious))
        .any(|(_, n)| posts_from(state, n))
}

/// A setup that takes the carried stock and cannot get it blocks the stock
/// simulation (Failed), and the post too while an operation of it is active.
/// A setup with its own stock gets a Note, but only while its own page is open.
pub(crate) fn rows(state: &State) -> Vec<IssueRow> {
    let list = refusals(state);
    // The settings of the setup have the reason, as before. The other groups of the page add
    // no second row for one that the stock simulation says.
    let chosen = matches!(state.pane_target(), UiTarget::SetupNode(_, SetupPage::Settings));
    let mut out = proposals(state);
    out.extend(super::one_piece_rows::rows(state)); // #9632
    out.extend(misfits(state));
    for r in list.iter() {
        let (name, prev, why) = (&r.setup, &r.prev, r.why.trim_end_matches('.'));
        let fix = Fix::ShowStockSource(name.clone());
        if r.taking {
            let stops = posts_through(state, name);
            let tail = if stops { "" } else { " No active operation is in this setup or takes its stock through it, so this does not stop the post." };
            let cause = format!(
                "{name} takes what {prev} leaves behind, and the stock simulation cannot use it. {why}. \
                 To go on, choose \"Its own stock\" for this setup. \
                 You can also hold the part here the way {prev} holds it. A hold flipped over X or Y, or turned about Z, also works.{tail}"
            );
            let say = if stops { Say::stops() } else { Say::default() };
            out.push(IssueRow { level: Level::Failed, cause, fix, op: None, say });
        } else if crate::setup_groups::page_setup(state).flatten().as_deref() == Some(name.as_str()) && (chosen || !super::sim_rows::says(state, why)) {
            let cause = format!("{name} cannot take what {prev} leaves behind. {why}.");
            out.push(IssueRow { level: Level::Note, cause, fix, op: None, say: Default::default() });
        }
    }
    out
}

/// A stock that the window proposed and nobody confirmed: its operations do
/// not generate (`stock_proposal`), so the row stops the post. The button
/// opens the stock, where the user looks at the size and takes or sets it.
fn proposals(state: &State) -> Vec<IssueRow> {
    let w = &state.world;
    contexts(w)
        .into_iter()
        .filter(|n| stock_proposal::of_setup(w, Some(n.as_str()).filter(|n| !n.is_empty())))
        .map(|n| {
            let whose = if n.is_empty() { String::new() } else { format!("{n}: ") };
            let cause = format!("{whose}the stock is proposed around the model, and not confirmed. No operation of the setup generates until you use the stock or set it.");
            IssueRow { level: Level::Failed, cause, fix: Fix::CheckStock(n), op: None, say: super::rows::Say::waits() }
        })
        .collect()
}
