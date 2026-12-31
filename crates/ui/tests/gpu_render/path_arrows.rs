//! #2261: a path's direction arrow is a filled triangle of a fixed size
//! in pixels, pointing along its move. On a real device frame: the arrow
//! fills a solid head (wide at the base, narrow at the tip, in the
//! direction of travel), and its size does not follow the zoom. Same
//! device, lock and skip policy as the rest of `gpu_render`.
//! Provenance: our own tests, specced from the issue's "Done means".

use super::{GPU_TEST_LOCK, SIDE, shared_device};
use camcraft_ui::state::DisplayMode;
use camcraft_ui::viewport::{Camera, ProjectionMode, View3D};
use egui_wgpu::wgpu;

const RED: [f32; 3] = [1.0, 0.0, 0.0];

/// One arrow at the origin pointing +X: the anchor, then a point behind it.
const ARROW: [[f32; 6]; 2] = [[0.0, 0.0, 0.0, RED[0], RED[1], RED[2]], [-1.0, 0.0, 0.0, RED[0], RED[1], RED[2]]];

/// Straight down, orthographic, `dist` from the target: the screen is XY.
fn top(dist: f64) -> Camera {
    Camera {
        target: [0.0, 0.0, 0.0],
        yaw: 0.0,
        pitch: std::f64::consts::FRAC_PI_2 - 1e-3,
        dist,
        projection: ProjectionMode::Orthographic,
        ..Camera::default()
    }
}

/// One SIDE x SIDE frame with `arrows` and no lines; `None` without a device.
fn frame(arrows: &[[f32; 6]], cam: &Camera, px: f32) -> Option<Vec<u8>> {
    frame_with(arrows, &[], cam, px)
}

/// [`frame`] with warning `marks` too. `None` only without a device: a
/// readback that fails on a device fails the test (review finding 4).
fn frame_with(arrows: &[[f32; 6]], marks: &[[f32; 6]], cam: &Camera, px: f32) -> Option<Vec<u8>> {
    let _gpu_guard = GPU_TEST_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((device, queue)) = shared_device() else {
        eprintln!("gpu_render path_arrows: no adapter - SKIP");
        return None;
    };
    let mut view = View3D::new(&device, super::FORMAT, SIDE, SIDE);
    view.set_line_px(px);
    view.set_arrows(&device, &queue, arrows);
    view.set_marks(&device, &queue, marks);
    assert_eq!(view.arrow_count() as usize, arrows.len() / 2, "one instance per arrow");
    assert_eq!(view.mark_segments() as usize, marks.len() / 2, "one instance per mark segment");
    let mvp = cam.mvp(1.0);
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("path-arrows") });
    view.render(&queue, &mut enc, &mvp, cam.eye_f32(), DisplayMode::ShadedEdges);
    queue.submit([enc.finish()]);
    let (rgba, w, h) = view.snapshot_rgba(&device, &queue).expect("gpu_render path_arrows: the readback failed on a device");
    assert_eq!((w, h), (SIDE, SIDE));
    Some(rgba)
}

fn is_red(img: &[u8], x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= SIDE as i32 || y >= SIDE as i32 {
        return false;
    }
    let i = ((y as u32 * SIDE + x as u32) * 4) as usize;
    let (r, g, b) = (i32::from(img[i]), i32::from(img[i + 1]), i32::from(img[i + 2]));
    r > g + 100 && r > b + 100
}

fn is_green(img: &[u8], x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= SIDE as i32 || y >= SIDE as i32 {
        return false;
    }
    let i = ((y as u32 * SIDE + x as u32) * 4) as usize;
    let (r, g, b) = (i32::from(img[i]), i32::from(img[i + 1]), i32::from(img[i + 2]));
    g > r + 100 && g > b + 100
}

/// The red pixels as (x, y).
fn red(img: &[u8]) -> Vec<(i32, i32)> {
    (0..SIDE as i32).flat_map(|y| (0..SIDE as i32).map(move |x| (x, y))).filter(|(x, y)| is_red(img, *x, *y)).collect()
}

/// Where `p` lands in the frame, in pixels (the mvp is column-major).
fn pixel(cam: &Camera, p: [f32; 3]) -> [f32; 2] {
    let m = cam.mvp(1.0);
    let c: [f32; 4] = std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r]);
    let s = SIDE as f32;
    [(c[0] / c[3] * 0.5 + 0.5) * s, (0.5 - c[1] / c[3] * 0.5) * s]
}

#[test]
fn an_arrow_is_a_filled_head_pointing_along_its_move() {
    // A 4 px line: the arrow is 14 half widths, 28 px long, 22 px wide.
    let cam = top(80.0);
    let Some(img) = frame(&ARROW, &cam, 4.0) else { return };
    let px = red(&img);
    // A filled 28 x 22 px triangle covers about 300 px; line strokes
    // of the same outline cover under a third of that.
    assert!((220..=400).contains(&px.len()), "a filled head: {} px", px.len());
    // Measure along the move as the screen shows it: from the anchor,
    // toward the direction of travel (+X), and across it.
    let (a, behind) = (pixel(&cam, [0.0, 0.0, 0.0]), pixel(&cam, [-1.0, 0.0, 0.0]));
    let (dx, dy) = (a[0] - behind[0], a[1] - behind[1]);
    let l = dx.hypot(dy);
    let (d, n) = ([dx / l, dy / l], [-dy / l, dx / l]);
    let local: Vec<(i32, i32)> = px
        .iter()
        .map(|&(x, y)| {
            let (u, v) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
            ((u * d[0] + v * d[1]).round() as i32, (u * n[0] + v * n[1]).round() as i32)
        })
        .collect();
    let (lo, hi) = (local.iter().map(|p| p.0).min().unwrap_or(0), local.iter().map(|p| p.0).max().unwrap_or(0));
    assert!((24..=32).contains(&(hi - lo)), "28 px long along the move: {}", hi - lo);
    assert!(lo.abs().abs_diff(hi.abs()) <= 3, "centred on the anchor: {lo}..{hi}");
    let width = |at: i32| local.iter().filter(|p| p.0 == at).count();
    // The base is behind the anchor and wide, the tip ahead and narrow:
    // the head points in the direction of travel.
    let (base, tip) = (width(lo + 2), width(hi - 2));
    assert!(base >= 16 && tip <= 6, "wide base {base} px, narrow tip {tip} px");
    // Each row across the move is solid, not two strokes.
    for at in lo + 1..hi {
        let vs: Vec<i32> = local.iter().filter(|p| p.0 == at).map(|p| p.1).collect();
        let (vlo, vhi) = (vs.iter().min().copied().unwrap_or(0), vs.iter().max().copied().unwrap_or(-1));
        assert!(vs.len() as i32 >= vhi - vlo, "row {at} across the move is solid: {vs:?}");
    }
}

#[test]
fn the_arrow_size_does_not_follow_the_zoom() {
    let Some(near) = frame(&ARROW, &top(40.0), 1.5) else { return };
    let Some(far) = frame(&ARROW, &top(400.0), 1.5) else { return };
    let (near, far) = (red(&near).len(), red(&far).len());
    assert!(near > 20, "the default line draws a visible arrow: {near} px");
    assert!(near.abs_diff(far) * 5 <= near, "the same pixels at ten times the distance: {near} vs {far}");
}

/// Review finding 3: a short warned feed has its fallback arrow at its
/// midpoint, where its warning cross is too. The cross draws over the
/// arrow, so at a small screen scale the arrow never covers it.
#[test]
fn a_warning_cross_draws_over_an_arrow_at_the_same_spot() {
    const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
    // A cross of half-arm 6 at the arrow's anchor: at this zoom its X arm
    // runs through the whole arrow body.
    let r = 6.0f32;
    let mut marks = Vec::new();
    for (a, b) in [([-r, 0.0, 0.0], [r, 0.0, 0.0]), ([0.0, -r, 0.0], [0.0, r, 0.0]), ([0.0, 0.0, -r], [0.0, 0.0, r])] {
        marks.push([a[0], a[1], a[2], GREEN[0], GREEN[1], GREEN[2]]);
        marks.push([b[0], b[1], b[2], GREEN[0], GREEN[1], GREEN[2]]);
    }
    let cam = top(80.0);
    let Some(img) = frame_with(&ARROW, &marks, &cam, 4.0) else { return };
    let [cx, cy] = pixel(&cam, [0.0, 0.0, 0.0]);
    let (cx, cy) = (cx.floor() as i32, cy.floor() as i32);
    // Along the move through the arrow body: the cross colour, not the arrow's.
    for dx in [-8, -4, 0, 4, 8] {
        assert!(is_green(&img, cx + dx, cy), "the cross shows at {dx} px along the arrow");
    }
    // The arrow still fills beside the cross arm.
    assert!(red(&img).len() > 100, "the arrow still draws around the cross: {} px", red(&img).len());
}
