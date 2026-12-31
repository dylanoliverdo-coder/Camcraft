//! The form seam's number field: SolidCraft's kit number field (#4603)
//! under CamCraft's numeric commit policy (#4658).
//! Provenance: our own commit policy over SolidCraft's public kit API and
//! egui's documented DragValue, Style and output-event APIs.

use std::ops::RangeInclusive;

use egui::emath::Numeric;
use egui::output::OutputEvent;
use egui::style::NumberFormatter;
use egui::{Id, Key, Layout, Response, Role, Ui, Vec2};

/// How a seam number field draws.
#[derive(Clone, Copy)]
pub(in crate::egui_app) struct Field<'s> {
    /// Drag speed, value units per point.
    pub speed: f64,
    /// Unit suffix inside the field (" mm"), or "".
    pub suffix: &'s str,
    /// Fixed decimals of the shown text (the inch lens); `None` shows
    /// egui's number text.
    pub decimals: Option<usize>,
    /// The field's size; `None` keeps the layout's size.
    pub size: Option<Vec2>,
    /// At most this many decimals in the shown text (egui's
    /// `max_decimals`); `None` keeps egui's count from the speed.
    pub max_decimals: Option<usize>,
}

impl Field<'_> {
    /// A field with egui's number text at the layout's size.
    pub(in crate::egui_app) fn new(speed: f64) -> Self {
        Field { speed, suffix: "", decimals: None, size: None, max_decimals: None }
    }
}

/// No range: the model and its commands own the domain (decision 4603).
pub(in crate::egui_app) const UNBOUNDED: RangeInclusive<f64> = f64::NEG_INFINITY..=f64::INFINITY;

/// A field that is not drawn keeps its typed number for this many passes.
pub(super) const KEPT_PASSES: u64 = 2;

/// The text a focused field holds that is not in the draft yet: the kit
/// field's value since focus, and the draft value that it started from.
#[derive(Clone, Copy)]
struct Pending {
    value: f64,
    base: u64,
    pass: u64,
    /// The unit and the zero that the text was typed in.
    frame: u64,
}

/// What a typed text says when its unit or its zero changed under the caret.
pub(in crate::egui_app) const FRAME_CHANGED: &str = "The unit or the work zero changed: type the number again.";

fn frame_key() -> Id {
    Id::unique("numeric_frame")
}

/// Draw fields whose number counts from the zero `frame` (its bits): a text
/// that is typed there ends when the zero moves.
pub(in crate::egui_app) fn in_frame<R>(ui: &mut Ui, frame: u64, draw: impl FnOnce(&mut Ui) -> R) -> R {
    let was = ui.data(|d| d.get_temp::<u64>(frame_key()));
    ui.data_mut(|d| d.insert_temp(frame_key(), frame));
    let out = draw(ui);
    ui.data_mut(|d| match was {
        Some(was) => {
            d.insert_temp(frame_key(), was);
        }
        None => d.remove::<u64>(frame_key()),
    });
    out
}

/// A focused numeric buffer can contain a change that is not in the draft yet.
pub(in crate::egui_app) fn editing(ui: &Ui) -> bool {
    editing_ctx(ui.ctx())
}

/// [`editing`] for a place that has the context only.
pub(in crate::egui_app) fn editing_ctx(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Id>(Id::unique("active_numeric_edit"))).is_some_and(|id| ctx.memory(|m| m.has_focus(id)))
}

/// The key of the flag that says: a text edit ended in a valid number during
/// this frame, even when the number is the one that was there.
fn text_commit_key() -> Id {
    Id::unique("numeric_text_committed")
}

/// Did a number field end a valid text edit since the last call? A page that
/// treats "typed the same number" as its user's word (a proposed stock) asks
/// this after its fields, and before them to drop an older answer.
pub(in crate::egui_app) fn take_text_commit(ui: &Ui) -> bool {
    ui.data_mut(|d| d.remove_temp::<bool>(text_commit_key()).unwrap_or(false))
}

/// Whether a number that was typed goes in while `draw` draws its field, also
/// when it is the number that stood there.
pub(in crate::egui_app) fn typed_in(ui: &mut Ui, draw: impl FnOnce(&mut Ui)) -> bool {
    let before = take_text_commit(ui);
    draw(ui);
    let typed = take_text_commit(ui);
    if before || typed {
        // Other readers of the flag still find it.
        ui.data_mut(|d| d.insert_temp(text_commit_key(), true));
    }
    typed
}

fn typed_number_key() -> Id {
    Id::unique("numeric_typed_number")
}

/// Forget the number of an earlier text edit, before a draw that asks for it.
pub(super) fn forget_typed_number(ui: &Ui) {
    ui.data_mut(|d| d.remove::<f64>(typed_number_key()));
}

/// The number of the text edit that ended since [`forget_typed_number`].
pub(super) fn typed_number(ui: &Ui) -> Option<f64> {
    ui.data(|d| d.get_temp::<f64>(typed_number_key()))
}

/// Where a field keeps that its last text was no number.
pub(super) fn refusal_key(id: Id) -> Id {
    id.with("numeric_refusal")
}

/// A rejected text edit still needs a correction before the form can submit.
pub(super) fn refused(ui: &Ui, id: Id) -> bool {
    ui.data(|d| d.get_temp::<bool>(refusal_key(id))).unwrap_or(false)
}

/// Draw the kit number field for `value`. Typed text stays in the field
/// until Enter, Tab or focus loss; Escape drops it. Invalid text never
/// enters the draft and names its refusal. A drag, an arrow step or an
/// AccessKit value writes at once. Text the field showed and that was not
/// edited keeps the exact value (the kit's rule, SolidCraft #24233). A
/// draw never writes: a stored value outside `range` stays until the user
/// edits it, and the edit is clamped to `range`. The response is
/// `changed()` only when `value` was written.
pub(in crate::egui_app) fn add<T: Numeric>(ui: &mut Ui, value: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    // The field's id takes the thing that the number belongs to (#8935):
    // the field of the next thing in this place is another field.
    let shift = super::owner::shift(ui);
    ui.skip_ahead_auto_ids(shift);
    let response = add_owned(ui, value, range, field);
    ui.skip_ahead_auto_ids(shift.wrapping_neg());
    response
}

fn add_owned<T: Numeric>(ui: &mut Ui, value: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    // Commit on the outside press before later controls read the draft.
    // Earlier toolbar actions defer their draft read until action dispatch.
    let edit_key = ui.next_auto_id().with("numeric_edit");
    if let Some(id) = ui.data(|d| d.get_temp::<Id>(edit_key))
        && ui.memory(|m| m.has_focus(id))
        && let Some(previous) = ui.ctx().read_response(id)
        && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !previous.rect.contains(p)))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    let (pending_key, typed_key) = (edit_key.with("pending"), edit_key.with("typed"));
    let pass = ui.ctx().cumulative_pass_nr();
    let base = value.to_f64().to_bits();
    // A pending edit ends when the field is gone, or when the draft changed
    // under it while the field did not have the keys. Text under the caret
    // stays when an agent or an undo writes the field (flow v2 10.1).
    let typing = ui.data(|d| d.get_temp::<Id>(edit_key)).is_some_and(|id| ui.memory(|m| m.has_focus(id)))
        && ui.data(|d| d.get_temp::<String>(typed_key).is_some());
    // The unit is in the suffix or in the digits, the zero is the caller's.
    let zero = ui.data(|d| d.get_temp::<u64>(frame_key())).unwrap_or(0);
    let frame = Id::unique((field.suffix, field.decimals, zero)).value();
    let held = ui.data(|d| d.get_temp::<Pending>(pending_key)).filter(|p| pass <= p.pass + KEPT_PASSES);
    // A number typed in another unit or from another zero would mean another
    // place: it is dropped, and the field says so.
    let ended = typing && held.is_some_and(|p| p.frame != frame);
    let (ended_key, said_key) = (edit_key.with("ended"), edit_key.with("frame_changed"));
    if ended {
        if let Some(id) = ui.data(|d| d.get_temp::<Id>(edit_key)) {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        ui.data_mut(|d| {
            d.insert_temp(ended_key, pass);
            d.insert_temp(said_key, true);
        });
    }
    // egui hands the text of a field over in the pass after its focus went.
    let drops = ui.data(|d| d.get_temp::<u64>(ended_key)).is_some_and(|p| pass <= p + 2);
    let pending = held.filter(|p| !drops && (p.base == base || typing));
    let mut draft = pending.map_or(*value, |p| T::from_f64(p.value));
    let escape = ui.input(|i| i.key_pressed(Key::Escape));
    let step = ui.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown));
    let events = ui.ctx().output(|o| o.events.len());
    let mut response = draw(ui, &mut draft, range.clone(), field);
    if draft.to_f64().to_bits() != base {
        // An edit of a stored out-of-range value: the edit keeps the range.
        draft = clamped(draft, &range);
    }
    if let Some(text) = typed_text(ui, events) {
        ui.data_mut(|d| d.insert_temp(typed_key, text));
    }
    let id = response.id;
    ui.data_mut(|d| d.insert_temp(edit_key, id));
    let focus = ui.memory(|m| m.has_focus(id));
    if drops && !focus {
        draft = *value;
    }
    let moved = draft.to_f64().to_bits() != base;
    let mut commit = moved && (!focus || step);
    if focus {
        ui.data_mut(|d| d.insert_temp(Id::unique("active_numeric_edit"), id));
        let held = if commit { draft.to_f64().to_bits() } else { base };
        ui.data_mut(|d| d.insert_temp(pending_key, Pending { value: draft.to_f64(), base: held, pass, frame }));
        ui.data_mut(|d| d.remove::<bool>(said_key));
    } else {
        let typed = ui.data_mut(|d| {
            d.remove::<Pending>(pending_key);
            d.remove_temp::<String>(typed_key)
        });
        let refusal = refusal_key(id);
        if pending.is_some() && escape {
            commit = false;
            super::refused::ended(ui, id, false);
        } else if pending.is_some() || typed.is_some() {
            // The end of a text edit: its last text decides.
            let was_typed = typed.is_some();
            let number = typed.and_then(|t| solidcraft_ui_kit::parse_number(&t));
            let invalid = was_typed && number.is_none();
            commit &= !invalid;
            if let Some(number) = number {
                ui.data_mut(|d| d.insert_temp(typed_number_key(), number));
            }
            ui.data_mut(|d| d.insert_temp(refusal, invalid));
            super::refused::ended(ui, id, invalid);
            if !invalid && was_typed {
                ui.data_mut(|d| d.insert_temp(text_commit_key(), true));
            }
        } else if commit {
            // A drag or an AccessKit value also supplies a new number.
            ui.data_mut(|d| d.remove::<bool>(refusal));
            super::refused::ended(ui, id, false);
        }
    }
    let typed = focus && !commit && (moved || ui.data(|d| d.get_temp::<String>(typed_key)).is_some());
    super::owner::drew(ui, id, typed);
    response.flags.remove(egui::response::Flags::CHANGED);
    if commit {
        *value = draft;
        response.mark_changed();
    }
    if refused(ui, id) {
        super::refused::drew(ui, id);
        line(ui, id, ui.visuals().error_fg_color, "Enter a finite number; previous value kept.");
    } else if ui.data(|d| d.get_temp::<bool>(said_key)).unwrap_or(false) {
        line(ui, id, ui.visuals().warn_fg_color, FRAME_CHANGED);
    }
    response
}

/// The line of `field` under it. It takes no id from the page: the line comes in
/// the frame that ends the field, and the button that was pressed must still be
/// the same button in the next one.
fn line(ui: &mut Ui, field: Id, ink: egui::Color32, words: &str) {
    ui.push_id(field.with("line"), |ui| ui.colored_label(ink, words));
    ui.skip_ahead_auto_ids(1_usize.wrapping_neg());
}

/// The kit field at `field`'s size, with the fixed-decimal text of the
/// inch lens or a decimal cap. The kit reads its text format from the style.
fn draw<T: Numeric>(ui: &mut Ui, draft: &mut T, range: RangeInclusive<T>, field: Field<'_>) -> Response {
    let styled = field.decimals.is_some() || field.max_decimals.is_some();
    let place = |ui: &mut Ui| {
        if let Some(prec) = field.decimals {
            ui.style_mut().number_formatter = NumberFormatter::new(move |n, _| format!("{n:.prec$}"));
        } else if let Some(max) = field.max_decimals {
            ui.style_mut().number_formatter =
                NumberFormatter::new(move |n, d| egui::emath::format_with_decimals_in_range(n, (*d.start()).min(max)..=max));
        }
        // The kit's preserving field: its draw does not clamp a stored value.
        crate::egui_app::layout::kit_number_field_preserving(ui, draft, range, field.speed, field.suffix)
    };
    match (field.size, styled) {
        (Some(size), _) => {
            let layout = crate::egui_app::layout::number_layout(ui, Layout::centered_and_justified(ui.layout().main_dir()));
            ui.allocate_ui_with_layout(size, layout, place).inner
        }
        (None, true) => ui.scope(place).inner,
        (None, false) => place(ui),
    }
}

/// `value` inside `range`, for either order of the range's ends. A NaN
/// gives the low end; no call panics.
fn clamped<T: Numeric>(value: T, range: &RangeInclusive<T>) -> T {
    let (a, b) = (range.start().to_f64(), range.end().to_f64());
    T::from_f64(value.to_f64().max(a.min(b)).min(a.max(b)))
}

/// The last text typed into the field drawn since output event `from`:
/// the field's text input reports each edit with its text.
fn typed_text(ui: &Ui, from: usize) -> Option<String> {
    ui.ctx().output(|o| {
        o.events.iter().skip(from).rev().find_map(|e| match e {
            OutputEvent::ValueChanged(info) if info.role == Role::TextInput => info.current_text_value.clone(),
            _ => None,
        })
    })
}
