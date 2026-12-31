//! #4338 (U12 of #3663): the holder form of the tool library window - a
//! user holder of the document with its name, its machine side (the
//! spindle taper), its tool side (the clamp and the shank range it
//! clamps) and its shape (gauge length, body and nose diameter) as
//! inputs, the holder's largest diameter as the drawing states it
//! (#4455), the drawing to scale with the spindle nose and the shank
//! range, and the tools that use it. The values are the window's own draft
//! (`ComponentDraft::shape`); only the footer's Apply lands them, as one
//! undoable `EditDocumentComponent` that derives each of those tools again
//! in the same undo step - or refuses by name, and changes nothing, when a
//! tool no longer fits. The outline is the holder library's outline of the
//! values (`HolderShape::component`): never smaller than the steel, and
//! refused when it would read back as other values (#4455). #4390: Edit
//! outline… edits the points (`outline`), Import model (STEP)… takes the
//! outline from a STEP model; either holder then opens in the component
//! editor, and both keep the steel the holder clamps.
//! Frame cost (`crates/ui/AGENTS.md`): the check of the draft is kept for
//! its shape (`checks`); the drawing is `holder_drawing`'s.
//! Provenance: our own form over our own holder shape and component
//! commands; no HSMWorks material involved.

use crate::egui_app::layout::button_enabled;
use std::cell::{Cell, RefCell};

use egui::{RichText, Ui, Vec2};

use camcraft_app::component::{ADAPTIVE_PORT, ToolComponent};
use camcraft_app::component_geometry::ComponentGeometry;
use camcraft_app::holder_library::{DRILL_CHUCK, DRILL_CHUCK_SIZES, ER_SIZES, HolderEntry, HolderShape, ShapeClamp, tapers};

use super::component_edit::{changed, close, current, open};
use crate::egui_app::layout::{CTRL_W, field_width, kit_choice, name_by_row, prop_row, text_row};
use crate::state::{ComponentAction, ComponentDraft, ErrorScope, State};

pub(crate) mod outline;

/// The field labels (their AccessKit names).
pub(crate) const NAME: &str = "Name";
pub(crate) const TAPER: &str = "Spindle taper";
pub(crate) const CLAMP: &str = "Clamp";
pub(crate) const FROM: &str = "Clamps from";
pub(crate) const TO: &str = "Clamps to";
pub(crate) const GAUGE: &str = "Gauge length";
/// The holder's largest diameter, flange included: read-only, the
/// drawing's value (#4455).
pub(crate) const LARGEST: &str = "Largest diameter";
/// The widest steel of the body below the flange.
pub(crate) const BODY: &str = "Body diameter";
pub(crate) const NOSE: &str = "Nose diameter";
pub(crate) const EDIT_OUTLINE: &str = "Edit outline…";
pub(crate) const IMPORT_STEP: &str = "Import model (STEP)…";
/// Why the outline buttons wait (#4390): a field draft and an outline edit never mix.
pub(crate) const OUTLINE_DIRTY: &str = "Apply or Revert the changes before editing the outline.";
/// The word of an unapplied holder draft (#6300): Apply or Revert is the way on.
pub(crate) const SWITCH_DIRTY: &str = "Unapplied changes";
const WELDON: &str = "Weldon side lock";
const SHRINK: &str = "shrink fit";

thread_local! {
    static KEPT: RefCell<Option<(HolderShape, Checked)>> = const { RefCell::new(None) };
    static CHECKS: Cell<u64> = const { Cell::new(0) };
}

/// The shape checks run on this thread - a still frame adds none.
#[cfg(test)]
pub(crate) fn checks() -> u64 {
    CHECKS.with(Cell::get)
}

/// The library entry and the geometry the shape draws, or why it is
/// refused.
type Checked = Result<(HolderEntry, ComponentGeometry), String>;

/// The library entry and the geometry the shape draws, or why the shape is
/// refused: the values and the outline, as Apply will check them. Kept for
/// the shape.
fn check(shape: &HolderShape) -> Checked {
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some((s, out)) = k.as_ref()
            && s == shape
        {
            return out.clone();
        }
        CHECKS.with(|c| c.set(c.get().saturating_add(1)));
        let out = shape.component(ADAPTIVE_PORT).and_then(|(_, g)| Ok((shape.entry()?, g))).map_err(|e| e.to_string());
        *k = Some((*shape, out.clone()));
        out
    })
}

/// The clamp as words.
fn clamp_text(c: ShapeClamp) -> String {
    match c {
        ShapeClamp::DrillChuck { .. } => DRILL_CHUCK.to_owned(),
        ShapeClamp::Er(er) => format!("{} collet", er.name),
        ShapeClamp::Weldon => WELDON.to_owned(),
        ShapeClamp::Shrink => SHRINK.to_owned(),
    }
}

/// The open holder draft, when the window shows the holder form.
fn draft(state: &State) -> Option<(&ComponentDraft, HolderShape)> {
    let d = state.tool_library.as_ref()?.component_edit.as_ref()?;
    Some((d, d.shape?))
}

/// Why the holder draft cannot be applied, or `None` (also when no holder
/// form is open, or the draft is the holder as it is).
pub(crate) fn refusal(state: &mut State) -> Option<String> {
    let (d, row, _, _) = current(state)?;
    let shape = d.shape?;
    if d == crate::state::draft_of(&row) {
        return None;
    }
    if d.name.trim().is_empty() {
        return Some("the holder needs a name".to_owned());
    }
    match check(&shape) {
        Err(why) => Some(why),
        // A body under the flange's envelope draws no other outline.
        Ok((_, g)) if g == row.geometry && shape.kind().ok().as_ref() == Some(row.component.kind()) && d.name.trim() == row.component.name() => {
            Some("the values draw the outline the holder has already (the flange envelope covers the body)".to_owned())
        }
        Ok(_) => None,
    }
}

/// The largest diameter (mm) of the holder that `shape` draws, flange
/// included: the value the drawing states, `None` while the values are
/// refused (#4455).
pub(crate) fn largest(shape: &HolderShape) -> Option<f64> {
    check(shape).ok().map(|(e, _)| super::holder_drawing::largest_d(&e))
}

/// The tools whose component stack uses the open holder.
pub(crate) fn users(state: &mut State) -> Vec<String> {
    current(state).map(|(_, _, _, users)| users).unwrap_or_default()
}

/// The footer's Apply: one undoable `EditDocumentComponent`, or the
/// refusal by name.
pub(super) fn apply(state: &mut State) {
    let Some((d, row, _, _)) = current(state) else {
        return;
    };
    let Some(shape) = d.shape else {
        return;
    };
    if d == crate::state::draft_of(&row) {
        return;
    }
    let built = shape
        .component(ADAPTIVE_PORT)
        .map_err(|e| e.to_string())
        .and_then(|(kind, geometry)| Ok((ToolComponent::new(&d.id, d.name.trim(), kind).map_err(|e| e.to_string())?, geometry)));
    match built {
        Ok(edit) => state.queue_component(ComponentAction::Edit(Box::new(edit))),
        Err(e) => state.refuse(ErrorScope::Tool, format!("holder not changed: {e}")),
    }
}

/// The footer's Duplicate: a new user holder, copied from the applied one.
pub(super) fn duplicate(state: &mut State) {
    if let Some((d, _)) = draft(state) {
        let id = d.id.clone();
        state.queue_component(ComponentAction::CopyAsUser { id });
    }
}

/// A value row on the kit row: the label, the input with `mm` inside it.
fn number(ui: &mut Ui, label: &str, v: &mut f64, enabled: bool, why: &str) -> bool {
    use crate::egui_app::fields::numeric::{Field, add};
    prop_row(ui, label, |ui| {
        let size = Vec2::new(field_width(ui, CTRL_W), ui.spacing().interact_size.y);
        let r = ui
            .add_enabled_ui(enabled, |ui| {
                // #5038: the seam's commit policy - focus without typing writes nothing.
                let field = Field { max_decimals: Some(3), suffix: " mm", size: Some(size), ..Field::new(0.1) };
                add(ui, v, 0.0..=1000.0, field)
            })
            .inner;
        name_by_row(ui, r).on_disabled_hover_text(why).changed()
    })
}

/// What the two sides of the page share.
struct Page<'a> {
    state: &'a mut State,
    d: ComponentDraft,
    s: HolderShape,
    checked: Checked,
}

/// The form over the whole window, as an open tool (`whole`). Gives whether the
/// way back was clicked.
pub(super) fn page(ui: &mut Ui, state: &mut State) -> bool {
    let Some((d, row, _, users)) = current(state) else {
        // Deleted (or undone) under the form: back to the list.
        close(state);
        return false;
    };
    let Some(s) = d.shape else {
        // #4390: the row is no form shape any more (an outline edit): the
        // component editor shows it from the next frame.
        return false;
    };
    let about = format!("In project · {} · used by {}", s.taper.name, super::holder_view::count(users.len()));
    let back = super::whole::head(ui, &d.name, &about, |_| {});
    let mut open_tool = None;
    let clean = d == crate::state::draft_of(&row);
    let salt = format!("holder {}", d.id);
    let mut page = Page { state, checked: check(&s), d, s };
    solidcraft_ui_kit::scope(ui, |ui| {
        super::whole::sides(
            ui,
            (&salt, false),
            &mut page,
            |ui, p| {
                super::window::host_style(ui);
                crate::egui_app::layout::keep_scroll_gutter(ui, 120.0);
                if !clean {
                    ui.weak(SWITCH_DIRTY);
                }
                super::super::issues_card::tool_library_reasons::refusal_word(ui, p.state);
                let largest_d = largest(&p.s);
                if !outline::draw(ui, p.state, &row) {
                    fields(ui, &mut p.d.name, &mut p.s, largest_d);
                    // The whole-draft check is the word's hover text (#6300).
                    if let Err(why) = &p.checked {
                        p.state.post_tool_reason(true, "holder-form", format!("holder not applied: {why}"));
                        super::super::issues_card::tool_library_reasons::word(ui, p.state, true, super::super::issues_card::tool_library_reasons::DRAFT_REFUSED);
                    }
                    outline_buttons(ui, p.state, &row, clean);
                }
                ui.add_space(6.0);
                ui.label(RichText::new(format!("USED BY {}", super::holder_view::count(users.len()).to_uppercase())).small().weak());
                if users.is_empty() {
                    ui.weak("No tool stack uses this holder.");
                }
                for name in &users {
                    if ui.link(name.as_str()).on_hover_text("edit this tool in this window").clicked() {
                        open_tool = Some(name.clone());
                    }
                }
            },
            |ui, p, size| {
                super::window::host_style(ui);
                let top = ui.cursor().top();
                ui.weak("to scale · mm");
                let size = Vec2::new(size.x, (size.y - (ui.cursor().top() - top)).max(180.0));
                match &p.checked {
                    Ok((entry, _)) => super::holder_drawing::outline(ui, entry, p.s.clamps(), size, camcraft_app::units::Unit::Millimeters, true),
                    Err(_) => {
                        ui.weak("The drawing shows when the values describe a holder.");
                    }
                }
            },
        );
    });
    let Page { mut d, s, .. } = page;
    d.shape = Some(s);
    if let Some(v) = state.tool_library.as_mut() {
        v.component_edit = Some(d);
    }
    // The draft with the edits of this frame stays: Apply or Revert first.
    if let Some(name) = open_tool
        && !changed(state)
    {
        close(state);
        crate::egui_app::tool_library_dialog::leave::open_tool(state, &name);
    }
    back
}

/// Drop the draft; the form stays on the holder as it is.
pub(super) fn revert(state: &mut State) {
    if let Some(id) = draft(state).map(|(d, _)| d.id.clone()) {
        open(state, &id);
    }
}

/// Why Apply is shut, or `None`.
pub(super) fn gate(state: &mut State) -> Option<String> {
    refusal(state).or_else(|| (!changed(state)).then(|| "the draft does not differ from the holder".to_owned()))
}

/// The footer's left slot: Duplicate, and what Apply does.
pub(super) fn actions(ui: &mut Ui, state: &mut State) {
    let _s = crate::frame_cost::span(super::frame::FOOTER_SPAN);
    let n = users(state).len();
    if crate::egui_app::layout::button(ui, super::frame::DUPLICATE).on_hover_text("a new user holder, copied from this holder as it is applied (one undo step)").clicked() {
        duplicate(state);
    }
    let words = if n > 0 { format!("Apply updates {}. It is one undo step.", super::holder_view::count(n)) } else { super::frame::HINT_USER_HOLDER.to_owned() };
    solidcraft_ui_kit::text(ui, &words, solidcraft_ui_kit::Text::Note("holder-apply"));
}

/// Edit outline… and Import model (STEP)… (#4390), live on a clean draft.
pub(super) fn outline_buttons(ui: &mut Ui, state: &mut State, row: &camcraft_app::schema::DocumentComponent, clean: bool) {
    let why = if clean { state.in_browser(crate::browser_files::NEEDS_PICKER) } else { Some(OUTLINE_DIRTY) };
    ui.horizontal(|ui| {
        let edit = button_enabled(ui, clean, EDIT_OUTLINE).on_disabled_hover_text(OUTLINE_DIRTY);
        if edit.on_hover_text("edit the outline point by point; each tool that uses the holder follows").clicked() {
            outline::open(ui.ctx(), row);
        }
        let step = "take the outline from a STEP model of the holder (its own ISO 13399 frames); each tool that uses it follows";
        if crate::browser_files::button(ui, why, IMPORT_STEP, step) {
            state.holder_step_dialog(row);
        }
    });
}

/// The name and the three sections; a change lands in the draft only.
/// Every row stands on the kit row (#6302).
fn fields(ui: &mut Ui, name: &mut String, s: &mut HolderShape, largest_d: Option<f64>) {
    text_row(ui, NAME, name, "tool_library_holder_name", 220.0);
    section(ui, "MACHINE SIDE");
    prop_row(ui, TAPER, |ui| {
        let rows: Vec<_> = tapers().into_iter().map(|t| (t, t.name.to_owned(), None)).collect();
        let r = kit_choice(ui, "holder_taper", &mut s.taper, &rows, CTRL_W);
        name_by_row(ui, r);
    });
    section(ui, "TOOL SIDE");
    let mut clamp = s.clamp;
    prop_row(ui, CLAMP, |ui| {
        let jaws = match s.clamp {
            ShapeClamp::DrillChuck { .. } => s.clamp,
            _ => DRILL_CHUCK_SIZES[1].shape(s.taper).clamp,
        };
        let rows: Vec<_> = ER_SIZES.iter().map(|e| ShapeClamp::Er(*e))
            .chain([jaws, ShapeClamp::Weldon, ShapeClamp::Shrink]).map(|c| (c, clamp_text(c), None)).collect();
        let r = kit_choice(ui, "holder_clamp", &mut clamp, &rows, CTRL_W);
        name_by_row(ui, r);
    });
    if clamp != s.clamp {
        set_clamp(s, clamp);
    }
    if matches!(s.clamp, ShapeClamp::DrillChuck { .. }) {
        prop_row(ui, "Chuck size", |ui| {
            let rows = DRILL_CHUCK_SIZES.map(|size| {
                (Some(size), format!("{}–{} mm", size.min_shank, size.max_shank), None)
            });
            let mut size = DRILL_CHUCK_SIZES.into_iter().find(|sz| sz.shape(s.taper) == *s);
            let mut items = rows.to_vec();
            if size.is_none() {
                items.push((None, "Custom".to_owned(), None));
            }
            let r = kit_choice(ui, "holder_chuck_size", &mut size, &items, CTRL_W);
            name_by_row(ui, r);
            if let Some(size) = size {
                *s = size.shape(s.taper);
            }
        });
    }
    let bore = !matches!(s.clamp, ShapeClamp::Er(_));
    let (mut from, mut to) = s.clamps();
    let why = "an ER chuck clamps the collet range of its size";
    // A bore clamps one size: either field sets it.
    if number(ui, FROM, &mut from, bore, why) {
        if let ShapeClamp::DrillChuck { min_shank, .. } = &mut s.clamp { *min_shank = from; } else { s.bore = from; }
    }
    if number(ui, TO, &mut to, bore, why) {
        if let ShapeClamp::DrillChuck { max_shank, .. } = &mut s.clamp { *max_shank = to; } else { s.bore = to; }
    }
    section(ui, "SHAPE");
    number(ui, GAUGE, &mut s.gauge_len, true, "");
    let two = matches!(s.clamp, ShapeClamp::Shrink | ShapeClamp::DrillChuck { .. });
    number(ui, BODY, &mut s.largest_d, two, "an ER or Weldon body is as wide as its nose: edit the nose diameter");
    if number(ui, NOSE, &mut s.nose_d, true, "") && !two {
        s.largest_d = s.nose_d;
    }
    // The outline's widest section, as the drawing states it.
    prop_row(ui, LARGEST, |ui| {
        ui.label(largest_d.map_or_else(|| "-".to_owned(), largest_text)).on_hover_text("the flange or the body, whichever is wider");
        ui.weak("mm");
    });
}

/// The largest diameter as the form shows it.
pub(crate) fn largest_text(d: f64) -> String {
    format!("{d:.2}")
}

/// A new clamp keeps what still applies: a bore keeps its size (a new one
/// takes the largest collet), a one-body clamp its nose.
fn set_clamp(s: &mut HolderShape, clamp: ShapeClamp) {
    s.bore = if matches!(clamp, ShapeClamp::Er(_) | ShapeClamp::DrillChuck { .. }) { 0.0 } else { s.clamps().1 };
    s.clamp = clamp;
    match clamp {
        ShapeClamp::DrillChuck { .. } => *s = DRILL_CHUCK_SIZES[1].shape(s.taper),
        ShapeClamp::Shrink => s.largest_d = s.largest_d.max(s.nose_d),
        ShapeClamp::Er(_) | ShapeClamp::Weldon => s.largest_d = s.nose_d,
    }
}

fn section(ui: &mut Ui, head: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(head).small().weak());
}
