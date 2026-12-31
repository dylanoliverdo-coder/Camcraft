//! #870: the WCS page says where the origin is in words under its heading,
//! and no typed origin waits for a button that a user can miss: a committed
//! field moves the origin, one undo step for each (flow slice 6).
//! Structural: painted text and AccessKit labels; no pixels.
//! Provenance: our own page law, specced from the Makera Z1 user's
//! first-cut report on #870; no vendor material consulted.

use super::*;
use camcraft_app::stock::StockShape;

fn wcs_page_on_a_block() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 900.0))
        .build_ui_state(frame, ShellUi::blank());
    {
        let st = &mut h.state_mut().state;
        let shape = StockShape::Box { dx: 100.0, dy: 50.0, dz: 20.0 };
        st.pending.push_back(CommandKind::SetStock { shape, pos: [0.0, 0.0, 0.0], yaw_deg: 0.0 });
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.drain_actions();
        let b = model::stock_world_aabb_for(&st.world, camcraft_app::setup::active(&st.world).as_deref())
            .expect("stock box");
        st.pending.push_back(CommandKind::SetWcs {
            pos: [b.min.x, b.min.y, b.max.z],
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: 0.0,
        });
        st.drain_actions();
        crate::actions::target(st, UiTarget::Wcs);
    }
    h.run_steps(3);
    h
}

#[test]
fn the_page_says_where_the_origin_is_in_words() {
    let _g = snapshot_guard();
    let h = wcs_page_on_a_block();
    let texts = super::structural::painted(&h);
    assert!(
        texts.iter().any(|(t, _)| t.ends_with(" origin: top of stock, front-left corner - the program's zero point")),
        "the WCS page states where its origin is: {texts:?}"
    );
    // #2501: plain words, no coordinate notation in the page's text.
    assert!(!texts.iter().any(|(t, _)| t.contains("X0 Y0 Z0")), "no coordinate notation: {texts:?}");
}

type H = Harness<'static, ShellUi>;

fn placed(h: &H) -> camcraft_app::schema::Location {
    let w = &h.state().state.world;
    camcraft_app::setup::wcs_entity(w, camcraft_app::setup::active(w).as_deref()).and_then(|e| model::transform_of(w, &e)).expect("placed")
}

/// #870, flow slice 6: the page has no button that applies the origin.
#[test]
fn the_page_has_no_button_that_applies_the_origin() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    assert!(h.query_by_label("Set origin").is_none());
    super::fit_rule::reachable_at_min_window(&mut h, "Work zero", super::fit_rule::Room::Leaf(Tab::Properties), &["X origin", "Level"]);
}

#[test]
fn a_committed_origin_field_moves_the_origin_in_one_undo_step() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    let (before, steps) = (placed(&h).pos, h.state().state.history.done_len());
    super::untouched_fields::type_digits(&mut h, "X origin", 0, "12.5");
    assert_eq!(placed(&h).pos.x, 12.5, "Enter moves the origin");
    assert_eq!((placed(&h).pos.y, placed(&h).pos.z), (before.y, before.z));
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(3);
    assert_eq!(placed(&h).pos, before);
    assert_eq!(h.state().state.wcs_ui.x, before.x, "the field reads the document back");
}

/// #2501: a field that is left without a change makes no undo step.
#[test]
fn an_untouched_origin_field_makes_no_step() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    let steps = h.state().state.history.done_len();
    let shown = placed(&h).pos.x;
    super::untouched_fields::click_in_and_out(&mut h, "X origin", 0, super::untouched_fields::Leave::Enter, "");
    super::untouched_fields::type_digits(&mut h, "X origin", 0, &shown.to_string());
    // The same rotation in other angles is no change either.
    super::untouched_fields::type_digits(&mut h, "Turn about Z (yaw)", 0, "360");
    assert_eq!(h.state().state.history.done_len(), steps);
}

/// An edit is not lost when the next click opens another page or another
/// setup: it lands on the setup that it was typed for.
#[test]
fn an_edit_lands_before_another_page_opens() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    {
        let st = &mut h.state_mut().state;
        st.wcs_ui.x = 7.0;
        st.wcs_ui.edited = true;
        crate::actions::target(st, UiTarget::None);
        st.doc_version += 1; // a background result lands in the same frame
    }
    h.run_steps(3);
    assert_eq!(placed(&h).pos.x, 7.0);
}
