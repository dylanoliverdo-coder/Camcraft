//! #7018: the Browser's Stock row says the stock's X x Y x Z in the
//! document's units, read from the same box the setup uses (fitted or set).
//! The text is built once per document change and per unit, never again on
//! a still frame (`crates/ui/AGENTS.md`, Frame cost).
//! Provenance: our own UI over `model::stock_world_aabb_for`; no vendor material.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use camcraft_app::model;
use camcraft_app::units::{self, Unit};

use crate::state::State;

/// The row texts of one document revision, one per setup context.
#[derive(Default)]
pub(crate) struct StockDims {
    key: Cell<Option<(u64, Unit)>>,
    rows: RefCell<HashMap<String, String>>,
    /// How many texts were built (the still-frame counter test reads it).
    pub(crate) builds: Cell<u32>,
}

/// One size as the row shows it: the unit's decimals, trailing zeros cut.
fn dim(v_mm: f64, u: Unit) -> String {
    let raw = units::len(v_mm, u, 2);
    let t = if raw.contains('.') { raw.trim_end_matches('0').trim_end_matches('.') } else { raw.as_str() };
    if t.is_empty() || t == "-0" { "0".to_owned() } else { t.to_owned() }
}

/// `154 × 23 × 70.5 mm` for a stock box, or `None` for a box that is not
/// finite (the row then says nothing wrong; it keeps "not set").
fn text(b: &camcraft_app::geometry::Aabb, u: Unit) -> Option<String> {
    let d = [b.max.x - b.min.x, b.max.y - b.min.y, b.max.z - b.min.z];
    d.iter().all(|v| v.is_finite()).then(|| format!("{} × {} × {} {}", dim(d[0], u), dim(d[1], u), dim(d[2], u), u.suffix().trim()))
}

/// The Stock row's suffix for setup `ctx`: the size, or `"not set"`.
pub(super) fn stock_row_text(state: &State, ctx: Option<&str>) -> String {
    let u = state.units();
    let cache = &state.stock_dims;
    let key = (state.doc_version, u);
    if cache.key.get() != Some(key) {
        cache.rows.borrow_mut().clear();
        cache.key.set(Some(key));
    }
    let slot = ctx.unwrap_or("");
    if let Some(t) = cache.rows.borrow().get(slot) {
        return t.clone();
    }
    cache.builds.set(cache.builds.get().saturating_add(1));
    let t = model::stock_world_aabb_for(&state.world, ctx).and_then(|b| text(&b, u)).unwrap_or_else(|| "not set".to_owned());
    cache.rows.borrow_mut().insert(slot.to_owned(), t.clone());
    t
}
