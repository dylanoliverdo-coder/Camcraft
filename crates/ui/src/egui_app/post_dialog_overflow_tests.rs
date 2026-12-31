//! #5352, #5958: the Post window is the kit's fixed-width card with a
//! scrolled body under a fixed footer. Once the declared options overflow
//! the body, Apply keeps its place from frame to frame, and a click aimed at
//! it lands. A refusal stays on screen while the body is scrolled, and the
//! body keeps its scroll offset between frames.
//!
//! Provenance: our own window law; no vendor material consulted.

use camcraft_app::commands::SetSetupPost;
use camcraft_app::post::options::OptionValue;
use camcraft_app::schema::PostRef;
use camcraft_app::setup_post_options;
use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::Queryable;

use super::post_dialog_keys_tests::frame;
use super::post_dialog_tests::postable_face;
use crate::egui_app::test_harness::Harness;
use crate::state::CommandKind;

#[test]
fn apply_stays_put_while_a_posts_options_overflow_the_list() {
    let mut state = postable_face();
    let post = PostRef::Named("Doosan DNM".into());
    state.history.execute(&state.world,
        SetSetupPost::new(&state.world, "Setup1", Some(post.clone())).expect("own post"));
    state.pending.push_back(CommandKind::PostProgramDialog);
    state.drain_actions();
    let dlg = state.post_dialog.as_mut().expect("dialog");
    assert_eq!(dlg.post, post, "the dialog shows the setup's own post");
    dlg.values.insert("writeVersion".into(), OptionValue::Bool(true));
    // The Doosan post declares 16 options, more than the body holds.
    let mut h = Harness::builder().with_size(Vec2::new(1100.0, 1100.0)).build_ui_state(frame, state);
    h.run();
    let settled = h.get_by_role_and_label(Role::Button, "Apply").rect();
    for n in 1..=3 {
        h.run_steps(1);
        let now = h.get_by_role_and_label(Role::Button, "Apply").rect();
        assert_eq!(now, settled, "Apply moved on frame {n} after the dialog settled");
    }
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(2);
    let doc = setup_post_options::script_document(&h.state().world);
    let key = setup_post_options::post_key(&post);
    assert_eq!(doc.for_post(&key).get("writeVersion"), Some(&OptionValue::Bool(true)), "the click on Apply applies the option");
}

/// A Doosan dialog on a screen too low for its 16 options, with the program
/// number `number`.
fn doosan(number: &str) -> Harness<'static, crate::state::State> {
    let mut state = postable_face();
    let post = PostRef::Named("Doosan DNM".into());
    state.history.execute(&state.world,
        SetSetupPost::new(&state.world, "Setup1", Some(post)).expect("own post"));
    state.pending.push_back(CommandKind::PostProgramDialog);
    state.drain_actions();
    state.post_dialog.as_mut().expect("dialog").program_number = number.into();
    let mut h = Harness::builder().with_size(Vec2::new(1100.0, 700.0)).build_ui_state(frame, state);
    h.run();
    h
}

fn number_top(h: &Harness<'static, crate::state::State>) -> f32 {
    h.get_by_role_and_label(Role::TextInput, "Program number").rect().top()
}

/// Scroll the body down with the wheel, the pointer over it.
fn scroll_down(h: &mut Harness<'static, crate::state::State>) {
    h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(550.0, 350.0)));
    h.input_mut().events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -600.0),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run_steps(3);
}

/// The body keeps its scroll offset from one frame to the next (a stable
/// window id): the options below the fold stay reachable.
#[test]
fn the_body_keeps_its_scroll_offset_between_frames() {
    let mut h = doosan("1");
    let before = number_top(&h);
    scroll_down(&mut h);
    // The wheel scrolls with an animation: let it settle first.
    h.run_steps(40);
    let scrolled = number_top(&h);
    assert!(scrolled < before - 10.0, "the wheel scrolled the body: {before} -> {scrolled}");
    h.run_steps(4);
    assert!((number_top(&h) - scrolled).abs() < 0.5, "the offset survives the next frames");
}

/// A refusal before posting is visible with the body scrolled to the bottom:
/// it stands in the footer, beside the buttons, and nothing is queued.
#[test]
fn a_refusal_stays_visible_while_the_body_is_scrolled() {
    let mut h = doosan("abc");
    let before = number_top(&h);
    scroll_down(&mut h);
    assert!(number_top(&h) < before - 10.0, "the body is scrolled");
    h.get_by_role_and_label(Role::Button, "Post…").click();
    h.run_steps(3);
    assert!(h.state().post_dialog.is_some(), "a refused post leaves the dialog open");
    assert!(h.state().pending.is_empty(), "a refused post queues nothing");
    let msg = h.get_by_label_contains("Program number must be an integer").rect();
    let post = h.get_by_role_and_label(Role::Button, "Post…").rect();
    let screen = h.ctx.content_rect();
    assert!(screen.contains_rect(msg), "the refusal {msg:?} is on screen {screen:?}");
    // #6191: the "footer row within 30 px" pin left; the refusal and Post
    // stay on the screen.
    assert!(screen.contains_rect(post), "Post {post:?} is on screen {screen:?}");
}
