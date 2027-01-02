//! #9636: the feeds of an operation that nobody gave ([`OpenFeeds`]), and the feeds that it
//! runs ([`running`]).
//!
//! The stored parameters are the numbers that an operation always had: a face to size
//! without given feeds stores 1200 and 300 mm/min, and each rule that moves a stored feed
//! runs on them as for each other operation. Only what runs is lower: at most the feed
//! that the tool gives for the material in force, and a quarter of that to plunge. It is
//! worked out where an operation is read (`model::operation_of`), as the speed is. So a
//! row, a tool or a material that changes needs no word here, and what runs is never
//! above the stored number, also where a mark is lost or old.
//!
//! A face to size has the marks, and so has each new milling operation for which nobody gave a
//! feed ([`takes`]; the window, `add_operation` and their like say so). Its stored numbers are the
//! ones that a new operation always had, so nothing makes it faster than before. An operation that
//! becomes another kind keeps the marks where that kind can have them.
//!
//! A command that writes an operation back reads the stored one
//! (`model::stored_operation_of`). A door that hands parameters to `EditOperationParams`
//! gives their feeds, whatever the numbers are; one that edits another field says so
//! (`EditOperationParams::giving`).
//!
//! Provenance: our own rule over this repo's cutting-data rows.

use std::cell::RefCell;
use std::collections::HashMap;

use flecs_ecs::core::EntityViewGet; // not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::{Component, Entity, World};
use serde::{Deserialize, Serialize};

use crate::chip_pair::Finding;
use crate::cutting_rows::row_in;
use crate::model;
use crate::operation::OpParams;
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};
use crate::units;

/// The most that a feed runs that nobody gave: the start value of a new operation.
pub const MOST: f64 = 1200.0;
/// The plunge feed as a share of the cutting feed.
const PLUNGE_SHARE: f64 = 0.25;

/// Which of the two feeds of an operation nobody gave.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenFeeds {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plunge_feed: bool,
}

impl OpenFeeds {
    /// Nobody gave a feed.
    pub const BOTH: Self = Self { feed: true, plunge_feed: true };

    #[must_use]
    pub fn any(self) -> bool {
        self.feed || self.plunge_feed
    }

    /// Those that `given` does not name.
    #[must_use]
    pub fn without(self, given: Self) -> Self {
        Self { feed: self.feed && !given.feed, plunge_feed: self.plunge_feed && !given.plunge_feed }
    }
}

/// The marks of the operation `entity`.
#[must_use]
pub fn of(world: &World, entity: &Entity) -> OpenFeeds {
    entity.entity_view(world).try_get::<&OpenFeeds>(|o| *o).unwrap_or_default()
}

/// Can an operation with the parameters `p` have the marks? Each mill kind with a cutting and a
/// plunge feed can. Not a Drill and a Thread: the post refuses more than their tool states, and they
/// have a rule of their own (`operation::feed_rating`).
#[must_use]
pub fn takes(p: &OpParams) -> bool {
    pair(p).is_some()
}

/// Set the marks of the operation `entity`; without a mark it has no component, and only a kind
/// that can have them does ([`takes`]).
pub fn set(world: &World, entity: &Entity, open: OpenFeeds) {
    let view = entity.entity_view(world);
    if open.any() && view.try_get::<&Operation>(|o| takes(&o.params)).unwrap_or_default() {
        view.set(open);
    } else {
        view.remove(world.component::<OpenFeeds>());
    }
}

/// The plunge feed of the cutting feed `feed`: whole mm/min, rounded down. It is at
/// least 1, because a post can write less as F0, and never above `feed`.
#[must_use]
pub fn plunge_of(feed: f64) -> f64 {
    (PLUNGE_SHARE * feed.min(MOST) + 1e-6).floor().max(1.0).min(feed)
}

fn usable(feed: f64) -> Option<f64> {
    (feed.is_finite() && feed > 0.0).then_some(feed)
}

/// The most that an open feed runs on `tool` in `material`: the feed of the row in force,
/// else that of the tool. A tool that states less than 1 mm/min gives 1, because a post
/// can write less as F0. `None`: the tool states no feed.
#[must_use]
pub fn cap(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    stated(tool, material).map(|f| f.max(1.0))
}

/// The feed that `tool` states for `material`: that of the row in force, else its own.
pub(crate) fn stated(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    row_in(tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed))
}

/// The cutting and the plunge feed of a kind that can have the marks.
fn feeds_mut(p: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match p {
        OpParams::Face { feed, plunge_feed, .. }
        | OpParams::Contour { feed, plunge_feed, .. }
        | OpParams::Pocket { feed, plunge_feed, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, .. }
        | OpParams::Offset2D { feed, plunge_feed, .. }
        | OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Circular { feed, plunge_feed, .. }
        | OpParams::Slot { feed, plunge_feed, .. }
        | OpParams::TrochoidalSlot { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Pocket3D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        OpParams::SlotUndercut(op) => Some((&mut op.feed, &mut op.plunge_feed)),
        _ => None,
    }
}

/// The cutting and the plunge feed of a kind that can have the marks.
#[must_use]
pub fn pair(p: &OpParams) -> Option<(f64, f64)> {
    feeds_mut(&mut p.clone()).map(|(f, d)| (*f, *d))
}

/// Write the two feeds of `p`.
pub fn put(p: &mut OpParams, (feed, plunge): (f64, f64)) {
    if let Some((f, d)) = feeds_mut(p) {
        (*f, *d) = (feed, plunge);
    }
}

/// The feeds that run where `stored` are the stored ones.
#[must_use]
pub fn capped((feed, plunge): (f64, f64), open: OpenFeeds, cap: Option<f64>) -> (f64, f64) {
    let Some(cap) = cap else { return (feed, plunge) };
    let runs = if open.feed { feed.min(cap) } else { feed };
    (runs, if open.plunge_feed { plunge.min(plunge_of(runs.min(cap))) } else { plunge })
}

/// The least feed of a tool that holds a new operation. A tool that states less leaves it at the start
/// value, and the post waits for the feed of the user ([`held`]): the entry of a pocket can take a tenth of the
/// feed, and a post can write that as F0. A Face has no such entry, and stays as #9636 has it.
const LEAST: f64 = 10.0;

/// What a tool gives in a material: [`cap`], and does it come from a row that names the material?
#[derive(Clone, Copy)]
pub(crate) struct Gives {
    pub(crate) cap: Option<f64>,
    named: bool,
}

fn gives(tool: &Tool, material: Option<WorkMaterial>) -> Gives {
    let named = row_in(tool, material).is_some_and(|r| r.material.is_some() && usable(r.feed).is_some());
    Gives { cap: cap(tool, material), named }
}

/// [`cap`] for an operation with the parameters `p`. `None`: the tool holds nothing.
fn holds(p: &OpParams, cap: Option<f64>) -> Option<f64> {
    cap.filter(|feed| *feed >= LEAST || matches!(p, OpParams::Face { .. }))
}

/// The feeds that `p` runs. Only a row that names the material gives more than the start values: a row of
/// another tool can have left a higher stored feed. A Face stays as #9636 has it.
fn runs(p: &OpParams, stored: (f64, f64), open: OpenFeeds, gives: Gives) -> (f64, f64) {
    let (feed, plunge) = capped(stored, open, holds(p, gives.cap));
    if gives.named && holds(p, gives.cap).is_some() || matches!(p, OpParams::Face { .. }) {
        return (feed, plunge);
    }
    (if open.feed { feed.min(MOST) } else { feed }, if open.plunge_feed { plunge.min(plunge_of(MOST)) } else { plunge })
}

/// The feeds that the stored operation `op` runs when its tool has the numbers of `tool`.
#[must_use]
pub fn with_tool(world: &World, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<(f64, f64)> {
    let gives = gives(tool, crate::stock_material::in_force(world, op.setup.as_deref()));
    pair(&op.params).map(|stored| runs(&op.params, stored, open, gives))
}

/// The parameters of `op`, the operation `entity` as it runs, for a check that reads one feed of the
/// operation: the highest feed that cuts, and never more than the stored one. Where nobody gave the cutting
/// feed, a feed that the user gave for the entry or the finish can be over it. A given one runs as it is stored.
#[must_use]
pub fn for_one_feed(world: &World, entity: &Entity, op: &Operation) -> OpParams {
    let mut p = op.params.clone();
    let stored = model::stored_operation_of(world, entity).and_then(|s| pair(&s.params));
    if let (Some((most, _)), Some((runs, plunge))) = (stored, pair(&p)) {
        let cuts = crate::chip_pair::feeds::posted(&p).into_iter().map(|f| f.feed).fold(runs, f64::max);
        put(&mut p, (cuts.min(most), plunge));
    }
    p
}

/// Lower the open feeds of `p` to what they run with the tool `tool` on the setup `setup`.
pub fn lower(world: &World, p: &mut OpParams, open: OpenFeeds, tool: &str, setup: Option<&str>) {
    let Some(stored) = pair(p).filter(|_| open.any()) else { return };
    let gives = gives_in(world, tool, setup);
    put(p, runs(p, stored, open, gives));
}

/// Why the operation `op` with the marks `open` does not post: nobody gave its cutting feed or its plunge feed,
/// and its `tool` (or the row of it in force) states one under [`LEAST`]. A start value is far over that, and a
/// post can round so low a feed to zero or over a limit, so no feed is chosen here: the user types it (#9497).
#[must_use]
pub fn held(world: &World, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<String> {
    let material = crate::stock_material::in_force(world, op.setup.as_deref());
    let feed = stated(tool, material).filter(|feed| open.any() && takes(&op.params) && !matches!(op.params, OpParams::Face { .. }) && *feed < LEAST)?;
    let row = row_in(tool, material).filter(|r| usable(r.feed).is_some()).and_then(|r| r.material);
    let row = row.map_or_else(String::new, |m| format!("the {} row of ", m.label()));
    let f = |feed: f64| units::feed(feed, units::of(world));
    // F9.99 is written as the limit in the two decimals of an inch feed.
    let states = if f(feed) == f(LEAST) { "less than".to_owned() } else { format!("F{}, under", f(feed)) };
    let missing = match (open.feed, open.plunge_feed) {
        (true, true) => "the feed and the plunge feed",
        (true, false) => "the feed",
        _ => "the plunge feed",
    };
    Some(format!("{row}the tool {} states {states} F{}, so CamCraft does not choose the feed by itself - type {missing} of the operation", op.tool, f(LEAST)))
}

/// The word on the operation `op` as it runs, named `name`, with the marks `open`: [`held`], which refuses the
/// post, or its `tool` states no feed that can hold it, so a start value (or the stored one) runs. That one is a
/// note only: its factor never blocks a post.
pub(crate) fn finding(world: &World, name: &str, op: &Operation, open: OpenFeeds, tool: &Tool) -> Option<Finding> {
    let runs = pair(&op.params).filter(|_| open.any())?;
    let states = cap(tool, crate::stock_material::in_force(world, op.setup.as_deref()));
    if let Some(why) = held(world, op, open, tool) {
        return Some(Finding { factor: f64::INFINITY, message: format!("{name}: {why}"), phrase: why });
    }
    if states.is_some() {
        return None;
    }
    let f = |feed: f64| format!("F{}", units::feed(feed, units::of(world)));
    // A row of a material or a tool of before can have left another number than the start value.
    let which = if open.feed && runs.0 != MOST { "stored" } else { "start" };
    let what = match (open.feed, open.plunge_feed) {
        (true, true) => format!("the {which} values run: {}, and {} to plunge", f(runs.0), f(runs.1)),
        (true, false) => format!("the {which} value runs: {}", f(runs.0)),
        _ => format!("the start value runs to plunge: {}", f(runs.1)),
    };
    Some(Finding {
        factor: 1.0,
        message: format!("{name}: tool {} states no feed that can be used, so {what} - state the feed of the tool", op.tool),
        phrase: format!("the feed is a {which} value: {} states no feed that can be used", op.tool),
    })
}

pub(crate) type Caps = HashMap<(usize, String, Option<String>), Gives>;

thread_local! {
    static CAPS: RefCell<Option<Caps>> = const { RefCell::new(None) };
}

/// While it lives, the cap of a tool on a setup is worked out one time on this thread. For
/// code that reads many operations and changes nothing of the document (a list that is
/// drawn).
pub struct OneLook(bool);

impl OneLook {
    #[must_use]
    pub fn new() -> Self {
        Self(CAPS.with_borrow_mut(|caps| caps.is_none() && caps.insert(Caps::new()).is_empty()))
    }
}

impl Default for OneLook {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for OneLook {
    fn drop(&mut self) {
        if self.0 {
            CAPS.take();
        }
    }
}

fn gives_in(world: &World, tool: &str, setup: Option<&str>) -> Gives {
    let look = || {
        let tool = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e));
        tool.map_or(Gives { cap: None, named: false }, |tool| gives(&tool, crate::stock_material::in_force(world, setup)))
    };
    let key = (std::ptr::from_ref(world).addr(), tool.to_owned(), setup.map(str::to_owned));
    if let Some(known) = CAPS.with_borrow(|caps| caps.as_ref().and_then(|c| c.get(&key).copied())) {
        return known;
    }
    let gives = crate::looked_up::gives(world, &key, look);
    CAPS.with_borrow_mut(|caps| {
        if let Some(caps) = caps {
            caps.insert(key, gives);
        }
    });
    gives
}

/// The stored operation `op` with the feeds that it runs.
#[must_use]
pub fn running(world: &World, mut op: Operation, open: OpenFeeds) -> Operation {
    let (tool, setup) = (op.tool.clone(), op.setup.clone());
    lower(world, &mut op.params, open, &tool, setup.as_deref());
    op
}

/// Which of the two feeds of `p` stands at the address `at`: for a field of a page, which
/// knows the number that it writes and not its name.
#[must_use]
pub fn feed_at(p: &mut OpParams, at: usize) -> OpenFeeds {
    let here = |v: &f64| std::ptr::from_ref(v).addr() == at;
    feeds_mut(p).map_or_else(OpenFeeds::default, |(f, d)| OpenFeeds { feed: here(f), plunge_feed: here(d) })
}

/// The feeds that a parameter patch names.
#[must_use]
pub fn named(patch: &serde_json::Value) -> OpenFeeds {
    let has = |key: &str| patch.get(key).is_some_and(|v| !v.is_null());
    OpenFeeds { feed: has("feed"), plunge_feed: has("plunge_feed") }
}
