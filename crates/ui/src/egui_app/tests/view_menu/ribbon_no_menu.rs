//! #9760: a ribbon group with no menu (Setup) shows no arrow beside its name, its name is no
//! button, and a click on it opens nothing. A group with a menu keeps both. The folded
//! ribbon says the same.
//! Gate map: covers ui::egui_app::panes (ribbon_row, ribbon_fold).
//! Provenance: our own tests over our own ribbon; no vendor material.

use egui::{Pos2, Rect, Shape, Vec2};

use super::super::ribbon_kit_row::drawn;
use super::*;

/// Every painted shape of the last frame, flattened, in paint order.
fn shapes(h: &H) -> Vec<Shape> {
    fn walk(s: &Shape, out: &mut Vec<Shape>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            s => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// Where the kit puts the arrow of a group label: a little right of the end of its word.
fn arrow_zone(h: &H, label: Rect, word: &str) -> Rect {
    let kt = solidcraft_theme::Tokens::get();
    let painter = h.ctx.layer_painter(egui::LayerId::background());
    let w = painter.layout_no_wrap(word.to_owned(), egui::FontId::proportional(kt.font_caption), kt.text_dim).size().x;
    Rect::from_center_size(Pos2::new(label.center().x + w / 2.0 + 1.0, label.center().y + 0.5), Vec2::splat(3.0))
}

/// Whether the last shape that is no text and touches `zone` is a fill of the card's colour (a
/// cover) and not the arrow of the kit.
fn covered(h: &H, zone: Rect) -> bool {
    let ink = panes::ribbon_row::cover_fill(&theme::current());
    let last = shapes(h).into_iter().filter(|s| !matches!(s, Shape::Text(_))).rfind(|s| s.visual_bounding_rect().intersects(zone));
    matches!(last, Some(Shape::Rect(r)) if r.fill == ink)
}

#[test]
fn a_group_with_no_menu_has_no_arrow_and_no_button_and_opens_nothing() {
    let mut h = shell();
    let row = drawn(&h);
    let (mut none, mut some) = (0, 0);
    for g in row.groups.iter().filter(|g| g.label.is_some()) {
        let label = g.label.expect("a label");
        let cover = covered(&h, arrow_zone(&h, label, g.title));
        let button = h.query_by_role_and_label(Role::Button, &panes::group_name(g.title)).is_some();
        if g.cmds.is_empty() {
            none += 1;
            assert!(cover, "{}: the arrow of the kit is covered", g.title);
            assert!(!button, "{}: the name of a group with no menu is no button", g.title);
        } else {
            some += 1;
            assert!(!cover, "{}: a group with a menu keeps its arrow", g.title);
            assert!(button, "{}: a group with a menu has its button", g.title);
        }
    }
    assert!(none >= 1 && some >= 2, "the row has groups of both kinds: {none} without, {some} with a menu");
    // A click on the name of Setup: no menu opens, no setup is made.
    let setup = row.groups.iter().find(|g| g.title == "Setup").and_then(|g| g.label).expect("the Setup label");
    let setups = camcraft_app::setup::names(&h.state().state.world);
    super::click_viewport(&mut h, setup.center());
    h.run_steps(3);
    let rows = h.ctx.data(|d| d.get_temp::<Vec<(panes::Cmd, Rect)>>(egui::Id::unique(panes::DROP_KEY)));
    assert!(rows.is_none(), "a click on the name opens no menu: {rows:?}");
    assert!(!panes::ribbon_row::any_fixed_open(&h.ctx), "no group menu is open");
    assert_eq!(camcraft_app::setup::names(&h.state().state.world), setups, "the name is no Setup button");
}

/// The covering colour is opaque also for a theme whose card colour is not.
#[test]
fn the_cover_of_the_arrow_is_opaque_for_a_card_colour_that_is_not() {
    let mut pal = theme::Tokens::DARK;
    for alpha in [0_u8, 60, 128, 254, 255] {
        pal.ink = egui::Color32::from_rgba_unmultiplied(40, 50, 60, alpha);
        let fill = panes::ribbon_row::cover_fill(&pal);
        assert_eq!(fill.a(), 255, "a card colour of alpha {alpha} is covered by {fill:?}");
    }
    pal.ink = egui::Color32::from_rgb(40, 50, 60);
    assert_eq!(panes::ribbon_row::cover_fill(&pal), pal.ink, "an opaque card colour covers as itself");
}

/// The folded ribbon: a group with one action and no menu is that action's button, and a click on
/// its name makes the setup (one undo step). A group with a menu still opens its menu.
#[test]
fn the_folded_ribbon_acts_with_a_group_with_no_menu() {
    let mut h = shell();
    pick(&mut h, panes::RIBBON);
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Button, "Setup").is_none(), "the buttons of the row are gone");
    let steps = h.state().state.history.done_entry_ids().len();
    h.get_by_role_and_label(Role::Button, &panes::group_name("Setup")).click();
    h.run_steps(4);
    let names = camcraft_app::setup::names(&h.state().state.world);
    assert_eq!(names, ["Setup1", "Setup2"], "the name Setup made the next setup");
    assert_eq!(h.state().state.history.done_entry_ids().len(), steps + 1, "one undo step");
    assert!(matches!(&h.state().state.ui_target, crate::state::UiTarget::SetupNode(n, _) if n == "Setup2"), "its page is open");
    assert!(h.query_by_role_and_label(Role::Button, &panes::group_name("2D")).is_some(), "2D is a button with a menu");
}

/// From a document with only the implicit setup: Setup becomes Setup1, the new one is Setup2, one
/// undo step, and the command runs the way the Browser's New setup does (`State::run`): it resets
/// the feedback of the command before.
#[test]
fn a_click_on_setup_from_the_implicit_setup_runs_the_way_of_the_browser() {
    let mut h = shell();
    assert!(camcraft_app::setup::names(&h.state().state.world).is_empty(), "only the implicit setup");
    h.state_mut().state.feedback_at = Some([1.0, 2.0, 3.0]);
    let steps = h.state().state.history.done_entry_ids().len();
    h.get_by_role_and_label(Role::Button, "Setup").click();
    h.run_steps(4);
    let st = &h.state().state;
    assert_eq!(camcraft_app::setup::names(&st.world), ["Setup1", "Setup2"], "Setup becomes Setup1, the new one is Setup2");
    assert_eq!(camcraft_app::setup::active(&st.world).as_deref(), Some("Setup2"));
    assert_eq!(st.history.done_entry_ids().len(), steps + 1, "one undo step");
    assert!(st.feedback_at.is_none(), "the command reset the feedback of the one before it");
    assert!(matches!(&st.ui_target, crate::state::UiTarget::SetupNode(n, _) if n == "Setup2"), "the page of the new setup is open");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert!(camcraft_app::setup::names(&st.world).is_empty(), "one Undo gives back the implicit setup only");
}

/// The Setup group in a narrow window (a long setup name) still acts: its button makes the next
/// setup, or its row in the » menu does (the menu listed no row for it). The caption stays in its room.
#[test]
fn a_collapsed_setup_group_still_acts_down_to_the_smallest_width() {
    let mut kinds = std::collections::BTreeSet::new();
    for width in (300..=1366).rev().step_by(38).map(|w| w as f32) {
        let mut h = Harness::builder().with_size(Vec2::new(width, 700.0)).build_ui_state(frame, ShellUi::seeded());
        h.run_steps(3);
        h.state_mut().state.run(CommandKind::CreateSetup { name: Some("WWWWWWWWWWWWWWWWWW".into()), datum_from: None });
        h.run_steps(4);
        let before = camcraft_app::setup::names(&h.state().state.world).len();
        let row = drawn(&h);
        let cell = row.cells.iter().find(|c| c.cmd == panes::Cmd::Setups).map(|c| c.rect);
        let group = row.groups.iter().find(|g| g.title == "Setup").and_then(|g| g.rect);
        let what = match (cell, group) {
            (Some(rect), _) => {
                super::click_viewport(&mut h, rect.center());
                "the button"
            }
            (None, Some(rect)) => {
                super::click_viewport(&mut h, rect.center());
                "the collapsed group"
            }
            (None, None) => {
                assert!(row.more, "{width}: the group is in the » menu");
                h.get_by_label("\u{bb}").click();
                h.run_steps(3);
                // The rows named Setup in the open menu: the submenu first, then its row.
                for _ in 0..2 {
                    let mut at: Vec<Rect> = h.query_all_by_role_and_label(Role::Button, "Setup").map(|n| n.rect()).collect();
                    at.sort_by(|a, b| a.min.x.total_cmp(&b.min.x).then(a.min.y.total_cmp(&b.min.y)));
                    if let Some(r) = at.last() {
                        super::click_viewport(&mut h, r.center());
                        h.run_steps(3);
                    }
                }
                "the » menu"
            }
        };
        h.run_steps(4);
        kinds.insert(what);
        assert_eq!(camcraft_app::setup::names(&h.state().state.world).len(), before + 1, "{width}: {what} makes the next setup");
        if let Some(g) = row.groups.iter().find(|g| g.title == "Setup")
            && let (Some(rect), Some(label)) = (g.rect, g.label)
        {
            assert!(rect.expand(1.0).contains_rect(label), "{width}: the caption stays in the room of its group");
        }
    }
    eprintln!("KINDS {kinds:?}");
    assert!(kinds.contains("the button") && kinds.contains("the » menu"), "the widths reach the button and the » menu: {kinds:?}");
}
