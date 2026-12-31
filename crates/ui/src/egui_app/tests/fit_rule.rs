//! #6191: the one layout fit rule of the UI tests (the maintainer's
//! decision on #6191). At the minimum window - 1280 x 720 logical px -
//! each window and page keeps its primary actions (OK, Cancel, Apply,
//! Post, Next, Back and the like) and each refusal or Blocked state
//! reachable. The user may scroll the body to reach one. An action that
//! is still hidden or clipped after that scroll fails the rule. Exact
//! positions, row heights and "fits without a scroll" are not pinned.
//! Gate map: covers ui::egui_app (every page and window, through the
//! tests that call it).
//! Provenance: our own test rule over the egui_kittest AccessKit tree; no
//! HSMWorks material involved.

use super::*;
use egui::accesskit::{NodeId, Role};
use egui_kittest::kittest::NodeT;

/// The stated minimum window of the rule, in logical px.
pub(super) const MIN_WINDOW: Vec2 = Vec2::new(1280.0, 720.0);

/// Where a reachable action must stand, whole, after the scroll. A test
/// with a window, a modal or a card rect calls [`assert_reachable`].
pub(super) enum Room {
    /// The window's own screen.
    Screen,
    /// A dock leaf (a page stands in the Properties leaf).
    Leaf(Tab),
}

/// Which copy of a name must be reachable.
#[derive(Clone, Copy)]
pub(super) enum Which {
    /// Any copy (the first that a scroll brings whole into view).
    Any,
    /// The lowest copy (a footer button that shares its name with a
    /// title-row button).
    Lowest,
}

/// The rule for the shell: sets the window to [`MIN_WINDOW`], then, for
/// each label, scrolls to it as a user can and asserts that it stands
/// whole and unclipped on the screen and in `room`.
pub(super) fn reachable_at_min_window(h: &mut Harness<'static, ShellUi>, who: &str, room: Room, labels: &[&str]) {
    let rect = min_window_room(h, who, room);
    assert_reachable(h, who, rect, labels);
}

/// [`reachable_at_min_window`] for one name of one role and copy (a
/// check box that shares its name with its caption, a footer Close).
pub(super) fn reachable_at_min_window_as(h: &mut Harness<'static, ShellUi>, who: &str, room: Room, role: Role, copy: Which, label: &str) {
    let rect = min_window_room(h, who, room);
    reach(h, who, rect, label, Some(role), copy);
}

/// A page's primary actions and refusals in the Properties leaf at the
/// minimum window (the page law's half of the rule).
pub(super) fn assert_page_reachable(h: &mut Harness<'static, ShellUi>, page: &str, actions: &[&str]) {
    reachable_at_min_window(h, &format!("{page} page"), Room::Leaf(Tab::Properties), actions);
}

fn min_window_room(h: &mut Harness<'static, ShellUi>, who: &str, room: Room) -> egui::Rect {
    h.set_size(MIN_WINDOW);
    h.run_steps(3);
    match room {
        Room::Screen => h.ctx.content_rect(),
        Room::Leaf(tab) => super::layout::leaf_rect(&h.state().dock, &tab)
            .unwrap_or_else(|| panic!("{who}: the {} leaf is not laid out at {MIN_WINDOW:?}", tab.title())),
    }
}

/// The rule's check in a harness of any state, at the harness's present
/// size: each label is found (by its exact name, else by a name that
/// holds it) and scrolled into view; then a copy must stand whole in
/// `room` and on the screen, and egui's clip must not cut it (its
/// interact rect holds its whole rect). A primary action that no scroll
/// brings into view, or that a scroll area or a footer clips, fails.
pub(super) fn assert_reachable<S>(h: &mut Harness<'_, S>, who: &str, room: egui::Rect, labels: &[&str]) {
    for label in labels {
        reach(h, who, room, label, None, Which::Any);
    }
}

/// Scroll to the widget named `label` and click it.
pub(super) fn scroll_and_click(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run();
    h.get_by_label(label).click();
    h.run();
}

/// [`assert_reachable`] for one name of one role and copy.
pub(super) fn assert_reachable_as<S>(h: &mut Harness<'_, S>, who: &str, room: egui::Rect, role: Role, copy: Which, label: &str) {
    reach(h, who, room, label, Some(role), copy);
}

fn reach<S>(h: &mut Harness<'_, S>, who: &str, room: egui::Rect, label: &str, role: Option<Role>, copy: Which) {
    let screen = h.ctx.content_rect();
    let room = room.intersect(screen).expand(1.0);
    let ids = candidates(h, label, role, copy, room);
    assert!(!ids.is_empty(), "{who}: no widget labelled {label:?} (#6191 rule)");
    for id in &ids {
        // Scroll to it the way the wheel or the keyboard focus moves a body.
        if let Some(n) = h.query_all_by_label_contains(label).find(|n| n.accesskit_node().locate().0 == *id) {
            n.scroll_to_me();
        }
        h.run_steps(3);
        if seen_whole(h, *id, label, room) {
            return;
        }
    }
    let rects: Vec<egui::Rect> = h.query_all_by_label_contains(label).filter(|n| ids.contains(&n.accesskit_node().locate().0)).map(|n| n.rect()).collect();
    panic!("{who}: {label:?} {rects:?} is not reachable whole in {room:?} at {:?}, even after a scroll (#6191 rule)", screen.size());
}

/// The AccessKit ids of the copies of `label` (exact name first, else
/// each name that holds it), of `role` when given, in tree order; the
/// copies in the room's columns when there are any (a page's Close, not
/// the Close of a window beside it).
fn candidates<S>(h: &Harness<'_, S>, label: &str, role: Option<Role>, copy: Which, room: egui::Rect) -> Vec<NodeId> {
    let fits = |r: Role| role.is_none_or(|want| want == r);
    let mut found: Vec<(NodeId, f32, f32)> =
        h.query_all_by_label(label).filter(|n| fits(n.accesskit_node().role())).map(|n| (n.accesskit_node().locate().0, n.rect().center().x, n.rect().top())).collect();
    if found.is_empty() {
        found = h
            .query_all_by_label_contains(label)
            .filter(|n| fits(n.accesskit_node().role()))
            .map(|n| (n.accesskit_node().locate().0, n.rect().center().x, n.rect().top()))
            .collect();
    }
    if found.iter().any(|(_, x, _)| room.x_range().contains(*x)) {
        found.retain(|(_, x, _)| room.x_range().contains(*x));
    }
    if let Which::Lowest = copy {
        found.sort_by(|a, b| b.2.total_cmp(&a.2));
        found.truncate(1);
    }
    found.into_iter().map(|(id, _, _)| id).collect()
}

/// The copy `id` stands whole in `room`, and egui's clip leaves it whole:
/// its interact rect (its rect cut by the clip rect of its scroll area,
/// footer band or window) holds its rect.
fn seen_whole<S>(h: &Harness<'_, S>, id: NodeId, label: &str, room: egui::Rect) -> bool {
    let Some(r) = h.query_all_by_label_contains(label).find(|n| n.accesskit_node().locate().0 == id).map(|n| n.rect()) else {
        return false;
    };
    if !r.is_positive() || !room.contains_rect(r) {
        return false;
    }
    let clip = h.ctx.viewport(|v| {
        let find = |w: &egui::WidgetRects| w.layers().flat_map(|(_, ws)| ws.iter()).find(|w| w.id.accesskit_id() == id).map(|w| w.interact_rect);
        // egui swaps the passes at the end of a frame: `prev_pass` is the frame just drawn.
        find(&v.prev_pass.widgets)
    });
    // A node with no widget rect of the frame just drawn is not shown: it fails.
    clip.is_some_and(|ir| ir.expand(1.0).contains_rect(r))
}

/// The rule itself: a button deep in a scrolled body is reachable (the
/// user scrolls to it), and so the helper passes it.
#[test]
fn a_button_below_the_fold_of_a_scrolled_body_is_reachable() {
    let mut h = Harness::builder().with_size(MIN_WINDOW).build_ui(|ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for i in 0..120 {
                ui.label(format!("row {i}"));
            }
            let _ = ui.button("Deep apply");
        });
    });
    h.run_steps(2);
    let screen = h.ctx.content_rect();
    let before = h.get_by_label("Deep apply").rect();
    assert!(before.top() > screen.bottom(), "the test body overflows: {before:?}");
    assert_reachable(&mut h, "scrolled body", screen, &["Deep apply"]);
}

/// The rule itself: a primary action drawn below the window, outside any
/// scroll area, can never be reached, and the helper fails it.
#[test]
#[should_panic(expected = "#6191 rule")]
fn a_button_below_the_window_with_no_scroll_fails_the_rule() {
    let mut h = Harness::builder().with_size(MIN_WINDOW).build_ui(|ui| {
        let at = egui::Rect::from_min_size(egui::pos2(20.0, MIN_WINDOW.y + 40.0), egui::vec2(80.0, 24.0));
        let _ = ui.put(at, egui::Button::new("Lost apply"));
    });
    h.run_steps(2);
    let screen = h.ctx.content_rect();
    assert_reachable(&mut h, "clipped footer", screen, &["Lost apply"]);
}

/// The rule itself: a primary action on the screen but cut by a clip rect
/// (as a footer band or a short scroll area cuts a body) is not reachable
/// when no scroll can bring it whole into view, and the helper fails it.
/// The button's rect is whole on the screen, so only the clip check can
/// fail it: the geometry check alone would pass it.
#[test]
#[should_panic(expected = "#6191 rule")]
fn a_button_on_the_screen_but_clipped_fails_the_rule() {
    let mut h = Harness::builder().with_size(MIN_WINDOW).build_ui(|ui| {
        ui.set_clip_rect(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(MIN_WINDOW.x, 100.0)));
        let at = egui::Rect::from_min_size(egui::pos2(20.0, 300.0), egui::vec2(80.0, 24.0));
        let _ = ui.put(at, egui::Button::new("Clipped apply"));
    });
    h.run_steps(2);
    let screen = h.ctx.content_rect();
    let button = h.get_by_label("Clipped apply").rect();
    assert!(screen.contains_rect(button), "the test button is on the screen");
    assert!(button.top() > 100.0, "the test button lies under the 100 px clip");
    assert_reachable(&mut h, "clipped body", screen, &["Clipped apply"]);
}
