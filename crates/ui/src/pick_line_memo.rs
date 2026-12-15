//! The pick overlay lines memoized per input (#2250):
//! `interact::selection_feature_lines` outlined every shown pick again on
//! each scene collection - a model lookup, a pose and, for a welded face,
//! a regrouping of its patch rings. Our own design notes
//! (`docs/decisions/2238-frame-cost-rule.md`); no vendor material
//! consulted.
//!
//! The key is the input itself (rule 2): the pick list by value, the
//! pick ink, the vertex cross arm when a vertex is picked, and for each
//! picked model its display-off flag, its entity, the allocation of its
//! `Arc<Features>` (immutable; a landing replaces it) and the pose the
//! viewport draws it in (a DXF sketch: its drawing allocation and its
//! stock-relative world pose). A hit is the line set a fresh build gives. The
//! lines are display only: no generator, check or post reads them.
//!
//! #6290: during playback the picks ride the playhead's work turn with
//! the steel they lie on (`crate::work_turn`, the mesh's membership
//! rule), so a fixed fixture's picks stay put. The memo holds the
//! unturned lines (fixed steel first, turning steel after) and, per
//! entry, the turned set keyed by the turn's bits - a paused playhead
//! turns nothing again, a scrubbed one turns once per frame.

use std::cell::{Cell, RefCell};
use std::sync::{Arc, Weak};

use camcraft_app::geometry::feature::Features;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::schema::Location;
use flecs_ecs::prelude::Entity;

use crate::state::State;

/// How many inputs the memo remembers: the open operation's picks, a
/// setup draft and a few recent pick lists.
const CAP: usize = 8;

/// A feature set, compared by allocation. The held `Weak` keeps the
/// address from being reused while the entry lives.
struct Feats(Weak<Features>);

impl PartialEq for Feats {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// A DXF sketch drawing, compared by allocation (#1864): a re-import
/// replaces the `Arc`, so the chains the build reads changed.
struct Drawing(Weak<camcraft_app::sketch_data::SketchData>);

impl PartialEq for Drawing {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

/// One picked model as the build reads it.
#[derive(PartialEq)]
struct Body {
    name: String,
    hidden: bool,
    entity: Option<Entity>,
    features: Option<Feats>,
    sketch: Option<Drawing>,
    pose: Option<Location>,
    /// Whether its picks ride the playhead's work turn (#6290).
    turns: bool,
}

/// Every read of the build, taken without building.
#[derive(PartialEq)]
struct Key {
    items: Vec<GeoSel>,
    ink: [f32; 3],
    arm: Option<f64>,
    bodies: Vec<Body>,
}

impl Key {
    fn of(state: &State, items: &[GeoSel], ink: [f32; 3], arm: impl FnOnce() -> f64) -> Self {
        let mut names: Vec<&str> = Vec::new();
        for g in items {
            if !names.contains(&g.entity.as_str()) {
                names.push(&g.entity);
            }
        }
        let bodies = names
            .into_iter()
            .map(|name| {
                let entity = model::find_by_name(&state.world, name);
                // A sketch's lines ride `sketch::world_pose` (the stock top);
                // key on that, so a stock move or height change rebuilds.
                let sketch_pose = entity.and_then(|e| camcraft_app::sketch::world_pose(&state.world, &e));
                Body {
                    name: name.to_owned(),
                    hidden: state.hidden_in_view(name),
                    entity,
                    features: entity
                        .and_then(|e| model::features_of(&state.world, &e))
                        .map(|f| Feats(Arc::downgrade(&f))),
                    sketch: camcraft_app::sketch::find(&state.world, name)
                        .map(|(_, s)| Drawing(Arc::downgrade(&s.data))),
                    pose: sketch_pose
                        .or_else(|| entity.and_then(|e| camcraft_app::setup_align::view_pose(&state.world, &e))),
                    turns: crate::work_turn::pick_turns(state, name),
                }
            })
            .collect();
        let vertex = items.iter().any(|g| matches!(g.feature, FeatureSel::Vertex(_)));
        Self { items: items.to_vec(), ink, arm: vertex.then(arm), bodies }
    }
}

struct Entry {
    key: Key,
    /// The unturned lines: the fixed steel's picks, then from `split`
    /// on the turning steel's.
    lines: Arc<[[f32; 6]]>,
    split: usize,
    /// The lines under one work turn, keyed by its bits (#6290).
    turned: Option<(crate::frame_cache::TurnBits, Arc<[[f32; 6]]>)>,
}

/// The unturned lines of `items`, fixed steel first, and where the
/// turning steel's lines start.
fn build_split(
    state: &State,
    items: &[GeoSel],
    mut build: impl FnMut(&[GeoSel]) -> Vec<[f32; 6]>,
) -> (Vec<[f32; 6]>, usize) {
    let (moving, fixed): (Vec<GeoSel>, Vec<GeoSel>) = items.iter().cloned().partition(|g| crate::work_turn::pick_turns(state, &g.entity));
    let mut lines = if fixed.is_empty() { Vec::new() } else { build(&fixed) };
    let split = lines.len();
    lines.extend(build(&moving));
    (lines, split)
}

/// `lines` with the part from `split` on turned by `view`.
fn turn_from(lines: &[[f32; 6]], split: usize, view: &crate::work_turn::TurnView) -> Vec<[f32; 6]> {
    TURNS.with(|n| n.set(n.get().saturating_add(1)));
    let mut out = lines.to_vec();
    if let Some(moving) = out.get_mut(split..) {
        crate::work_turn::turn_lines(moving, Some(view));
    }
    out
}

/// One real build of `items` under the playhead's turn, no memo: the
/// answer a memo hit must equal.
#[cfg(test)]
pub(crate) fn fresh(
    state: &State,
    items: &[GeoSel],
    build: impl FnMut(&[GeoSel]) -> Vec<[f32; 6]>,
) -> Vec<[f32; 6]> {
    let (lines, split) = build_split(state, items, build);
    match crate::work_turn::play_view(state) {
        Some(v) => turn_from(&lines, split, &v),
        None => lines,
    }
}

thread_local! {
    static MEMO: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    /// Real line builds on this thread - the counter the #2250 pins read.
    static BUILDS: Cell<u64> = const { Cell::new(0) };
    /// Work turns applied to a line set on this thread (#6290 pins).
    static TURNS: Cell<u64> = const { Cell::new(0) };
}

/// The lines of `items`: `build` on a miss, the remembered set on a hit.
/// `arm` (the vertex cross size) is asked only when a vertex is picked.
pub(crate) fn lines(
    state: &State,
    items: &[GeoSel],
    ink: [f32; 3],
    arm: impl FnOnce() -> f64,
    build: impl FnMut(&[GeoSel]) -> Vec<[f32; 6]>,
) -> Arc<[[f32; 6]]> {
    let key = Key::of(state, items, ink, arm);
    let view = crate::work_turn::play_view(state);
    // Take the entry out (the build runs outside the memo's borrow).
    let hit = MEMO.with(|m| {
        let mut m = m.borrow_mut();
        m.iter().position(|e| e.key == key).map(|i| m.remove(i))
    });
    let mut entry = hit.unwrap_or_else(|| {
        BUILDS.with(|n| n.set(n.get().saturating_add(1)));
        let (lines, split) = build_split(state, items, build);
        Entry { key, lines: lines.into(), split, turned: None }
    });
    let out = match view {
        // Nothing turns (no playhead turn, or only fixed steel).
        None => Arc::clone(&entry.lines),
        Some(_) if entry.split >= entry.lines.len() => Arc::clone(&entry.lines),
        Some(v) => match &entry.turned {
            Some((bits, lines)) if *bits == v.bits => Arc::clone(lines),
            _ => {
                let lines: Arc<[[f32; 6]]> = turn_from(&entry.lines, entry.split, &v).into();
                entry.turned = Some((v.bits, Arc::clone(&lines)));
                lines
            }
        },
    };
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() >= CAP {
            m.remove(0);
        }
        m.push(entry); // MRU bump
    });
    out
}

/// How many real line builds [`lines`] made on this thread.
#[must_use]
pub fn pick_line_builds() -> u64 {
    BUILDS.with(Cell::get)
}

/// How many work turns [`lines`] applied on this thread (#6290).
#[cfg(test)]
pub(crate) fn pick_line_turns() -> u64 {
    TURNS.with(Cell::get)
}

#[cfg(test)]
#[path = "pick_turn_tests.rs"]
mod turn_tests;
