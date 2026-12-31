//! #9758 (refs #8640): the drag of a card shows where it lands (SolidCraft's
//! live drag), a drop on the empty view floats it there, Escape puts it
//! back, and a typed number that is not applied survives the drag of its
//! card. Real pointer events on the header of a card.
//! Gate map: covers ui::egui_app::workspace (engine, cards).
//! Provenance: our own tests over our own shell; no vendor material.

use egui::{Event, Modifiers, PointerButton, Pos2};

use super::*;

type H = Harness<'static, ShellUi>;

pub(super) fn shell() -> H {
    let mut h = shell_harness();
    h.run_steps(3);
    h
}

/// A point on the header of the card of `tab`, clear of its buttons.
pub(super) fn grab(h: &H, tab: &Tab) -> Pos2 {
    let r = h.state().dock.rect_of(tab).expect("laid out");
    Pos2::new(r.left() + 70.0, r.top() + 12.0)
}

/// One event, then two frames: a drag repaints on its own, so `run` would
/// never settle while it lasts.
pub(super) fn event(h: &mut H, e: Event) {
    h.input_mut().events.push(e);
    h.run_steps(2);
}

pub(super) fn press(h: &mut H, at: Pos2) {
    event(h, Event::PointerMoved(at));
    event(h, Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
}

pub(super) fn release(h: &mut H, at: Pos2) {
    event(h, Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
}

/// Move the pointer from `from` to `to` in small steps, one frame each.
pub(super) fn glide(h: &mut H, from: Pos2, to: Pos2) {
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        event(h, Event::PointerMoved(from + (to - from) * t));
    }
    h.run_steps(2);
}

/// Start the drag of `tab` and carry it to the middle of the view.
pub(super) fn pick_up(h: &mut H, tab: &Tab) -> Pos2 {
    let from = grab(h, tab);
    press(h, from);
    let to = h.state().dock.rect_of(&Tab::Viewport).expect("view").center();
    glide(h, from, to);
    to
}

/// A drag shows the landing before the release: the outline of the place
/// where the card goes. Escape ends the drag and the card is back.
#[test]
fn a_drag_shows_where_the_card_lands_and_escape_puts_it_back() {
    let mut h = shell();
    let before = h.state().dock.arrangement();
    assert!(h.state().dock.drag_preview().is_none(), "no preview while nothing is dragged");
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    let view = h.state().dock.rect_of(&Tab::Viewport).expect("view");
    let tp = h.state().dock.rect_of(&Tab::Properties).expect("properties");
    glide(&mut h, from, Pos2::new(tp.center().x, tp.top() + 12.0));
    assert!(h.state().dock.drag_preview().is_some(), "the drag shows the landing (view {view:?})");
    // The live card follows the pointer with its body (not only its name): the Browser's
    // own button text stands near the pointer, no more in the left column.
    let near = super::structural::painted(&h).iter().any(|(t, p)| t == "Expand all" && (p.x - tp.center().x).abs() < 300.0);
    assert!(near, "the dragged card shows its body at the pointer");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    release(&mut h, tp.center());
    assert_eq!(h.state().dock.arrangement(), before, "Escape puts the card back");
    assert!(h.state().dock.drag_preview().is_none());
}

/// A drop on the empty view floats the card where it is dropped.
#[test]
fn a_drop_on_the_empty_view_floats_the_card() {
    let mut h = shell();
    let at = pick_up(&mut h, &Tab::Browser);
    let landing = h.state().dock.drag_landing().unwrap_or_default();
    assert!(landing.contains("Floating"), "the drag says that the card floats: {landing}");
    release(&mut h, at);
    assert_eq!(h.state().dock.floats().len(), 1, "the Browser floats: {:?}", h.state().dock.arrangement());
    let f = h.state().dock.floats()[0];
    assert!(f.contains(at) || (f.center() - at).length() < 400.0, "near the drop: {f:?} {at:?}");
}

/// A release outside any target puts the card back.
#[test]
fn a_release_outside_the_window_puts_the_card_back() {
    let mut h = shell();
    let before = h.state().dock.arrangement();
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    glide(&mut h, from, Pos2::new(-30.0, 300.0));
    release(&mut h, Pos2::new(-30.0, 300.0));
    assert_eq!(h.state().dock.arrangement().len(), before.len());
    assert!(h.state().dock.drag_preview().is_none(), "the drag has ended");
    assert!(h.state().dock.rect_of(&Tab::Browser).is_some(), "the card is still there");
}

/// A number typed in a field of Properties and not applied is still typed after
/// the drag of Properties itself, and no command ran for the move.
#[test]
fn a_typed_number_survives_the_drag_of_its_card() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let mut h = shell();
    // The Passes group holds number fields.
    h.query_all_by_label("Passes").next().expect("the Passes group").click();
    h.run_steps(3);
    let (label, spin) = {
        let spin = h.query_all_by_role(Role::SpinButton).next().expect("a number field in Properties");
        (spin.accesskit_node().label().unwrap_or_default().to_string(), spin.rect())
    };
    let right = h.state().dock.rect_of(&Tab::Properties).expect("properties");
    assert!(right.contains(spin.center()), "the field is in the Properties card");
    h.get_by_role_and_label(Role::SpinButton, &label).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, &label).type_text("7");
    h.run_steps(2);
    let before = h.state().state.history.done_entry_ids();
    let at = pick_up(&mut h, &Tab::Properties);
    release(&mut h, at);
    h.run_steps(3);
    let kept = h.get_by_role_and_label(Role::SpinButton, &label).value().unwrap_or_default();
    assert!(kept.starts_with('7'), "the typed number is kept (the field shows {kept:?})");
    assert_eq!(h.state().state.history.done_entry_ids(), before, "the drag ran no command");
    assert!(h.state().state.pending.is_empty());
}

/// The header of the card of `tab` as it is drawn (a float is drawn inside the window).
fn header(h: &H, tab: &Tab) -> Pos2 {
    let r = h.state().dock.rect_of(tab).expect("laid out");
    Pos2::new(r.left() + 70.0, r.top() + 12.0)
}

/// A floating card moves by its header, as drawn, and its stored place is its drawn place.
#[test]
fn a_floating_card_moves_by_its_header_and_is_stored_where_it_is_drawn() {
    for height in [720.0_f32, 768.0] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, height)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        let at = pick_up(&mut h, &Tab::Browser);
        release(&mut h, at);
        let (stored, drawn) = (h.state().dock.floats()[0], h.state().dock.rect_of(&Tab::Browser).expect("drawn"));
        assert!((stored.min - drawn.min).length() < 1.5 && (stored.max - drawn.max).length() < 1.5, "{height}: stored {stored:?} and drawn {drawn:?} are one");
        assert!(drawn.bottom() <= height, "{height}: the float is inside the window: {drawn:?}");
        let from = header(&h, &Tab::Browser);
        let to = from + egui::vec2(-150.0, -60.0);
        press(&mut h, from);
        glide(&mut h, from, to);
        release(&mut h, to);
        let moved = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
        assert!((moved.min - drawn.min).length() > 100.0, "{height}: the card moved: {drawn:?} -> {moved:?}");
        assert_eq!(h.state().dock.floats().len(), 1, "{height}: still a float");
    }
}

/// A floating card goes back into a column, and into another card as a tab.
#[test]
fn a_floating_card_docks_to_the_left_and_as_a_tab() {
    let zone = |h: &H, tab: &str| h.state().dock.arrangement().iter().find(|p| p.tab == tab).map(|p| (p.zone, p.slot));
    let mut h = shell();
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    let from = header(&h, &Tab::Browser);
    let to = Pos2::new(40.0, 400.0);
    press(&mut h, from);
    glide(&mut h, from, to);
    release(&mut h, to);
    assert_eq!(zone(&h, "Browser").map(|z| z.0), Some("left"), "docked at the left: {:?}", h.state().dock.arrangement());
    // Again out, then as a tab into Properties.
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    let from = header(&h, &Tab::Browser);
    let p = h.state().dock.rect_of(&Tab::Properties).expect("properties");
    let to = Pos2::new(p.center().x, p.top() + 60.0);
    press(&mut h, from);
    glide(&mut h, from, to);
    release(&mut h, to);
    assert_eq!(zone(&h, "Browser"), zone(&h, "Properties"), "a tab in Properties: {:?}", h.state().dock.arrangement());
}

/// A card dropped at the bottom lands there, inside the window, at 720 and at 768.
#[test]
fn a_card_dropped_at_the_bottom_lands_there_inside_the_window() {
    for height in [720.0_f32, 768.0] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, height)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        let from = grab(&h, &Tab::Browser);
        press(&mut h, from);
        let to = Pos2::new(640.0, height - 95.0);
        glide(&mut h, from, Pos2::new(640.0, 300.0));
        glide(&mut h, Pos2::new(640.0, 300.0), to);
        let preview = h.state().dock.drag_preview();
        assert!(preview.is_some_and(|r| r.bottom() <= height), "{height}: the outline is inside the window: {preview:?}");
        release(&mut h, to);
        let zone = h.state().dock.arrangement().iter().find(|p| p.tab == "Browser").map(|p| p.zone);
        assert_eq!(zone, Some("bottom"), "{height}: lands at the bottom: {:?}", h.state().dock.arrangement());
        let r = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
        assert!(r.bottom() <= height && r.height() < 0.6 * height, "{height}: inside the window: {r:?}");
    }
}

/// After a drop the window comes to rest: no frame without input (`run` panics
/// when the window keeps repainting).
#[test]
fn after_the_drop_the_window_comes_to_rest() {
    let mut h = shell();
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    h.run();
    h.run();
    let from = grab(&h, &Tab::Properties);
    press(&mut h, from);
    glide(&mut h, from, Pos2::new(640.0, 400.0));
    release(&mut h, Pos2::new(640.0, 400.0));
    h.run();
}

fn arr_of(h: &H, tab: &str) -> Option<workspace::PaneSnapshot> {
    h.state().dock.arrangement().into_iter().find(|p| p.tab == tab)
}

/// A window that gets smaller and large again: a free float stays a free card (it is not
/// swallowed into the zone below the view), is stored where it is drawn, and comes back.
/// Red when `keep_drawn` runs after `settle`, or is off (the stored rect then differs). While the
/// window is small the stored rect is the drawn one; the rect that the user gave is kept apart
/// and comes back (`card_float_wish`).
#[test]
fn a_free_float_stays_a_free_card_when_the_window_shrinks_and_grows() {
    for (small, label) in [(Vec2::new(1280.0, 480.0), "short"), (Vec2::new(640.0, 480.0), "small")] {
        let mut h = Harness::builder().with_size(Vec2::new(1280.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        h.state_mut().dock.set_width(&Tab::Properties, 420.0);
        h.run_steps(3);
        let at = pick_up(&mut h, &Tab::Browser);
        release(&mut h, at);
        assert_eq!(arr_of(&h, "Browser").map(|p| p.zone), Some("floating"), "{label}: a float");
        let width = arr_of(&h, "Properties").expect("properties").width;
        h.set_size(small);
        h.run_steps(5);
        let (stored, drawn) = (h.state().dock.floats()[0], h.state().dock.rect_of(&Tab::Browser).expect("drawn"));
        assert!((stored.min - drawn.min).length() < 1.5 && (stored.max - drawn.max).length() < 1.5, "{label}: stored {stored:?} is drawn {drawn:?}");
        assert!(!h.state().dock.is_below_view(&Tab::Browser), "{label}: the free card is not swallowed into the zone below the view");
        h.set_size(Vec2::new(1280.0, 768.0));
        h.run_steps(5);
        assert_eq!(arr_of(&h, "Browser").map(|p| p.zone), Some("floating"), "{label}: still a float after the window grows");
        assert!(!h.state().dock.is_below_view(&Tab::Browser), "{label}: and no card below the view");
        let now = arr_of(&h, "Properties").expect("properties").width;
        assert!((now - width).abs() < 1.0, "{label}: Properties gets its width back: {width} -> {now}");
    }
}

/// A saved arrangement with a float, loaded in a smaller window, keeps its float free and stored
/// where it is drawn; the window then grows. (The user's rect is in the file: `card_float_wish`.)
#[test]
fn a_setup_with_a_float_loaded_in_a_smaller_window_stays_whole() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    let saved = h.state().dock.save().expect("saved");
    h.set_size(Vec2::new(900.0, 420.0));
    h.run_steps(4);
    h.state_mut().dock = Workspace::load(&saved).expect("loads");
    h.run_steps(5);
    let (stored, drawn) = (h.state().dock.floats()[0], h.state().dock.rect_of(&Tab::Browser).expect("drawn"));
    assert!((stored.min - drawn.min).length() < 1.5, "stored {stored:?} is drawn {drawn:?}");
    assert!(!h.state().dock.is_below_view(&Tab::Browser));
    h.set_size(Vec2::new(1280.0, 768.0));
    h.run_steps(5);
    assert_eq!(arr_of(&h, "Browser").map(|p| p.zone), Some("floating"), "a float after the window grows");
}

/// The window changes size while a card is dragged: the drop ends well and the window rests.
#[test]
fn a_window_that_changes_size_during_a_drag_ends_the_drag_well() {
    let mut h = shell();
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    glide(&mut h, from, Pos2::new(600.0, 300.0));
    h.set_size(Vec2::new(900.0, 520.0));
    h.run_steps(3);
    release(&mut h, Pos2::new(500.0, 250.0));
    h.run();
    let zones: Vec<_> = h.state().dock.arrangement().iter().map(|p| p.tab).collect();
    assert_eq!(zones.iter().filter(|t| **t == "Browser").count(), 1, "one Browser: {zones:?}");
    h.set_size(Vec2::new(1280.0, 720.0));
    h.run_steps(5);
    assert!(h.state().dock.rect_of(&Tab::Browser).is_some(), "the card is still there");
}
