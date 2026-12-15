//! One window size, the post beside the machine and the skip box of the New setup guide (#5393).
//! Provenance: our own setup workflow, tested through the shell's AccessKit tree.
//! Gate map: covers ui::egui_app::guided_setup, ui::egui_app::layout::guide, ui::state_guided_setup.

use super::*;
use crate::egui_app::guided_setup::{ENTRY, SET_STOCK_WCS, TITLE};
use camcraft_app::schema::PostRef;
use camcraft_app::{setup, setup_mount};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn blank() -> H {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank())
}

fn click(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click_accesskit();
    h.run_steps(3);
}

fn open(h: &mut H) {
    crate::actions::target(&mut h.state_mut().state, UiTarget::Setups);
    h.run_steps(3);
    click(h, ENTRY);
}

fn draft(h: &mut H) -> &mut crate::state::guided_setup::GuidedSetup {
    h.state_mut().state.setups_ui.guide.as_mut().expect("guide open")
}

fn rect(h: &H, role: Role, label: &str) -> egui::Rect {
    h.get_by_role_and_label(role, label).rect()
}

/// #6191: the wizard's buttons pass the one fit rule on every page - at
/// 1280 x 720 Back, Cancel and Next (Finish on the last page) stay
/// reachable on the screen. Before, this test pinned the same rects on
/// every page (pixel pins that held back the kit move, #5958).
#[test]
fn the_window_and_its_buttons_are_reachable_on_every_page() {
    let mut h = blank();
    open(&mut h);
    assert!(h.query_by_label(TITLE).is_some(), "the guide is open");
    for page in 0..3 {
        click(&mut h, "Next");
        let next = if page == 2 { "Finish" } else { "Next" };
        super::fit_rule::reachable_at_min_window(
            &mut h,
            &format!("guided setup page {page}"),
            super::fit_rule::Room::Screen,
            &[TITLE, "Back", "Cancel", next],
        );
        let (back, forward) = (rect(&h, Role::Button, "Back"), rect(&h, Role::Button, next));
        assert!(back.left() < forward.left(), "page {page}: Back {back:?} comes before {next} {forward:?}");
    }
}

/// #6191: a not-yet reason (the refusal of Next) and Next itself stay
/// reachable at 1280 x 720. Before: "the reason does not move Next" (an
/// exact-rect pin).
#[test]
fn a_not_yet_reason_keeps_the_reason_and_the_buttons_reachable() {
    let mut h = blank();
    open(&mut h);
    click(&mut h, "Next");
    draft(&mut h).set_block = true;
    draft(&mut h).block_size[0] = 0.0;
    h.run_steps(3);
    assert!(h.query_by_label_contains("must be finite and positive").is_some());
    super::fit_rule::reachable_at_min_window(
        &mut h,
        "guided setup, not yet",
        super::fit_rule::Room::Screen,
        &["must be finite and positive", "Next", "Back", "Cancel"],
    );
}

#[test]
fn the_post_follows_the_machine_and_a_setup_takes_it() {
    let mut h = blank();
    h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    open(&mut h);
    let count = draft(&mut h).machine_names.len();
    let mut found = None;
    for i in 1..count {
        draft(&mut h).machine_index = i;
        h.run_steps(2);
        let d = draft(&mut h);
        if d.post_index != 0 {
            found = Some((i, d.post_names[d.post_index].clone()));
            break;
        }
    }
    let (_, post) = found.expect("a shipped machine names a post that differs from the document's");
    assert!(h.query_by_role_and_label(Role::ComboBox, "Post processor").is_some());
    for _ in 0..3 {
        click(&mut h, "Next");
    }
    click(&mut h, "Finish");
    let world = &h.state().state.world;
    let name = setup::active(world).expect("active setup");
    assert_eq!(setup_mount::own_post(world, Some(&name)), Some(PostRef::Named(post)));
}

#[test]
fn the_follow_choice_leaves_the_setup_on_the_document_post() {
    let mut h = blank();
    h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    open(&mut h);
    draft(&mut h).post_index = 0;
    for _ in 0..3 {
        click(&mut h, "Next");
    }
    click(&mut h, "Finish");
    let world = &h.state().state.world;
    let name = setup::active(world).expect("active setup");
    assert_eq!(setup_mount::own_post(world, Some(&name)), None);
}

#[test]
fn the_box_skips_stock_and_wcs_and_the_setup_is_valid_with_defaults() {
    let mut h = blank();
    open(&mut h);
    assert!(h.query_by_role_and_label(Role::CheckBox, SET_STOCK_WCS).is_some());
    assert!(draft(&mut h).set_stock_wcs, "on by default");
    h.get_by_role_and_label(Role::CheckBox, SET_STOCK_WCS).click();
    h.run_steps(3);
    assert!(!draft(&mut h).set_stock_wcs);
    assert!(h.query_by_label("Step 1 of 2: Machine").is_some());
    click(&mut h, "Next");
    assert!(h.query_by_label("Step 2 of 2: Review").is_some());
    // #6191: Finish is reachable (was: "at Next's place", a pixel pin).
    super::fit_rule::reachable_at_min_window(&mut h, "guided setup review", super::fit_rule::Room::Screen, &["Finish"]);
    click(&mut h, "Back");
    assert!(h.query_by_label("Step 1 of 2: Machine").is_some());
    click(&mut h, "Next");
    assert!(!h.get_by_role_and_label(Role::Button, "Finish").accesskit_node().is_disabled());
    click(&mut h, "Finish");
    let world = &h.state().state.world;
    assert!(h.state().state.setups_ui.guide.is_none());
    assert!(setup::active(world).is_some(), "the setup exists");
}

#[test]
fn a_block_entered_before_the_box_is_cleared_is_not_applied() {
    let mut h = blank();
    open(&mut h);
    draft(&mut h).set_block = true;
    draft(&mut h).set_stock_wcs = false;
    h.run_steps(2);
    click(&mut h, "Next");
    click(&mut h, "Finish");
    let world = &h.state().state.world;
    let name = setup::active(world).expect("active setup");
    let _ = name;
    assert!(
        setup::stock_entity(world, None).is_none_or(|e| camcraft_app::model::stock_def_of(world, &e).is_none()),
        "no block was placed"
    );
}
