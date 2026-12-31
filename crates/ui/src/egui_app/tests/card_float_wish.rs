//! The size and the place that the user gave a free card come back when the window is large
//! again (#9783 audit): while the window is small the card is drawn inside it and stored where it
//! is drawn, but the wish of the user is kept apart, is not changed by the window, and is what a
//! saved setup holds. A drop, a move or a resize by the user in the small window is the new wish.
//! Gate map: covers ui::egui_app::workspace (float_room, setups).
//! Provenance: our own tests over our own shell; no vendor material.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::card_drag::{glide, grab, pick_up, press, release};
use super::*;

type H = Harness<'static, ShellUi>;

const LARGE: Vec2 = Vec2::new(1280.0, 768.0);

fn card() -> Rect {
    Rect::from_min_size(pos2(300.0, 140.0), vec2(400.0, 480.0))
}

/// A window of the large size with the Browser as a free card of 400 x 480 points; the stored
/// rect is printed by the first assertion, so a test that did not start from it says so.
fn with_card() -> H {
    let mut h = Harness::builder().with_size(LARGE).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let at = pick_up(&mut h, &Tab::Browser);
    release(&mut h, at);
    h.state_mut().dock.move_float(&Tab::Browser, card());
    h.run_steps(5);
    near(&h, card(), "the input state: the card as given");
    h
}

fn stored(h: &H) -> Rect {
    h.state().dock.floats()[0]
}

fn near(h: &H, want: Rect, what: &str) {
    let got = stored(h);
    assert!((got.min - want.min).length() < 1.5 && (got.size() - want.size()).length() < 1.5, "{what}: stored {got:?}, want {want:?}");
}

fn resize(h: &mut H, to: Vec2) {
    h.set_size(to);
    h.run_steps(5);
}

fn is_free(h: &H, what: &str) {
    assert_eq!(h.state().dock.arrangement().iter().find(|p| p.tab == "Browser").map(|p| p.zone), Some("floating"), "{what}: a free card");
    assert!(!h.state().dock.is_below_view(&Tab::Browser), "{what}: not below the view");
}

/// The three rows of the audit: the window is small for a moment and large again.
#[test]
fn a_big_free_card_comes_back_when_the_window_is_large_again() {
    for small in [Vec2::new(1280.0, 480.0), Vec2::new(640.0, 480.0), Vec2::new(300.0, 160.0)] {
        let mut h = with_card();
        resize(&mut h, small);
        let drawn = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
        assert!(drawn.left() >= 0.0 && drawn.right() <= small.x + 1.0, "{small:?}: the card is drawn inside the window: {drawn:?}");
        assert!(drawn.size().x < card().width() || drawn.size().y < card().height(), "{small:?}: it is smaller there: {drawn:?}");
        is_free(&h, &format!("{small:?}"));
        resize(&mut h, LARGE);
        near(&h, card(), &format!("{small:?}: large again"));
        is_free(&h, &format!("{small:?} large"));
    }
}

/// A move by the user in the small window: what he sees is stored, and it stays when the window grows.
#[test]
fn a_move_in_the_small_window_is_the_new_wish() {
    let mut h = with_card();
    resize(&mut h, Vec2::new(640.0, 768.0));
    let from = grab(&h, &Tab::Browser);
    press(&mut h, from);
    glide(&mut h, from, from + vec2(-60.0, 0.0));
    release(&mut h, from + vec2(-60.0, 0.0));
    let drawn = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
    assert!((drawn.min - card().min).length() > 20.0, "the card moved: {drawn:?}");
    is_free(&h, "moved");
    near(&h, drawn, "stored is what he sees");
    resize(&mut h, LARGE);
    near(&h, drawn, "the moved card stays where he put it");
}

/// A resize by the user in the small window: the size that he sees is stored, and stays.
#[test]
fn a_resize_in_the_small_window_is_the_new_wish() {
    let mut h = with_card();
    resize(&mut h, Vec2::new(900.0, 480.0));
    let before = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
    let corner = pos2(before.right() - 1.0, before.bottom() - 1.0);
    press(&mut h, corner);
    glide(&mut h, corner, corner - vec2(80.0, 60.0));
    release(&mut h, corner - vec2(80.0, 60.0));
    let drawn = h.state().dock.rect_of(&Tab::Browser).expect("drawn");
    assert!(drawn.width() < before.width() - 40.0, "the card got smaller: {before:?} -> {drawn:?}");
    near(&h, drawn, "stored is what he sees");
    resize(&mut h, LARGE);
    near(&h, drawn, "the resized card keeps the size he gave");
}

/// A setup saved while the window is small holds the rect of the user, not the drawn one; and a
/// saved setup loaded in a small window, then in a large one, gives the card back.
#[test]
fn a_saved_setup_holds_what_the_user_gave() {
    let mut h = with_card();
    let at_large = h.state().dock.save().expect("saved");
    resize(&mut h, Vec2::new(640.0, 480.0));
    let small = stored(&h);
    assert!((small.size() - card().size()).length() > 20.0, "the input state: the card is smaller in the window: {small:?}");
    let at_small = h.state().dock.save().expect("saved while small");
    // The file of the small window is the file of the large one for this card.
    let mut large = Harness::builder().with_size(LARGE).build_ui_state(frame, ShellUi::seeded());
    large.run_steps(3);
    large.state_mut().dock = Workspace::load(&at_small).expect("loads");
    large.run_steps(5);
    near(&large, card(), "saved while small, loaded in a large window");
    // The file of the large window, loaded in a small one, and then in a large one.
    let mut other = Harness::builder().with_size(Vec2::new(900.0, 420.0)).build_ui_state(frame, ShellUi::seeded());
    other.run_steps(3);
    other.state_mut().dock = Workspace::load(&at_large).expect("loads");
    other.run_steps(5);
    is_free(&other, "loaded small");
    let drawn = other.state().dock.rect_of(&Tab::Browser).expect("drawn");
    assert!(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 420.0)).contains_rect(drawn), "drawn inside: {drawn:?}");
    resize(&mut other, LARGE);
    near(&other, card(), "loaded in a small window, then a large one");
}

/// A card that was folded while the window was small is back at the user's size and place when it
/// is unfolded in a large window (the pass that stores the wish read only the cards that are drawn).
#[test]
fn a_folded_free_card_gets_its_size_and_place_back_at_the_unfold() {
    let mut h = with_card();
    resize(&mut h, Vec2::new(900.0, 480.0));
    h.state_mut().dock.collapse_float(&Tab::Browser, true);
    h.run_steps(4);
    assert!(h.state().dock.arrangement().iter().any(|p| p.tab == "Browser" && p.folded), "the input state: it is folded");
    resize(&mut h, LARGE);
    h.state_mut().dock.collapse_float(&Tab::Browser, false);
    h.run_steps(5);
    near(&h, card(), "folded while small, unfolded when large");
    is_free(&h, "unfolded");
}

/// A window that grows one point in a frame: the sum of the frames counts, not each frame alone.
#[test]
fn a_window_that_grows_one_point_at_a_time_gives_the_card_back() {
    let mut h = with_card();
    resize(&mut h, Vec2::new(1280.0, 560.0));
    for i in 1..=208 {
        h.set_size(Vec2::new(1280.0, 560.0 + i as f32));
        h.run_steps(1);
    }
    h.run_steps(5);
    near(&h, card(), "grown by one point a frame");
}
