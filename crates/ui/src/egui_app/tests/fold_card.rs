//! #5888 (was the #5230 pill): a folded side card stays where it is, as
//! SolidCraft's panel host draws a collapsed card - its header strip with
//! its title and the expand arrow. No pill goes to a corner of the view.
//! The strip names the card, says its state as text with a glyph
//! (Properties also names the open operation), and the kit's arrow opens
//! the card again. The fold stays view state: no command, no history
//! entry. Positions are pinned in `page_layout_fold`.
//! Gate map: covers ui::egui_app::workspace::{fold, fold_header, cards}.
//! Provenance: our own tests, specced from the egui_kittest vendored
//! sources; no HSMWorks material involved.

use camcraft_ui_kit::fold::chip_label;
use egui_kittest::kittest::NodeT;

use super::layout::leaf_rect;
use super::*;
use crate::state::UiTarget;

pub(super) type H = Harness<'static, ShellUi>;

/// The plan's target screen (#4245): 1366 x 768, the demo document, with
/// Contour1 open in Properties.
pub(super) fn seeded() -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    h
}

pub(super) fn fold_both(h: &mut H) {
    for tab in [Tab::Browser, Tab::Properties] {
        assert!(h.state_mut().dock.fold(&tab), "{} folds", tab.title());
    }
    h.run_steps(4);
}

/// The texts painted on the folded strip of `tab`.
pub(super) fn strip_texts(h: &H, tab: &Tab) -> Vec<String> {
    let Some(r) = leaf_rect(&h.state().dock, tab) else { panic!("{} keeps its strip", tab.title()) };
    super::structural::painted(h).into_iter().filter(|(_, p)| r.expand(1.0).contains(*p)).map(|(t, _)| t).collect()
}

/// A real pointer click at `at`.
pub(super) fn click_at(h: &mut H, at: egui::Pos2) {
    set_pos(h, at);
    h.run_steps(2);
    button_at(h, egui::PointerButton::Primary, at, true);
    button_at(h, egui::PointerButton::Primary, at, false);
    h.run_steps(3);
}

/// The kit's expand arrow on the strip of `tab`.
pub(super) fn arrow(h: &H, tab: &Tab) -> egui::Pos2 {
    let Some(r) = h.state().dock.chrome(tab, workspace::Chrome::Collapse) else { panic!("{} has its arrow", tab.title()) };
    r.center()
}

/// The selection version and the camera angles: what a press that also
/// reached the view would change.
fn view_facts(h: &H) -> (u64, f64, f64) {
    let st = &h.state().state;
    (st.selection_version, st.cam.yaw, st.cam.pitch)
}

#[test]
fn a_folded_card_keeps_its_name_on_its_strip() {
    let mut h = seeded();
    fold_both(&mut h);
    let browser = strip_texts(&h, &Tab::Browser);
    assert!(browser.iter().any(|t| t == "Browser"), "the strip names its card: {browser:?}");
    assert!(browser.iter().any(|t| t.starts_with('\u{26A0}')), "and its counts as text with a glyph: {browser:?}");
    let props = strip_texts(&h, &Tab::Properties);
    assert!(props.iter().any(|t| t == "Properties"), "the strip names its card: {props:?}");
    assert!(props.iter().any(|t| t == "Contour1"), "and the open operation: {props:?}");
    assert!(props.iter().any(|t| t.starts_with("\u{26A0} Refused")), "and its state (#5488): {props:?}");
}

#[test]
fn a_click_on_the_arrow_opens_the_card_without_a_command() {
    let mut h = seeded();
    let open = leaf_rect(&h.state().dock, &Tab::Browser).expect("docked").width();
    let history = h.state().state.history.done_len();
    let facts = view_facts(&h);
    fold_both(&mut h);
    let at = arrow(&h, &Tab::Browser);
    click_at(&mut h, at);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "one click on the arrow opens the card");
    let now = leaf_rect(&h.state().dock, &Tab::Browser).expect("docked").width();
    assert!((now - open).abs() < 2.0, "back at its open width {open}: {now}");
    assert!(h.state().dock.is_folded(&Tab::Properties), "the other card stays folded");
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "a fold is view state, not a command: {:?}", st.pending);
    assert_eq!(st.history.done_len(), history, "the unfold adds no history entry");
    assert_eq!(view_facts(&h), facts, "the press was the arrow's: the selection and the camera stay");
}

/// #5430 probe 1, kept: a click on a folded strip is not a pick in the view.
#[test]
fn a_click_on_a_folded_strip_does_not_pick_in_the_view() {
    let mut h = seeded();
    fold_both(&mut h);
    let Some(strip) = leaf_rect(&h.state().dock, &Tab::Browser) else { panic!("the strip") };
    let (picks, ..) = view_facts(&h);
    let status = h.state().state.status.clone();
    click_at(&mut h, strip.center());
    assert_eq!(h.state().state.selection_version, picks, "the click picked in the view");
    assert_eq!(h.state().state.status, status, "the view reported a pick result");
}

/// #5430 probe 2, kept: a drag that starts on a folded strip does not
/// orbit the view.
#[test]
fn a_drag_from_a_folded_strip_does_not_orbit_the_view() {
    let mut h = seeded();
    fold_both(&mut h);
    let Some(from) = leaf_rect(&h.state().dock, &Tab::Properties).map(|r| r.center()) else { panic!("the strip") };
    let (_, yaw, pitch) = view_facts(&h);
    // A drag of a card repaints on its own while it lasts (the live outline of the
    // landing, #9759): one event and two frames at a time, no `run` to rest.
    let event = |h: &mut Harness<'static, ShellUi>, e: egui::Event| {
        h.input_mut().events.push(e);
        h.run_steps(2);
    };
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    event(&mut h, egui::Event::PointerMoved(from));
    event(&mut h, button(from, true));
    for step in 1..=4 {
        event(&mut h, egui::Event::PointerMoved(from - Vec2::new(40.0 * step as f32, -25.0 * step as f32)));
    }
    event(&mut h, button(from - Vec2::new(160.0, -100.0), false));
    h.run_steps(3);
    let (_, now_yaw, now_pitch) = view_facts(&h);
    assert_eq!((now_yaw, now_pitch), (yaw, pitch), "a drag from the strip orbited the view");
}

/// #5888: the strip's state keeps an accessible name that names the card,
/// and no pill button stands anywhere.
#[test]
fn the_folded_strip_says_its_state_by_name_and_no_pill_stands() {
    let mut h = seeded();
    fold_both(&mut h);
    for title in ["Browser", "Properties"] {
        assert!(h.query_by_role_and_label(egui::accesskit::Role::Button, &chip_label(title)).is_none(), "no {title} pill");
        // egui puts a label widget's text in its value or its label.
        let names: Vec<String> = h
            .get_all_by_role(egui::accesskit::Role::Label)
            .filter_map(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value()))
            .filter(|l| l.contains("folded"))
            .collect();
        let label = names.iter().find(|l| l.starts_with(&format!("{title} folded: ")));
        assert!(label.as_ref().is_some_and(|l| l.contains('\u{26A0}')), "{title}: the state by name: {names:?}");
    }
}

fn viewport_bar_drawn(h: &H) -> bool {
    super::structural::painted(h).iter().any(|(t, _)| t == "Viewport")
}

/// #5229: the view is no card, so it has no "Viewport" tab bar - open,
/// folded or open again.
#[test]
fn folded_cards_leave_no_viewport_tab_bar() {
    let mut h = seeded();
    assert!(!viewport_bar_drawn(&h), "open cards: the view has no tab bar (revD)");
    fold_both(&mut h);
    assert!(!viewport_bar_drawn(&h), "no \"Viewport\" tab bar while a side card is folded");
    h.state_mut().dock.unfold(&Tab::Browser);
    h.state_mut().dock.unfold(&Tab::Properties);
    h.run_steps(4);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "unfolded");
    assert!(!viewport_bar_drawn(&h), "unfolded: no tab bar comes back");
}

/// #5888: the Properties strip names the card first, then the operation
/// (the #5230 pill named the operation alone, so the user could not tell
/// which card it was).
#[test]
fn the_properties_strip_names_the_card_and_the_operation() {
    let mut h = seeded();
    fold_both(&mut h);
    let painted = super::structural::painted(&h);
    let Some(strip) = leaf_rect(&h.state().dock, &Tab::Properties) else { panic!("the strip") };
    let x_of = |want: &str| painted.iter().find(|(t, p)| t == want && strip.expand(1.0).contains(*p)).map(|(_, p)| p.x);
    let (Some(card), Some(op)) = (x_of("Properties"), x_of("Contour1")) else { panic!("both names: {painted:?}") };
    assert!(card < op, "the card's name leads: {card} then {op}");
}

/// A menu item that would do nothing is not offered: the old dock's "Hide
/// tab bar" is never in a card's menu, with the cards open or folded.
#[test]
fn the_dock_hide_tab_bar_item_is_never_offered() {
    let mut h = seeded();
    let open_properties_menu = |h: &mut H| {
        let r = h.state().dock.chrome(&Tab::Properties, workspace::Chrome::Menu).expect("the card has its menu button");
        click_at(h, r.center());
    };
    open_properties_menu(&mut h);
    assert!(h.state().dock.menu_open(), "control: with the cards open the card menu opens");
    assert!(h.query_by_label("Hide tab bar").is_none(), "open cards: no Hide tab bar item");
    let mut h = seeded();
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(4);
    open_properties_menu(&mut h);
    assert!(h.state().dock.menu_open(), "control: a folded card beside, the menu opens");
    assert!(h.query_by_label("Hide tab bar").is_none(), "a folded card: no Hide tab bar item");
}

/// A narrow window keeps the folded card as its strip, and the View menu
/// of the bar opens it (a layout request). (At this 130 pt window the kit lays the strip past
/// the window edge, so its own arrow is not on screen.)
#[test]
fn a_narrow_window_keeps_the_strip_and_the_view_door_opens_it() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(130.0, 700.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(8);
    let d = &h.state().dock;
    assert!(d.is_folded(&Tab::Browser), "still folded");
    let strip = leaf_rect(d, &Tab::Browser).expect("the folded card stays as its strip");
    assert!(strip.height() < 40.0, "a header strip, not a card: {strip:?}");
    h.state_mut().state.layout_request = Some(crate::state::LayoutRequest::Show(crate::state::Panel::Browser));
    h.run_steps(3);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "the View menu unfolds it");
}

/// The way back stays with another tab beside Properties (#5230 review):
/// AI Chat docks beside Properties, the view keeps no tab bar, and the
/// Browser's arrow opens it again.
#[test]
fn a_card_with_another_tab_beside_keeps_the_way_back() {
    let mut h = seeded();
    h.state_mut().dock.add_tab_beside(&Tab::Viewport, Tab::AiChat);
    h.run_steps(3);
    assert!(!h.state().dock.same_pane(&Tab::Viewport, &Tab::AiChat), "no tab joins the view");
    h.state_mut().state.layout_request = Some(crate::state::LayoutRequest::Show(crate::state::Panel::AiChat));
    h.run_steps(3);
    assert!(h.state().dock.same_pane(&Tab::Properties, &Tab::AiChat), "AI Chat docks beside Properties");
    assert!(h.state_mut().dock.fold(&Tab::Browser));
    h.run_steps(6);
    assert!(!viewport_bar_drawn(&h), "the view has no tab bar");
    let at = arrow(&h, &Tab::Browser);
    click_at(&mut h, at);
    assert!(!h.state().dock.is_folded(&Tab::Browser), "the way back unfolds the Browser");
}
