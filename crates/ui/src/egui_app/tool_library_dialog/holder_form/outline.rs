//! #4390: the outline editor of a user holder - "Edit outline…" in the
//! holder form and in the component editor. The draft (the outline's
//! points while the editor is open) is ephemeral view state in egui's
//! memory, keyed by the component id; only "Apply outline" lands it, as
//! one undoable `EditDocumentComponent` that derives each tool built from
//! the holder again in the same undo step. The outline must keep the
//! steel the holder clamps (`ComponentGeometry::with_holder_outline`):
//! a refusal names the value, and nothing is queued then.
//! The points are rows of the SolidCraft kit `Grid` (#5960, `grid`).
//! Frame cost (`crates/ui/AGENTS.md`): the check of the draft is kept for
//! its input (`checks`); a still frame checks nothing.
//! Provenance: our own editor over our own component geometry and
//! commands; no HSMWorks material involved.

use std::cell::{Cell, RefCell};

use egui::{Context, Id, RichText, Ui};

use camcraft_app::component::{ADAPTIVE_PORT, ComponentKind};
use camcraft_app::component_geometry::{ComponentGeometry, clamped_d};
use camcraft_app::schema::DocumentComponent;
use camcraft_app::spun::SpunPoint;

use crate::state::{ComponentAction, ErrorScope, State};

#[path = "outline_grid.rs"]
pub(crate) mod grid;

pub(crate) const APPLY: &str = "Apply outline";
pub(crate) const CANCEL: &str = "Cancel outline";
pub(crate) const ADD: &str = "Add point";
/// The editor's heading.
pub(crate) const HEADING: &str = "OUTLINE POINTS";

type Input = (ComponentKind, ComponentGeometry, Vec<SpunPoint>);

thread_local! {
    static KEPT: RefCell<Option<(Input, Result<ComponentGeometry, String>)>> = const { RefCell::new(None) };
    static CHECKS: Cell<u64> = const { Cell::new(0) };
}

/// The outline checks run on this thread - a still frame adds none.
#[cfg(test)]
pub(crate) fn checks() -> u64 {
    CHECKS.with(Cell::get)
}

/// The accessible names of point `i`'s (from 1) height and radius cells
/// (the kit grid names a cell "{column}, {row}"; tests).
#[cfg(test)]
pub(crate) fn height(i: usize) -> String {
    format!("{}, {}", grid::HEIGHT_HEAD, grid::row_key(i))
}

#[cfg(test)]
pub(crate) fn radius(i: usize) -> String {
    format!("{}, {}", grid::RADIUS_HEAD, grid::row_key(i))
}

fn key(id: &str) -> Id {
    Id::NULL.with(("holder_outline", id))
}

/// A holder whose outline the editor can edit: its kind states the shank
/// it clamps, and it has the port its nose face is measured from.
pub(crate) fn editable(row: &DocumentComponent) -> bool {
    clamped_d(row.component.kind()).is_some() && row.geometry.port(ADAPTIVE_PORT).is_some()
}

/// The open draft of component `id`.
fn draft(ctx: &Context, id: &str) -> Option<Vec<SpunPoint>> {
    ctx.data(|d| d.get_temp::<Vec<SpunPoint>>(key(id)))
}

/// Open the editor on the row's outline (a holder with no body starts
/// from a plain cylinder over its nose-to-gauge span, wider than its bore).
pub(crate) fn open(ctx: &Context, row: &DocumentComponent) {
    let pts = match row.geometry.body() {
        Some(b) => b.profile().points().to_vec(),
        None => {
            let len = row.geometry.port(ADAPTIVE_PORT).map_or(50.0, |f| -f.origin()[2]).max(1.0);
            let r = clamped_d(row.component.kind()).map_or(10.0, |d| d * 0.5 + 5.0);
            let p = SpunPoint::line;
            vec![p(0.0, 0.0), p(0.0, r), p(len, r), p(len, 0.0)]
        }
    };
    ctx.data_mut(|d| d.insert_temp(key(row.component.id()), pts));
    // A new draft: no edit or reason of an older one stays (#5960).
    grid::forget(ctx, row.component.id());
}

pub(crate) fn close(ctx: &Context, id: &str) {
    ctx.data_mut(|d| d.remove::<Vec<SpunPoint>>(key(id)));
    grid::forget(ctx, id);
}

/// The open draft of `id` (tests).
#[cfg(test)]
pub(crate) fn draft_points(ctx: &Context, id: &str) -> Option<Vec<SpunPoint>> {
    draft(ctx, id)
}

/// Change the open draft of `id` (tests: a value typed into a row).
#[cfg(test)]
pub(crate) fn edit_draft(ctx: &Context, id: &str, f: impl FnOnce(&mut Vec<SpunPoint>)) {
    if let Some(mut pts) = draft(ctx, id) {
        f(&mut pts);
        ctx.data_mut(|d| d.insert_temp(key(id), pts));
    }
}

/// The geometry the draft makes on `row`, or why it is refused. Kept for
/// its input.
fn check(row: &DocumentComponent, pts: &[SpunPoint]) -> Result<ComponentGeometry, String> {
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some(((kind, g, p), out)) = k.as_ref()
            && kind == row.component.kind()
            && *g == row.geometry
            && p.as_slice() == pts
        {
            return out.clone();
        }
        CHECKS.with(|c| c.set(c.get().saturating_add(1)));
        let out = row.geometry.with_holder_outline(row.component.kind(), ADAPTIVE_PORT, pts.to_vec()).map_err(|e| e.to_string());
        *k = Some(((row.component.kind().clone(), row.geometry.clone(), pts.to_vec()), out.clone()));
        out
    })
}

/// A new point halfway along the last segment before the closing one.
fn add_point(pts: &mut Vec<SpunPoint>) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let (a, b) = (pts[n - 3], pts[n - 2]);
    pts.insert(n - 2, SpunPoint::line((a.z + b.z) * 0.5, (a.r + b.r) * 0.5));
}

/// The editor of `row`'s outline, when it is open. `true` while it is
/// open (the caller draws it in place of its own rows).
pub(crate) fn draw(ui: &mut Ui, state: &mut State, row: &DocumentComponent) -> bool {
    let id = row.component.id().to_owned();
    let Some(mut pts) = draft(ui.ctx(), &id) else {
        return false;
    };
    ui.label(RichText::new(HEADING).small().weak());
    ui.weak("height from the body's foot (the nose face) and radius, mm; the first and the last point stand on the axis");
    // The actions and the reasons stand above the points, so they stay in
    // view however many points the outline has (#6191 fit rule).
    let (mut add, mut apply, mut cancel) = (false, false, false);
    ui.horizontal(|ui| {
        add = ui.button(ADD).on_hover_text("a new point halfway along the last side").clicked();
        apply = ui.button(APPLY).on_hover_text("land the outline; each tool built from the holder follows (one undo step)").clicked();
        cancel = ui.button(CANCEL).on_hover_text("drop the outline changes").clicked();
    });
    let ink = super::super::super::colorvision::text_inks(ui, &state.session_prefs).error;
    let shown = pts.clone();
    let mut checked = check(row, &pts);
    for why in grid::refused(ui.ctx(), &id).iter().chain(checked.as_ref().err()) {
        super::super::super::error_text::error_text(ui, ink, why);
    }
    let open = grid::show(ui, &id, &mut pts);
    if add {
        add_point(&mut pts);
        grid::forget(ui.ctx(), &id);
    }
    // Apply takes a value still being typed, as Enter would; text that is
    // no length refuses the apply by the cell's name.
    if apply
        && let Some(edit) = open
        && let Err(why) = grid::commit_open(ui.ctx(), &id, &mut pts, edit)
    {
        state.refuse(ErrorScope::Tool, format!("outline not changed: {why}"));
        apply = false;
    }
    // A value the grid refused and the user has not put right yet blocks
    // the apply too, by its name.
    if apply && let Some(why) = grid::refused(ui.ctx(), &id) {
        state.refuse(ErrorScope::Tool, format!("outline not changed: {why}"));
        apply = false;
    }
    if pts != shown {
        checked = check(row, &pts);
    }
    let unchanged = row.geometry.body().is_some_and(|b| b.profile().points() == pts.as_slice());
    if cancel || (apply && unchanged) {
        close(ui.ctx(), &id);
        return false;
    }
    ui.ctx().data_mut(|d| d.insert_temp(key(&id), pts));
    if apply {
        match checked {
            Ok(g) => {
                state.queue_component(ComponentAction::Edit(Box::new((row.component.clone(), g))));
                close(ui.ctx(), &id);
            }
            Err(e) => state.refuse(ErrorScope::Tool, format!("outline not changed: {e}")),
        }
    }
    true
}
