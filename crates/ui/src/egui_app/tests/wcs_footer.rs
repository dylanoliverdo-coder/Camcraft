//! #870: the WCS page applies its typed origin from a fixed footer -
//! Set origin beside Close, apart from the per-field controls - flags
//! edits that are not applied yet, and says where the origin is in
//! words under its heading. Structural: painted text, AccessKit labels
//! and coarse placement; no pixels.
//! Provenance: our own page law, specced from the Makera Z1 user's
//! first-cut report on #870; no vendor material consulted.

use super::*;
use camcraft_app::stock::StockShape;
use egui_kittest::kittest::NodeT;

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

fn has_text(h: &Harness<'static, ShellUi>, want: &str) -> bool {
    super::structural::painted(h).iter().any(|(t, _)| t == want)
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

#[test]
fn set_origin_sits_in_the_footer_beside_close_and_nowhere_else() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    let set = h.get_by_label("Set origin").rect();
    let close = h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").get_by_label("Close").rect();
    // #6191: the "one row within 2 px" pin left; both stay reachable.
    assert!(set.max.x <= close.min.x, "Set origin comes first, then Close: {set:?} / {close:?}");
    // The footer is under every per-field control of the page.
    let level = h.get_by_label("Level").rect();
    assert!(set.min.y > level.max.y, "the footer is below the page body: {set:?} / {level:?}");
    // The body no longer carries its own apply button.
    assert!(h.query_all_by_label("Set Origin").count() == 0, "no second, body-level apply button");
    assert!(h.query_all_by_label("Set origin").count() == 1, "exactly one Set origin");
    assert!(!has_text(&h, super::super::wcs_footer::NOT_APPLIED), "nothing pending on a fresh page");
    super::fit_rule::reachable_at_min_window(&mut h, "WCS footer", super::fit_rule::Room::Leaf(Tab::Properties), &["Set origin", "Close"]);
}

#[test]
fn a_typed_origin_is_flagged_until_set_origin_applies_it() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    h.state_mut().state.wcs_ui.x += 5.0;
    h.run_steps(2);
    assert!(has_text(&h, super::super::wcs_footer::NOT_APPLIED), "a typed, unapplied origin is flagged");
    h.get_by_label("Set origin").click();
    h.run_steps(3);
    assert!(!has_text(&h, super::super::wcs_footer::NOT_APPLIED), "applied: no flag");
    let st = &h.state().state;
    let placed = camcraft_app::setup::wcs_entity(&st.world, camcraft_app::setup::active(&st.world).as_deref())
        .and_then(|e| model::transform_of(&st.world, &e))
        .expect("placed");
    let b = model::stock_world_aabb_for(&st.world, camcraft_app::setup::active(&st.world).as_deref()).expect("box");
    assert!((placed.pos.x - (b.min.x + 5.0)).abs() < 1e-9, "Set origin placed the typed X: {placed:?}");
    // A turn typed as another angle triple of the same rotation is not pending.
    h.state_mut().state.wcs_ui.yaw_deg = 360.0;
    h.run_steps(2);
    assert!(!has_text(&h, super::super::wcs_footer::NOT_APPLIED), "yaw 360 is the placed rotation");
}

/// #2501: Set origin is live only while the fields hold an edit the
/// placed WCS does not carry; a click with nothing pending would queue a
/// SetWcs that changes nothing and leave an empty undo step.
#[test]
fn set_origin_is_enabled_only_while_an_edit_is_pending() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    assert!(h.get_by_label("Set origin").accesskit_node().is_disabled(), "nothing pending: Set origin is greyed");
    h.state_mut().state.wcs_ui.x += 5.0;
    h.run_steps(2);
    assert!(!h.get_by_label("Set origin").accesskit_node().is_disabled(), "an edit is pending: Set origin is live");
    h.get_by_label("Set origin").click();
    h.run_steps(3);
    assert!(h.get_by_label("Set origin").accesskit_node().is_disabled(), "applied: Set origin is greyed again");
}

/// #2501: in a narrow Properties card the footer row wraps, so the
/// "Origin not applied" flag is never cut at the card's right edge. 200
/// points is above the engine's 160-point card minimum; there the flag
/// on one row with Set origin and Close ran 18 points past the edge. The
/// flag's whole galley is measured, not its clip.
#[test]
fn the_not_applied_flag_stays_inside_a_narrow_pane() {
    let _g = snapshot_guard();
    let mut h = wcs_page_on_a_block();
    h.state_mut().dock.set_width(&crate::egui_app::shell::Tab::Properties, 200.0);
    h.state_mut().state.wcs_ui.x += 5.0;
    h.run_steps(3);
    let pane = h.state().dock.rect_of(&crate::egui_app::shell::Tab::Properties).expect("properties laid out");
    fn walk(s: &egui::Shape, out: &mut Option<egui::Rect>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == super::super::wcs_footer::NOT_APPLIED => {
                *out = Some(egui::Rect::from_min_size(t.pos, t.galley.size()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut flag = None;
    for s in &h.output().shapes {
        walk(&s.shape, &mut flag);
    }
    let flag = flag.expect("an edit is pending: the flag is painted");
    assert!(flag.max.x <= pane.max.x, "the flag {flag:?} fits the pane {pane:?}");
}
