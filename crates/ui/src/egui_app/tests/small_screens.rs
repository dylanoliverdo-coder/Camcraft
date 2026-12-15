//! UX review 4 Dec 2026 on the panel host (#5229), findings 1 and 2: at the
//! laptop sizes 1366 x 768 and 1024 x 640 every control of the Properties
//! card can be scrolled into the card's visible body (never under its
//! fixed action band or its edge), a page that overflows shows its scroll
//! bar, and the view's Display strip stays on screen with both cards open.
//! Gate map: covers ui::egui_app::workspace (the card body), ui::egui_app::op_page,
//! ui::egui_app::pages and ui::egui_app::viewport_bar.
//! Provenance: our own layout tests over our own shell; no HSMWorks
//! material involved.

use egui::accesskit::{NodeId, Role};
use egui_kittest::kittest::NodeT;

use super::*;
use crate::egui_app::viewport_bar;

type H = Harness<'static, ShellUi>;

const SIZES: [(f32, f32); 2] = [(1366.0, 768.0), (1024.0, 640.0)];

fn window(w: f32, h: f32) -> H {
    let mut h = Harness::builder()
        .with_size(Vec2::new(w, h))
        .with_pixels_per_point(1.0)
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    h
}

/// The four pages of the review: Stock, the seed's Contour, a new Drill
/// and the Origin (WCS) page.
#[derive(Clone, Copy, Debug)]
enum Page {
    Stock,
    Contour,
    Drill,
    Origin,
}

fn open(h: &mut H, page: Page) {
    let st = &mut h.state_mut().state;
    let target = match page {
        Page::Stock => UiTarget::Stock,
        Page::Origin => UiTarget::Wcs,
        Page::Contour => UiTarget::Operation("Contour1".into()),
        Page::Drill => {
            rack(st, &["DR-0400"]);
            let index = camcraft_app::operation::ALL_LABELS.iter().position(|s| *s == "Drill").expect("the Drill kind");
            st.pending.push_back(CommandKind::CreateOperation {
                name: "Drill1".into(),
                tool: "DR-0400".into(),
                src: camcraft_app::operation::SrcRef::Stock,
                params: crate::operations::quick_params(index),
            });
            st.drain_actions();
            UiTarget::Operation("Drill1".into())
        }
    };
    crate::actions::target(st, target);
    h.run_steps(4);
}

const CONTROLS: [Role; 10] = [
    Role::Button,
    Role::DefaultButton,
    Role::CheckBox,
    Role::RadioButton,
    Role::TextInput,
    Role::SpinButton,
    Role::ComboBox,
    Role::Slider,
    Role::Link,
    Role::Tab,
];

/// The Properties card and its body, as the last frame laid them out.
fn card(h: &H) -> (egui::Rect, egui::Rect) {
    let ws = &h.state().dock;
    (ws.rect_of(&Tab::Properties).expect("Properties is laid out"), ws.body_of(&Tab::Properties).expect("its body"))
}

/// Each control of the card's body: its id, role, name and rect.
fn controls(h: &H) -> Vec<(NodeId, Role, String, egui::Rect)> {
    let (card, body) = card(h);
    h.query_all_by(|n| CONTROLS.contains(&n.role()))
        .map(|n| {
            let a = n.accesskit_node();
            (a.locate().0, a.role(), a.label().unwrap_or_default(), n.rect())
        })
        .filter(|(.., r)| r.is_positive() && card.x_range().contains(r.center().x) && r.top() >= body.top() - 0.5)
        // A control drawn whole outside the card (the status strip under
        // it) is not the card's: the card's own rows out of view are cut.
        .filter(|(id, .., r)| card.expand(0.5).contains_rect(*r) || widget(h, *id).is_none_or(|(r, seen)| !whole(r, seen)))
        .collect()
}

/// The widget of `id` in the last pass: its rect and the part of it that
/// its clip leaves visible.
fn widget(h: &H, id: NodeId) -> Option<(egui::Rect, egui::Rect)> {
    h.ctx.viewport(|v| {
        v.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, ws)| ws.iter())
            .find(|w| w.id.accesskit_id() == id)
            .map(|w| (w.rect, w.interact_rect))
    })
}

fn whole(rect: egui::Rect, seen: egui::Rect) -> bool {
    seen.expand(0.5).contains_rect(rect)
}

/// A vertical scroll bar of the card's page that takes its own room (a
/// solid bar, drawn whenever it shows): its node stands in the card, and
/// no visible part of a control lies under it (a floating bar lies over
/// the content's right edge).
fn visible_bar(h: &H, all: &[(NodeId, Role, String, egui::Rect)]) -> Option<egui::Rect> {
    let (card, body) = card(h);
    let seen: Vec<egui::Rect> = all.iter().filter_map(|(id, ..)| widget(h, *id)).map(|(_, s)| s).filter(|s| s.is_positive()).collect();
    h.query_all_by(|n| n.role() == Role::ScrollBar)
        .map(|n| n.rect())
        .filter(|r| r.height() > r.width() && card.expand(0.5).contains_rect(*r) && r.top() >= body.top() - 0.5)
        .find(|bar| seen.iter().all(|s| s.right() <= bar.left() + 0.5 || !s.y_range().intersects(bar.y_range())))
}

/// Finding 1: at both laptop sizes, each control of the Stock, Contour,
/// Drill and Origin pages, scrolled to, stands whole in the card's visible
/// body; and a page that does not fit shows its scroll bar.
#[test]
fn every_properties_control_scrolls_into_the_visible_card_body() {
    let _g = snapshot_guard();
    for (w, ht) in SIZES {
        for page in [Page::Stock, Page::Contour, Page::Drill, Page::Origin] {
            let mut h = window(w, ht);
            open(&mut h, page);
            let all = controls(&h);
            assert!(all.len() > 3, "{page:?} at {w}x{ht}: the card shows its controls: {all:?}");
            let clipped = all.iter().find(|(id, ..)| widget(&h, *id).is_some_and(|(r, seen)| !whole(r, seen)));
            if let Some((_, role, name, r)) = clipped {
                let bars: Vec<egui::Rect> = h.query_all_by(|n| n.role() == Role::ScrollBar).map(|n| n.rect()).collect();
                assert!(
                    visible_bar(&h, &all).is_some(),
                    "{page:?} at {w}x{ht}: the page does not fit ({role:?} {name:?} at {r:?} is cut) and shows no scroll bar; card {:?}, scroll bar nodes {bars:?}",
                    card(&h)
                );
            }
            for (id, role, name, _) in &all {
                let Some(node) = h.query_by(|n| n.locate().0 == *id) else { continue };
                node.scroll_to_me();
                h.run_steps(3);
                let (_, body) = card(&h);
                let Some((rect, seen)) = widget(&h, *id) else { continue };
                assert!(
                    whole(rect, seen) && body.expand(0.5).contains_rect(rect),
                    "{page:?} at {w}x{ht}: {role:?} {name:?} at {rect:?} is not whole in the visible body {body:?} (visible part {seen:?}; scroll bars {:?})",
                    h.query_all_by(|n| n.role() == Role::ScrollBar).map(|n| n.rect()).collect::<Vec<_>>()
                );
            }
        }
    }
}

/// Finding 2: at 1024 x 640 with both cards open, the Display pill stands
/// in the view with each of its buttons (main's #5497 pill: the five view
/// buttons, or the Display button alone when the view is compact).
#[test]
fn the_display_strip_stays_in_a_narrow_view() {
    let _g = snapshot_guard();
    let h = window(1024.0, 640.0);
    let sh = h.state();
    assert!(sh.dock.is_shown(&Tab::Browser) && sh.dock.is_shown(&Tab::Properties), "both cards are open");
    let (v0, v1) = sh.state.viewport_rect;
    let view = egui::Rect::from_min_max(egui::pos2(v0[0], v0[1]), egui::pos2(v1[0], v1[1]));
    let pill = h
        .query_by_label(viewport_bar::PILL_LABEL)
        .unwrap_or_else(|| panic!("no Display strip in the {:.0} pt wide view {view:?}", view.width()))
        .rect();
    assert!(view.expand(0.5).contains_rect(pill), "the strip {pill:?} stands in the view {view:?}");
    let all = crate::egui_app::viewport_toolbar::default_bar();
    let shown: &[_] = if viewport_bar::is_compact(view) { &all[..1] } else { &all };
    for &kind in shown {
        let label = viewport_bar::label(kind);
        let b = h
            .query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some(label))
            .map(|n| n.rect())
            .find(|r| pill.expand(0.5).contains_rect(*r));
        assert!(b.is_some(), "the strip holds {label:?}");
    }
}
