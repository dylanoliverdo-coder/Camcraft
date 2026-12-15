//! #5354: the lens of the visible view in the ground's target, and the
//! frame's one lens decision that the 3D pass, the viewport pane's crop and
//! the pick all follow (the review's probe: a ground wider than the device
//! limit, and the resize frame).
//! Gate map: covers ui::egui_app::view_lens.
//! Provenance: our own tests of our own projection math; no HSMWorks
//! material involved.

use super::*;
use crate::egui_app::view_pass::{limit_extent, target_extent};
use crate::state::State;
use crate::viewport::Camera;

const GROUND: Span = ([0.0, 60.0], [1280.0, 700.0]);
const VIEW: Span = ([230.0, 92.0], [990.0, 692.0]);

fn screen(mvp: &[[f32; 4]; 4], r: Span, q: [f64; 3]) -> [f32; 2] {
    let uv = crate::interact::project_uv(mvp, q).expect("in front of the eye");
    [r.0[0] + uv[0] * (r.1[0] - r.0[0]), r.0[1] + uv[1] * (r.1[1] - r.0[1])]
}

/// Where `q` shows on the screen: drawn into the whole target by `f`, the
/// pane then shows the `crop` of the target in its rect `pane`.
fn shown_at(f: &Frame, crop: egui::Rect, pane: Span, q: [f64; 3]) -> [f32; 2] {
    let t = crate::interact::project_uv(&f.mvp, q).expect("in front of the eye");
    let s = [(t[0] - crop.min.x) / crop.width(), (t[1] - crop.min.y) / crop.height()];
    [pane.0[0] + s[0] * (pane.1[0] - pane.0[0]), pane.0[1] + s[1] * (pane.1[1] - pane.0[1])]
}

/// The distance from `q` to the ray `(o, d)`.
fn off_ray((o, d): ([f64; 3], [f64; 3]), q: [f64; 3]) -> f64 {
    let v = [q[0] - o[0], q[1] - o[1], q[2] - o[2]];
    let c = [v[1] * d[2] - v[2] * d[1], v[2] * d[0] - v[0] * d[2], v[0] * d[1] - v[1] * d[0]];
    let n = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    n(c) / n(d).max(1e-12)
}

const POINTS: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [10.0, -5.0, 3.0], [-12.0, 8.0, -4.0], [18.0, 9.0, 0.0]];

fn cam() -> Camera {
    Camera::frame([0.0, 0.0, 0.0], 40.0).toward([0.5, -0.6, 0.62])
}

/// #5354: a point of the model lands on the same screen point through
/// the ground's target as through the view alone, so the visible view
/// shows and picks what it showed before; points beyond the view land
/// under the cards, on the same widened frustum.
#[test]
fn the_lens_keeps_the_visible_view_where_it_was() {
    let cam = cam();
    let aspect = f64::from((VIEW.1[0] - VIEW.0[0]) / (VIEW.1[1] - VIEW.0[1]));
    let alone = cam.mvp(aspect);
    let l = lens(VIEW, GROUND).expect("the view is inside the ground");
    let wide = apply(&alone, l);
    for q in [[0.0, 0.0, 0.0], [10.0, -5.0, 3.0], [-12.0, 8.0, -4.0], [60.0, 0.0, 0.0]] {
        let a = screen(&alone, VIEW, q);
        let b = screen(&wide, GROUND, q);
        assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{q:?}: {a:?} vs {b:?}");
    }
    // Depth and w are the lens's own business no more: untouched.
    for (c, w) in alone.iter().zip(wide.iter()) {
        assert_eq!((c[2], c[3]), (w[2], w[3]));
    }
}

/// The lens is taken only for a target made for the ground; a target made
/// for the view alone (a capture tool, the first frames) keeps the plain
/// projection of the whole target and the whole texture in the pane.
#[test]
fn the_frame_takes_the_lens_only_for_a_ground_target() {
    let cam = Camera::frame([0.0, 0.0, 0.0], 40.0);
    let cut = decide(VIEW, GROUND, (2560, 1280));
    assert!(cut.has_lens());
    let f = frame(&cam, cut, (2560, 1280));
    assert_eq!((f.view, f.origin), ((1520, 1200), (460, 64)));
    assert_eq!(f.mvp, apply(&cam.mvp(f64::from(760.0_f32 / 600.0)), lens(VIEW, GROUND).expect("lens")));
    let cut = decide(VIEW, GROUND, (1520, 1200));
    assert!(!cut.has_lens());
    let alone = frame(&cam, cut, (1520, 1200));
    assert_eq!((alone.view, alone.origin), ((1520, 1200), (0, 0)));
    assert_eq!(alone.mvp, cam.mvp(1520.0 / 1200.0));
    assert_eq!(uv(cut), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)));
    assert_eq!(target_points(VIEW, GROUND, [760.0, 600.0]), [1280.0, 640.0]);
    assert_eq!(target_points(([0.0; 2], [0.0; 2]), GROUND, [760.0, 600.0]), [760.0, 600.0]);
}

/// The review's probe (#5354): a ground of 2560 x 1280 px on a device whose
/// longest texture side is 2048. The target keeps the ground's aspect, the
/// frame takes the lens ONE time, and the 3D frame, the pane's crop and
/// the pick agree: a model point is seen where a click picks it. (Before:
/// a plain frame of 2048 x 1280 under the lens crop [0.18..0.77] x
/// [0.05..1.0], the picture shifted and a pick hit another place.)
#[test]
fn a_ground_wider_than_the_device_limit_keeps_frame_crop_and_pick_together() {
    let mut state = State::new();
    state.cam = cam();
    state.viewport_rect = VIEW;
    state.ground_rect = GROUND;
    let points = target_points(VIEW, GROUND, [760.0, 600.0]);
    let want = target_extent(points, 2.0);
    assert_eq!(want, (2560, 1280), "the ground at 2 px per point");
    let extent = limit_extent(want, 2048);
    assert_eq!(extent, (2048, 1024), "held to the limit with the aspect kept");
    settle(&mut state, extent);
    assert!(state.view_cut.has_lens(), "the clamped ground target keeps the lens");
    let (f, crop) = (frame_of(&state, extent), crop_of(&state));
    for q in POINTS {
        let seen = shown_at(&f, crop, VIEW, q);
        let ray = crate::interact::ray_at(&state, seen).expect("a ray through the view");
        assert!(off_ray(ray, q) < 1e-3, "{q:?} is seen at {seen:?}, a click there misses it by {}", off_ray(ray, q));
        let pick = screen(&state.cam.mvp(760.0 / 600.0), VIEW, q);
        assert!((seen[0] - pick[0]).abs() < 0.05 && (seen[1] - pick[1]).abs() < 0.05, "{q:?}: seen {seen:?}, picked {pick:?}");
    }
}

/// The resize frame (#5354 review): the target was sized from last frame's
/// layout, and this frame lays the panes out anew. The 3D frame and the
/// pane's crop both follow the one decision made for the target as sized,
/// so the pane shows an undistorted view-alone picture: never the plain
/// frame under the lens crop (a jump) for that frame.
#[test]
fn the_resize_frame_shows_the_part_it_drew() {
    let mut state = State::new();
    state.cam = cam();
    state.viewport_rect = VIEW;
    state.ground_rect = GROUND;
    let extent = target_extent(target_points(VIEW, GROUND, [760.0, 600.0]), 1.0);
    settle(&mut state, extent);
    assert!(state.view_cut.has_lens());
    // This frame's layout: the window grew taller; the target is still
    // last frame's (its aspect no longer the new ground's).
    let (view2, ground2): (Span, Span) = (([230.0, 92.0], [990.0, 892.0]), ([0.0, 60.0], [1280.0, 900.0]));
    state.viewport_rect = view2;
    state.ground_rect = ground2;
    let (f, crop) = (frame_of(&state, extent), crop_of(&state));
    // The drawn view's own projection, shown in the pane's new rect.
    let drawn = state.cam.mvp(760.0 / 600.0);
    for q in POINTS {
        let seen = shown_at(&f, crop, view2, q);
        let want = screen(&drawn, view2, q);
        assert!((seen[0] - want[0]).abs() < 0.05 && (seen[1] - want[1]).abs() < 0.05, "{q:?}: {seen:?} vs {want:?}");
    }
}

/// A view that fills the ground needs no lens: identity scale, no shift.
#[test]
fn a_view_that_fills_the_ground_is_its_own_lens() {
    let l = lens(GROUND, GROUND).expect("laid out");
    for (got, want) in [(l.sx, 1.0), (l.sy, 1.0), (l.tx, 0.0), (l.ty, 0.0)] {
        assert!((got - want).abs() < 1e-6, "{l:?}");
    }
    let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    assert_eq!(uv(decide(GROUND, GROUND, (1280, 640))), full);
}

/// A rect that is not laid out, not finite, or not inside the ground
/// gives no lens: the caller draws as before, never a NaN matrix.
#[test]
fn no_lens_for_a_degenerate_or_stale_rect() {
    let zero: Span = ([0.0, 0.0], [0.0, 0.0]);
    assert_eq!(lens(zero, GROUND), None);
    assert_eq!(lens(VIEW, zero), None);
    assert_eq!(lens(([f32::NAN, 0.0], [10.0, 10.0]), GROUND), None);
    assert_eq!(lens(([-50.0, 92.0], [990.0, 692.0]), GROUND), None, "outside the ground");
    assert_eq!(view_px(zero, GROUND, (100, 100)), None);
    assert!(!decide(zero, GROUND, (1280, 640)).has_lens());
    assert_eq!(uv(decide(zero, GROUND, (1280, 640))).max, egui::pos2(1.0, 1.0));
    assert!(!decide(VIEW, GROUND, (0, 0)).has_lens(), "a zero target never takes the lens");
}

/// The view's pixels in the ground's target: in the target, never zero.
#[test]
fn the_view_pixels_sit_inside_the_target() {
    let ((x, y), (w, h)) = view_px(VIEW, GROUND, (2560, 1280)).expect("laid out");
    assert_eq!((x, y, w, h), (460, 64, 1520, 1200));
    let ((x, y), (w, h)) = view_px(VIEW, GROUND, (1, 1)).expect("laid out");
    assert!(x < 1 && y < 1 && w >= 1 && h >= 1);
    let r = uv(decide(VIEW, GROUND, (2560, 1280)));
    assert!((r.min.x - 230.0 / 1280.0).abs() < 1e-6 && (r.max.y - 632.0 / 640.0).abs() < 1e-6, "{r:?}");
}
