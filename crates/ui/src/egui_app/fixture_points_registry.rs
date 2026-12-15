//! #5960: what the fixture vertex grids keep between frames - the draft
//! each grid last saw, its refusal, and the id text of each profile row.
//! One map under one key, pruned at each draw. Provenance: our own glue;
//! no HSMWorks material involved.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Context, Id};
use solidcraft_ui_kit::Grid;

use super::Vertex;

/// What the editors keep for each grid they draw: the draft it last saw
/// (bit patterns) and its refusal. One map under one key; a grid that
/// was not drawn in the last frame (a closed dialog, a row that is gone)
/// is dropped at the next draw, so the map never outgrows the grids on
/// screen, and a dialog that opens again starts clean.
#[derive(Clone, Default)]
struct Entry {
    frame: u64,
    seen: Vec<[u64; 3]>,
    refused: Option<String>,
}

/// The grids on screen, and the id texts of the profile rows (built once
/// for each row, not each frame; dropped with the grids).
#[derive(Clone, Default)]
struct Registry {
    grids: HashMap<String, Entry>,
    ids: HashMap<Id, (u64, Arc<str>)>,
}

fn registry_key() -> Id {
    Id::NULL.with("fixture_points_registry")
}

/// The grid's view state.
pub(crate) fn state(id: &str) -> Id {
    Id::NULL.with(("fixture_points_grid", id))
}

// Builds that the editors do for a change of input, not for a frame
// (tests: no build while nothing changes).
#[cfg(test)]
thread_local! {
    pub(crate) static DRAFT_REWRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static ID_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn bits1<P: Vertex>(p: &P) -> [u64; 3] {
    [p.get(0).to_bits(), p.get(1).to_bits(), p.get(2).to_bits()]
}

/// Whether `pts` is the draft that `seen` holds; it builds nothing.
fn same<P: Vertex>(seen: &[[u64; 3]], pts: &[P]) -> bool {
    seen.len() == pts.len() && seen.iter().zip(pts).all(|(s, p)| *s == bits1(p))
}

/// The id text of a profile row's grid, `"{kind}-{name}"`: built the first
/// time and kept while the row is drawn.
pub(crate) fn row_id(ctx: &Context, kind: &'static str, name: &str) -> Arc<str> {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let reg = d.get_temp_mut_or_default::<Registry>(registry_key());
        let key = Id::NULL.with((kind, name));
        if let Some(e) = reg.ids.get_mut(&key) {
            e.0 = now;
            return e.1.clone();
        }
        #[cfg(test)]
        ID_BUILDS.with(|c| c.set(c.get() + 1));
        let id: Arc<str> = Arc::from(format!("{kind}-{name}"));
        reg.ids.insert(key, (now, id.clone()));
        id
    })
}

/// Note `pts` as the draft grid `id` shows now; drop the grids that
/// were not drawn in the last frame. `true` when the draft differs from
/// the one the grid last saw (a new grid counts as different). A frame
/// with the same draft builds nothing.
pub(super) fn seen<P: Vertex>(ctx: &Context, id: &str, pts: &[P]) -> bool {
    let now = ctx.cumulative_frame_nr();
    let (moved, gone) = ctx.data_mut(|d| {
        let reg = d.get_temp_mut_or_default::<Registry>(registry_key());
        let mut gone = Vec::new();
        reg.grids.retain(|k, e| {
            let keep = k == id || e.frame + 1 >= now;
            if !keep {
                gone.push(k.clone());
            }
            keep
        });
        reg.ids.retain(|_, e| e.0 + 1 >= now);
        // A grid that missed a frame starts again.
        if reg.grids.get(id).is_none_or(|e| e.frame + 1 < now) {
            reg.grids.insert(id.to_owned(), Entry::default());
        }
        let Some(e) = reg.grids.get_mut(id) else {
            return (true, gone);
        };
        e.frame = now;
        let moved = !same(&e.seen, pts);
        if moved {
            #[cfg(test)]
            DRAFT_REWRITES.with(|c| c.set(c.get() + 1));
            e.seen.clear();
            e.seen.extend(pts.iter().map(bits1));
        }
        (moved, gone)
    });
    for k in gone {
        Grid::forget(ctx, state(&k));
    }
    moved
}

/// The last refusal of grid `id`, shown over the grid until the next
/// accepted edit, an Escape, or a press of a remove button.
pub(crate) fn refused(ctx: &Context, id: &str) -> Option<String> {
    ctx.data(|d| d.get_temp::<Registry>(registry_key()).and_then(|r| r.grids.get(id).and_then(|e| e.refused.clone())))
}

pub(super) fn set_refused(ctx: &Context, id: &str, why: Option<String>) {
    ctx.data_mut(|d| {
        if let Some(e) = d.get_temp_mut_or_default::<Registry>(registry_key()).grids.get_mut(id) {
            e.refused = why;
        }
    });
}

/// How many grids the registry holds (tests: it never outgrows the grids
/// on screen).
#[cfg(test)]
pub(crate) fn registry_len(ctx: &Context) -> usize {
    ctx.data(|d| d.get_temp::<Registry>(registry_key()).map_or(0, |r| r.grids.len()))
}

