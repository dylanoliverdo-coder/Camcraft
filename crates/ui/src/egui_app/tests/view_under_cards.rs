//! #5354: the 3D view is the ground under the workspace cards. The target
//! covers the whole central area, the visible view keeps its own
//! projection (`view_lens`), and the pointer goes to what is on top: a
//! click on a card is the card's, never a pick of the model behind it; a
//! click in the visible view picks as before.
//! Gate map: covers ui::egui_app::view_lens and the viewport's pointer
//! routing under the workspace seam.
//! Provenance: our own layout and pick law tests over our own shell; no
//! HSMWorks material involved.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};

use super::*;
use crate::egui_app::view_lens;

/// A wide slab far from the seed's parts, and an eye close over its top:
/// the slab fills the whole ground, so it lies behind the cards too.
const AT: f64 = 5000.0;
const LO: [f64; 3] = [AT - 500.0, -500.0, -100.0];
const HI: [f64; 3] = [AT + 500.0, 500.0, 0.0];

fn slab_harness() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        let mesh = cube(Point3::new(LO[0], LO[1], LO[2]), Point3::new(HI[0], HI[1], HI[2]));
        st.history.execute(&st.world, ImportModel::from_mesh("slab", mesh));
    }
    h.run();
    h.state_mut().state.cam = crate::viewport::Camera::frame([AT, 0.0, 0.0], 20.0).toward([0.0, -0.2, 1.0]);
    h.run_steps(2);
    h
}

/// Does the ray hit the slab (the slab test, both ways along the ray)?
fn hits_slab((o, d): ([f64; 3], [f64; 3])) -> bool {
    let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1e-12 {
            if o[i] < LO[i] || o[i] > HI[i] {
                return false;
            }
            continue;
        }
        let (a, b) = ((LO[i] - o[i]) / d[i], (HI[i] - o[i]) / d[i]);
        t0 = t0.max(a.min(b));
        t1 = t1.min(a.max(b));
    }
    t0 <= t1
}

fn slab_selected(h: &Harness<'static, ShellUi>) -> bool {
    let st = &h.state().state;
    model::find_by_name(&st.world, "slab").is_some_and(|e| st.selection.is_selected(&st.world, &e))
}

/// A point in the Properties card's body, low in it, as the live layout
/// lays it out.
fn card_point(h: &Harness<'static, ShellUi>) -> egui::Pos2 {
    let body = h.state().dock.body_of(&Tab::Properties).expect("Properties is laid out");
    egui::pos2(body.center().x, body.max.y - 12.0)
}

/// The ground holds every card and the visible view; the 3D target is made
/// for the ground, and the view's own image shows its part of it.
#[test]
fn the_view_is_the_ground_under_the_cards() {
    let mut h = shell_harness();
    h.run_steps(3);
    let sh = h.state();
    let (g0, g1) = sh.state.ground_rect;
    let ground = egui::Rect::from_min_max(egui::pos2(g0[0], g0[1]), egui::pos2(g1[0], g1[1]));
    let cards = sh.dock.rects();
    assert_eq!(cards.len(), 3, "Browser, Viewport and Properties");
    for c in &cards {
        assert!(ground.expand(0.5).contains_rect(c.card), "{:?} {:?} is not on the ground {ground:?}", c.tab, c.card);
    }
    let (v0, v1) = sh.state.viewport_rect;
    let view = egui::Rect::from_min_max(egui::pos2(v0[0], v0[1]), egui::pos2(v1[0], v1[1]));
    assert!(ground.expand(0.5).contains_rect(view), "the view {view:?} lies in the ground {ground:?}");
    assert!(view.width() + 200.0 < ground.width(), "the side cards stand on the ground beside the view");
    assert!(view_lens::lens(sh.state.viewport_rect, sh.state.ground_rect).is_some(), "the view has its lens");
    let points = view_lens::target_points(sh.state.viewport_rect, sh.state.ground_rect, sh.viewport_points);
    assert_eq!(points, [ground.width(), ground.height()], "the target is made for the ground");
    let extent = super::super::view_pass::target_extent(points, 1.0);
    let cut = view_lens::decide(sh.state.viewport_rect, sh.state.ground_rect, extent);
    assert!(cut.has_lens(), "the target made for the ground takes the lens");
    let uv = view_lens::uv(cut);
    // The side cards cut the view's part at the left and right; at the top
    // the view starts where the ground does (#5232: no panel margin above
    // the cards, and the view has no tab bar).
    assert!(uv.min.x > 0.0 && uv.max.x < 1.0 && uv.min.y >= 0.0 && uv.max.y <= 1.0, "the view's part: {uv:?}");
}

/// The slab is behind the Properties card (the widened frustum's ray
/// through the card point hits it), yet a click there is the card's: no
/// pick, no selection.
#[test]
fn a_click_on_a_card_never_picks_the_model_behind_it() {
    let mut h = slab_harness();
    let p = card_point(&h);
    assert!(!interact::inside_viewport(&h.state().state, [p.x, p.y]), "the card point is outside the view");
    let ray = interact::ray_at(&h.state().state, [p.x, p.y]).expect("a ray through the ground");
    assert!(hits_slab(ray), "the slab lies behind the card at {p:?}");
    click_viewport(&mut h, p);
    assert!(!slab_selected(&h), "a click on the card picked the model behind it");
    assert_ne!(h.state().state.status, "selected slab");
}

/// The control: a click in the visible view still picks the slab there.
#[test]
fn a_click_in_the_visible_view_picks_as_before() {
    let mut h = slab_harness();
    let c = vp_center(h.state());
    click_viewport(&mut h, c);
    assert_eq!(h.state().state.status, "selected slab", "the centre ray hits the slab");
    assert!(slab_selected(&h), "the click in the view selects the slab");
}

/// The shell harness with its 3D target cleared to the theme's viewport
/// ground (the token the 3D pass clears to), so a pixel of the ground
/// compares with that token, not with a colour literal.
fn ground_harness() -> (Harness<'static, ShellUi>, egui::Color32) {
    let ground = theme::current().viewport;
    let mut h = shell_harness();
    let img = ColorImage::new([8, 8], vec![ground; 64]);
    let tex = h.ctx.load_texture("egui-viewport", img, TextureOptions::NEAREST);
    h.state_mut().viewport_tex = Some(tex);
    (h, ground)
}

/// The colour of one pixel of a rendered frame (1 pt = 1 px here).
fn px(img: &egui::ColorImage, x: f32, y: f32) -> egui::Color32 {
    img.pixels[(y as usize) * img.width() + x as usize]
}

/// #5354 (mockup check): the 6 pt gap between a card and the view, and the
/// viewport's own margin beside it, show the ground and nothing else at
/// rest: no separator bar, no card-coloured strip, no edge line. The
/// harness ground is one flat colour, the theme's viewport token: the
/// margin equals it, and the gap is it or darker (the side card's soft
/// shadow), never lighter.
#[test]
fn the_separator_draws_nothing_in_the_gap_at_rest() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let _g = snapshot_guard();
    let (mut h, ground) = ground_harness();
    h.run_steps(4);
    let cards = h.state().dock.rects();
    let card = |t: Tab| cards.iter().find(|c| c.tab == t).expect("pane").clone();
    let (left, view) = (card(Tab::Browser), card(Tab::Viewport));
    let gap = view.card.min.x - left.card.max.x;
    assert!((gap - super::super::workspace::CARD_GAP).abs() < 1.0, "the gap is the card gap: {gap}");
    let img = h.render().expect("render");
    let img = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    let y = view.body.center().y;
    // From the left card's edge to the view: the gap. #5229: the view is
    // no card, so no margin of its own follows the gap.
    let (from, to) = (left.card.max.x + 1.0, view.card.min.x - 1.0);
    assert!(to - from >= gap - 3.0, "the span is the gap: {from}..{to}");
    let mut x = from;
    while x < to {
        let c = px(&img, x.floor(), y.floor());
        // The gap: the card's soft shadow may darken it, a separator bar
        // would lighten it.
        let dark = c.r() <= ground.r() && c.g() <= ground.g() && c.b() <= ground.b();
        assert!(dark, "pixel x={x} y={y} is lighter than the ground: {c:?}");
        x += 1.0;
    }
}

/// The separator is still the resize hit area, and it draws while the
/// pointer is over it, so a resize stays visible.
#[test]
fn the_separator_draws_on_hover() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let _g = snapshot_guard();
    let (mut h, ground) = ground_harness();
    h.run_steps(4);
    let cards = h.state().dock.rects();
    let left = cards.iter().find(|c| c.tab == Tab::Browser).expect("Browser").card;
    let y = left.center().y;
    let at = egui::pos2(left.max.x + super::super::workspace::CARD_GAP / 2.0, y);
    h.hover_at(at);
    h.run_steps(3);
    let img = h.render().expect("render");
    let img = egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    );
    assert_ne!(px(&img, at.x.floor(), at.y.floor()), ground, "the hovered separator draws");
}

/// #5229: the view is no card. It is the ground's room that the docked
/// cards leave: right of the Browser card and its gap, left of the
/// Properties card and its gap, the full height of the cards; a floating
/// card floats over it and takes none of it.
#[test]
fn the_view_takes_the_room_the_docked_cards_leave() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    let d = &h.state().dock;
    let (b, p, v) = (
        d.rect_of(&Tab::Browser).expect("Browser"),
        d.rect_of(&Tab::Properties).expect("Properties"),
        d.rect_of(&Tab::Viewport).expect("the view"),
    );
    let gap = super::super::workspace::CARD_GAP;
    assert!((v.left() - (b.right() + gap)).abs() < 1.0, "the view starts a gap right of Browser: {v:?} {b:?}");
    assert!((v.right() - (p.left() - gap)).abs() < 1.0, "the view ends a gap left of Properties: {v:?} {p:?}");
    assert!((v.top() - b.top()).abs() < 1.0 && (v.bottom() - b.bottom()).abs() < 1.0, "the cards' height: {v:?} {b:?}");
    let ([x0, y0], [x1, y1]) = h.state().state.viewport_rect;
    assert!(v.expand(1.0).contains(egui::pos2(x0, y0)) && v.expand(1.0).contains(egui::pos2(x1, y1)), "the 3D view draws in the room");
    let at = egui::Rect::from_min_size(v.center(), egui::vec2(300.0, 200.0));
    h.state_mut().dock.float(Tab::DebugInfo, Some(at));
    h.run_steps(3);
    let after = h.state().dock.rect_of(&Tab::Viewport).expect("the view");
    assert_eq!(after, v, "a floating card takes no room from the view");
}
