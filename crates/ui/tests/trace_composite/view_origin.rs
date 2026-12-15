//! #5354: the 3D target covers the ground under the workspace cards and
//! the visible view sits at a non-zero origin in it. The traced stock of
//! the view lands at that origin and never in the gap around it. Same
//! device, lock and skip policy as the rest of `trace_composite`.
//! Provenance: our own tests, specced from the issue; no HSMWorks material.

use std::sync::Arc;

use egui_wgpu::wgpu;

use camcraft_app::geometry::cube;
use camcraft_app::stock_sim::{Backend, Stock, FIELD_BAND};
use camcraft_app::stock_view::FieldView;
use camcraft_ui::state::DisplayMode;
use camcraft_ui::trace::eye::StockEye;
use camcraft_ui::viewport::{Camera, GpuPart, View3D};

use super::{close, device_and_queue, p, verts, FORMAT, H, W};

/// #5354: the whole `w` x `h` target with the traced stock of the
/// `W` x `H` view placed at `origin` in it (no visible mesh: the picture is
/// the background and the trace alone).
fn target_rgba(dev: &wgpu::Device, q: &wgpu::Queue, w: u32, h: u32, origin: (u32, u32), traced: bool) -> Vec<u8> {
    let mut view = View3D::new(dev, FORMAT, w, h);
    // The plan draws the trace only when the document has a stock mesh;
    // this one sits far behind the camera, so its sheet paints nothing.
    let far = GpuPart { source: None, verts: verts(p(0.0, 0.0, 900.0), p(1.0, 1.0, 901.0)), selected: false, stock: true, fill: false, classes: Vec::new() };
    view.set_document(dev, q, &[far]);
    let cam = Camera { target: [0.0, 0.0, 4.0], yaw: 0.9, pitch: 0.9, dist: 30.0, ..Camera::default() };
    let mvp = cam.mvp(f64::from(W) / f64::from(H));
    let mut eye = StockEye::new(dev, FORMAT).unwrap();
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    // A slab far wider than the view: the trace reaches every view edge.
    let slab = cube(p(-200.0, -200.0, 0.0), p(200.0, 200.0, 8.0));
    let stock = Stock::from_facets(Backend::Field { band: FIELD_BAND }, &slab.facets, 2.0).unwrap();
    let fv = Arc::new(FieldView { stock, target: None, target_note: Some("test".into()), cell: 2.0, tol: camcraft_app::stock_sim::DEV_TOL, packed: None });
    let ready = eye.prepare(dev, q, &mut enc, Some(&fv), &cam, &mvp, (W, H), origin, None).unwrap();
    assert!(ready, "a sane field and camera must yield a traced frame");
    let draw = |pass: &mut wgpu::RenderPass<'_>| eye.draw(pass);
    view.render_with(q, &mut enc, &mvp, cam.eye_f32(), DisplayMode::ShadedEdges, traced.then_some(&draw as &dyn Fn(&mut wgpu::RenderPass<'_>)));
    q.submit([enc.finish()]);
    let (rgba, rw, rh) = view.snapshot_rgba(dev, q).unwrap();
    assert_eq!((rw, rh), (w, h));
    rgba
}

/// #5354: the target is larger than the view and the view sits at a
/// NON-zero origin. A pixel inside the view shows the trace at the
/// shifted place (the same colour the origin-(0,0) view shows at the
/// same view pixel); a pixel in the gap (outside the view) is not drawn.
#[test]
fn the_trace_lands_at_the_view_origin_and_never_in_the_gap() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let (tw, th, at) = (160u32, 120u32, (24u32, 16u32));
    let alone = target_rgba(&dev, &q, W, H, (0, 0), true);
    let big = target_rgba(&dev, &q, tw, th, at, true);
    let bare = target_rgba(&dev, &q, tw, th, at, false);
    let px = |img: &[u8], w: u32, x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };
    let background = px(&bare, tw, 2, 2);
    // The view-alone picture has the stock at its centre.
    let hit = px(&alone, W, W / 2, H / 2);
    assert!(!close(hit, background), "the stock must show in the view-alone picture: {hit:?} vs {background:?}");
    // Inside the view: the shifted pixel equals the view-alone pixel.
    for (x, y) in [(W / 2, H / 2), (W / 2 - 6, H / 2 + 4)] {
        let got = px(&big, tw, at.0 + x, at.1 + y);
        assert!(close(got, px(&alone, W, x, y)), "view pixel ({x},{y}) must land at ({},{}): {got:?}", at.0 + x, at.1 + y);
    }
    // The stock fills the view to its edges, so a trace that spilled
    // out of the view (no discard, a clamped sample) would show in the gap.
    let corner = px(&alone, W, 0, 0);
    assert!(!close(corner, background), "the slab must reach the view corner: {corner:?}");
    // Left of and above the view, and past its far edge: background too.
    for (x, y) in [(at.0 - 2, at.1 + H / 2), (at.0 + W / 2, at.1 - 2), (at.0 + W + 2, at.1 + H / 2), (at.0 + W / 2, at.1 + H + 2)] {
        assert!(close(px(&big, tw, x, y), background), "pixel ({x},{y}) lies outside the view and is not drawn");
    }
}
