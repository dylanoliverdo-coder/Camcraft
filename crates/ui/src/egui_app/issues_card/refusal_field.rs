//! #6442: the row action of a refusal that names its field. It shows the
//! Properties pane, opens the operation and, when the refusal names a spot,
//! looks at it (the Deviate bar's `frame_at`). The field itself waits for
//! the operation's own page: when that page draws the draft of that
//! operation, it opens the group that holds the field and asks for the row
//! (the field-find of #6443: the page scrolls to the row; a number field
//! also takes the focus). It writes no value: the user corrects the field
//! and generates again. Selecting is the app's ephemeral `Select`, which is
//! not on the undo timeline.
//! Provenance: our own design over the field-find request; no vendor
//! material.

use camcraft_app::model;
use camcraft_app::machining2d::GenError;
use camcraft_app::operation::{self, OpType};
use camcraft_app::schema::Operation;
use camcraft_app::world::{Entity, EntityViewGet, World};
use egui::{Context, Id};

use super::causes::{CLEARANCE_FIELD, STEPDOWN_FIELD, TOOL_FIELD};

use crate::actions;
use crate::egui_app::layout::{field_find, field_mark};
use crate::egui_app::op_tabs::{SEC_GEO, SEC_HEIGHTS};
use crate::state::{LayoutRequest, Panel, State, UiTarget};

/// One field that a refusal can name: the key the generator stores, the
/// kind whose page draws it, and the section that holds the row. The key
/// is the row's label on the page.
const FIELDS: &[(&str, OpType, usize)] = &[("Side", OpType::Chamfer2D, SEC_GEO), ("Side", OpType::Contour, SEC_GEO)];

/// The kinds whose generators name a height or the stepdown, and whose Heights
/// section has its row. A new pair needs a row in `every_named_height_has_its_row`.
const HEIGHT_FIELDS: &[(&str, &[OpType])] = &[
    (GenError::CLEARANCE_FIELD, &[OpType::Face, OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Trace, OpType::Chamfer2D, OpType::Circular, OpType::Bore]),
    (GenError::RETRACT_FIELD, &[OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Trace, OpType::Chamfer2D, OpType::Circular, OpType::Bore]),
    (GenError::BOTTOM_FIELD, &[OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Trace, OpType::Circular]),
    (GenError::STEPDOWN_FIELD, &[OpType::Face]),
    (field_mark::TOP, &[OpType::Face]),
];

/// What the Face generator calls its first cut level.
const FACE_TOP: &str = "Top Z (first cut level)";

/// Frames a click waits for its operation's page (the selection lands and
/// the page draws in the next frames). An older want is dropped.
const FRESH_FRAMES: u64 = 10;

/// The row to find and its section, for the stored `key` of an operation
/// of `kind`; `None` when this kind's page has no such row.
fn find(kind: OpType, key: &str) -> Option<(&'static str, usize)> {
    let key = if key == FACE_TOP { field_mark::TOP } else { key };
    match key {
        // The Tool row stands in the page's header, over each section; a kind
        // that mounts a tool has it.
        TOOL_FIELD => return kind.info().mounts_tool().then_some((TOOL_FIELD, SEC_GEO)),
        // A Rotary Offset has a clearance radius and a wire cut has none.
        CLEARANCE_FIELD if !matches!(kind, OpType::RotaryOffset | OpType::WireContour) => return Some((CLEARANCE_FIELD, SEC_HEIGHTS)),
        STEPDOWN_FIELD if STEPDOWN_KINDS.contains(&kind) => return Some((STEPDOWN_FIELD, SEC_HEIGHTS)),
        _ => {}
    }
    let height = HEIGHT_FIELDS.iter().find(|(k, kinds)| *k == key && kinds.contains(&kind)).map(|&(k, _)| (k, SEC_HEIGHTS));
    height.or_else(|| FIELDS.iter().find(|(k, t, _)| *k == key && *t == kind).map(|&(k, _, section)| (k, section)))
}

/// The kinds whose Heights section draws a "Stepdown" row.
const STEPDOWN_KINDS: &[OpType] =
    &[OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Circular, OpType::Bore, OpType::Pocket3D];

/// The key of the field `key` when the page of `e` has it.
pub(crate) fn field_of(w: &World, e: &Entity, key: &str) -> Option<&'static str> {
    target(w, e, key).map(|(key, _)| key)
}

/// The tool of the operation `e`, by name.
pub(crate) fn tool_of(w: &World, e: &Entity) -> String {
    e.entity_view(w).try_get::<&Operation>(|o| o.tool.clone()).unwrap_or_default()
}

/// The row and section that the stored `key` names on the page of the
/// operation `e`, or `None`. The row chooses its action and the click finds
/// the row with this one lookup. It borrows the operation: no clone.
pub(crate) fn target(w: &World, e: &Entity, key: &str) -> Option<(&'static str, usize)> {
    e.entity_view(w).try_get::<&Operation>(|o| o.params.kind()).and_then(|kind| find(kind, key))
}

/// #6442: the row action of a failed operation: the field when the stored
/// refusal names one that this operation's page has. "Regenerate" only when
/// the operations ahead were not ready (`ahead`): any other failure stands
/// while the inputs are the same, so the page opens instead.
pub(crate) fn fix_of(w: &World, e: &Entity, name: String, key: Option<&str>, ahead: bool) -> super::rows::Fix {
    use super::rows::Fix;
    match key.and_then(|k| field_of(w, e, k)) {
        Some(key) => Fix::Field(name, key),
        None if ahead => Fix::Regenerate(name),
        None => Fix::Open(name),
    }
}

/// A click that waits for the page of `op`.
#[derive(Clone)]
struct Want {
    op: String,
    label: &'static str,
    section: usize,
    frame: u64,
}

fn key() -> Id {
    Id::unique("camcraft.refusal_field")
}

/// Open the operation `name` at its field `key`, and look at the spot of its
/// stored failure, if it has one.
pub(crate) fn open(state: &mut State, ctx: &Context, name: &str, key_name: &str) {
    actions::target(state, UiTarget::Operation(name.to_owned()));
    // A folded, closed or hidden Properties pane opens: the field is there.
    state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    ctx.data_mut(|d| d.remove::<Want>(key()));
    let Some(entity) = model::find_by_name(&state.world, name) else { return };
    if let Some(at) = operation::failure_of(&state.world, &entity).and_then(|f| f.at) {
        actions::frame_at(state, at);
    }
    if let Some((label, section)) = target(&state.world, &entity, key_name) {
        let want = Want { op: name.to_owned(), label, section, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }
}

/// Called by the operation page of `page_op` before it draws its groups:
/// a waiting click for that operation, with the draft of that operation
/// loaded, opens the group of the field, asks for its row and marks it
/// (`layout::field_mark`). A click for
/// another operation waits; a stale one is dropped. No want: no work.
pub(crate) fn pump(ctx: &Context, state: &mut State, page_op: &str) {
    field_mark::on_page(ctx, page_op, state.doc_version);
    let Some(want) = ctx.data_mut(|d| d.get_temp::<Want>(key())) else { return };
    if ctx.cumulative_frame_nr().saturating_sub(want.frame) > FRESH_FRAMES {
        ctx.data_mut(|d| d.remove::<Want>(key()));
        return;
    }
    if want.op != page_op || state.op_ui.name != page_op {
        return;
    }
    ctx.data_mut(|d| d.remove::<Want>(key()));
    // The group opens also when `op_tab` already names it but the user
    // folded it.
    state.show_refused(want.section);
    field_find::request_row(ctx, want.label, page_op);
    field_mark::set(ctx, page_op, want.label, want.section, state.doc_version);
}

/// Wait for the page of `op`, of `kind`, as a click on a refusal that names
/// `key` does; the label of its row. For the table of rows.
#[cfg(test)]
pub(crate) fn want(ctx: &Context, op: &str, kind: OpType, key_name: &str) -> Option<&'static str> {
    let (label, section) = find(kind, key_name)?;
    let want = Want { op: op.to_owned(), label, section, frame: ctx.cumulative_frame_nr() };
    ctx.data_mut(|d| d.insert_temp(key(), want));
    Some(label)
}

/// The number of waiting clicks (0 or 1); for the leak pin.
#[cfg(test)]
pub(crate) fn open_wants(ctx: &Context) -> usize {
    usize::from(ctx.data_mut(|d| d.get_temp::<Want>(key())).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_finds_its_row_only_on_the_kind_that_draws_it() {
        assert_eq!(find(OpType::Chamfer2D, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Contour, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Pocket, "Side"), None, "another kind");
        assert_eq!(find(OpType::Chamfer2D, "Stepdown"), None, "another key");
        assert_eq!(find(OpType::Face, "Retract Z"), None, "a Face has no retract row");
    }

    fn pass(ctx: &Context) {
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    }

    fn wait_for(ctx: &Context, op: &str) {
        let want = Want { op: op.to_owned(), label: "Side", section: SEC_GEO, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }

    /// The page of another operation, or a draft of another operation,
    /// leaves the click waiting; the page of its operation runs it once.
    #[test]
    fn a_click_runs_only_on_the_page_of_its_operation() {
        let ctx = Context::default();
        let mut state = State::new();
        state.op_tab = 3;
        wait_for(&ctx, "A");
        state.op_ui.name = "B".into();
        pump(&ctx, &mut state, "B");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (1, 0, 3), "another page");
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (1, 0), "the draft is still B's");
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (0, 1, SEC_GEO), "its page");
        assert!(field_find::take(&ctx, "Side"));
        pump(&ctx, &mut state, "A");
        assert_eq!(field_find::open_requests(&ctx), 0, "it runs once");
    }

    /// A click whose page never comes is dropped: nothing grows.
    #[test]
    fn a_stale_click_is_dropped() {
        let ctx = Context::default();
        let mut state = State::new();
        wait_for(&ctx, "A");
        for _ in 0..=FRESH_FRAMES {
            pass(&ctx);
        }
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (0, 0));
    }
}
