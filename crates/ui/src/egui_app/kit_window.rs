//! Closable windows on SolidCraft's kit `Window` frame (#5958): Help's
//! Tips and Keyboard shortcuts, the Panel setups window and the AI key
//! entry. The kit draws the title row, its close button, the bounded body
//! and the footer; the bodies stay CamCraft's.
//! Provenance: our own glue over the SolidCraft ui-kit `panel::Window`
//! (public crate); no HSMWorks material involved.

use egui::{Context, Id, Key, LayerId, Modifiers, Order, Ui};
use solidcraft_ui_kit::Action;

/// The kit window's width in kit card units for a body about `px` points
/// wide: the kit card is a fixed width, set in card units.
pub(crate) fn cards(px: f32) -> f32 {
    let card = solidcraft_theme::Tokens::get().form_card_width.max(1.0);
    (px / card).max(1.0)
}

/// A closable window with no footer (the kit's `show_body`). It returns
/// true when the user closed it this frame: the title row's close button,
/// or Escape while it is the top window. The kit's `show_body` handles no
/// key, so Escape is ours (a kit gap, noted for the SolidCraft proposal).
pub(crate) fn closable(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    body: impl FnOnce(&mut Ui),
) -> bool {
    super::icons::ensure_kit_icons();
    #[cfg(test)]
    test_theme(ctx);
    let closed = solidcraft_ui_kit::Window::new(id, icon, title)
        .cards(cards(width))
        .show_body(ctx, |ui| {
            wrap_text(ui);
            body(ui);
        });
    closed || escape_closes(ctx, id)
}

/// Test harnesses that draw one window directly have no shell to install the
/// kit's faces: install them once per context.
#[cfg(test)]
fn test_theme(ctx: &Context) {
    let done = Id::unique("kit-window-test-theme");
    if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
        super::theme::apply(ctx);
        ctx.data_mut(|d| d.insert_temp(done, true));
    }
}

/// A closable editor window over a draft the user is typing (#5958).
/// Only the title row's close closes it: no key does, so a press cannot
/// throw the draft away. It consumes no key either: Escape stays for the
/// window or prompt on top of it (the shell draws the editors before
/// them), and Enter is consumed only when a footer exists, where it must
/// not pick the primary action (the kit's `fields` form). `footer` is the
/// primary action and an optional second one (an empty primary draws no
/// footer). A footer's Escape answer (`Action::Cancel`) is ignored by the
/// callers. Returns whether the title row's close was clicked, and which
/// footer action was clicked this frame.
pub(crate) fn editor(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    footer: (&str, Option<&str>),
    body: impl FnOnce(&mut Ui),
) -> (bool, Action) {
    super::icons::ensure_kit_icons();
    let window = solidcraft_ui_kit::Window::new(id, icon, title).cards(cards(width)).actions(footer.0, "", footer.1);
    let window = if footer.0.is_empty() { window } else { window.fields() };
    window.show(ctx, true, body)
}

/// A form dialog with a fixed footer (#5958, #6191): the primary action, the
/// closing one and an optional third stay in the kit's footer, so a long
/// body scrolls and its buttons never do. Enter picks nothing (the kit's
/// `fields` form); Escape closes only while the window is the top one.
/// The footer is `(primary, closing, third)`, and the kit sets its order
/// (#6301, the kit order OK / Cancel / Apply as in `kit_prompt`): a caller
/// passes labels, never an order, and draws no buttons of its own.
/// Returns whether the title row's close was clicked, and the footer answer.
pub(crate) fn dialog(
    ctx: &Context,
    id: Id,
    (icon, title): (&str, &str),
    width: f32,
    footer: (&str, &str, Option<&str>),
    valid: bool,
    body: impl FnOnce(&mut Ui),
) -> (bool, Action) {
    super::icons::ensure_kit_icons();
    #[cfg(test)]
    test_theme(ctx);
    let window = solidcraft_ui_kit::Window::new(id, icon, title).cards(cards(width)).actions(footer.0, footer.1, footer.2).fields();
    under_escape_rule(ctx, id, || window.show(ctx, valid, |ui| {
        wrap_text(ui);
        body(ui);
    }))
}

/// Help and notes in a kit window wrap to its width: the kit's scope cuts
/// a long line with an ellipsis, made for its compact rows.
pub(crate) fn wrap_text(ui: &mut Ui) {
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
}

/// Escape closes the window `id` only while it is the top one of the kit
/// windows and no modal is open: one press closes one window, never the
/// one under it.
pub(crate) fn escape_closes(ctx: &Context, id: Id) -> bool {
    note_window(ctx, id);
    is_top(ctx, id) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

/// Show `show`, a kit window with a footer, under the same Escape rule. The
/// kit's footer reads Escape as Cancel without taking it, so a window that
/// is not on top must not see the key, and the top one takes it.
pub(crate) fn under_escape_rule<R>(ctx: &Context, id: Id, show: impl FnOnce() -> R) -> R {
    note_window(ctx, id);
    let top = is_top(ctx, id);
    let held: Vec<egui::Event> = if top {
        Vec::new()
    } else {
        ctx.input_mut(|i| {
            let (escape, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events)
                .into_iter()
                .partition(|e| matches!(e, egui::Event::Key { key: Key::Escape, .. }));
            i.events = kept;
            escape
        })
    };
    let shown = show();
    if top {
        ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    } else if !held.is_empty() {
        ctx.input_mut(|i| i.events.extend(held));
    }
    shown
}

/// The ids of the kit windows the shell has shown: a short list, since
/// each window has one fixed id.
#[derive(Clone, Default)]
struct KitWindows(Vec<Id>);

fn note_window(ctx: &Context, id: Id) {
    ctx.data_mut(|d| {
        let known = d.get_temp_mut_or_default::<KitWindows>(Id::unique("camcraft-kit-windows"));
        if !known.0.contains(&id) {
            known.0.push(id);
        }
    });
}

/// Whether `id` was the topmost of the kit windows shown last frame. Only
/// kit windows count: the viewport's own areas come to the top when they
/// are clicked, and they are no window that Escape closes.
fn is_top(ctx: &Context, id: Id) -> bool {
    let known = ctx.data(|d| d.get_temp::<KitWindows>(Id::unique("camcraft-kit-windows"))).unwrap_or_default();
    let me = LayerId::new(Order::Middle, id);
    ctx.memory(|m| {
        if m.top_modal_layer().is_some() {
            return false;
        }
        let areas = m.areas();
        m.layer_ids()
            .filter(|l| l.order == Order::Middle && known.0.contains(&l.id) && areas.visible_last_frame(l))
            .last()
            == Some(me)
    })
}
