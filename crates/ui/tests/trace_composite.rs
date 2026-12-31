//! M7.2 B3b: the traced stock lands in the 3D pass. The composite
//! paints where the field was hit, replaces the translucent sheet, and
//! its written depth sorts against the meshes both ways - a model in
//! front of the stock hides it, a model behind it is hidden. Adapter and
//! skip policy: the `gpu_render` precedent (`headless_gpu`, #615 - loud
//! SKIP, `CAMCRAFT_REQUIRE_GPU=1` fails).
//! Provenance: our own test rig; nothing from vendor binaries.
//!
//! Gate map (M4.4): covers ui::trace::{eye, composite} and
//! viewport::View3D::render_with.
//! #2958: the composite follows the pass's MSAA sample count.

use std::sync::Arc;

use egui_wgpu::wgpu;

use camcraft_app::geometry::{cube, Point3};
use camcraft_app::stock_sim::{Backend, Stock, FIELD_BAND};
use camcraft_app::stock_view::FieldView;
use camcraft_ui::headless_gpu::TestGpu;
use camcraft_ui::state::DisplayMode;
use camcraft_ui::trace::eye::StockEye;
use camcraft_ui::viewport::{Camera, GpuPart, View3D};

/// #5354: the traced stock at a non-zero view origin in a larger target.
#[path = "trace_composite/view_origin.rs"]
mod view_origin;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const W: u32 = 96;
const H: u32 = 72;

/// Software adapter first, else the hardware one (#615); no adapter at
/// all prints a loud SKIP, and `CAMCRAFT_REQUIRE_GPU=1` fails instead.
/// #3605: the one device of this binary, held under the process GPU lock
/// for the life of the returned value. Parallel per-test devices crashed
/// a hybrid-GPU Windows box with 0xC0000005.
fn device_and_queue() -> Option<TestGpu> {
    match camcraft_ui::headless_gpu::test_gpu("trace_composite") {
        Ok(gpu) => gpu,
        Err(err) => panic!("{err}"),
    }
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn field_view() -> Arc<FieldView> {
    let f = cube(p(0.0, 0.0, 0.0), p(10.0, 10.0, 5.0));
    let stock = Stock::from_facets(Backend::Field { band: FIELD_BAND }, &f.facets, 0.5).unwrap();
    Arc::new(FieldView { stock, target: None, target_note: Some("test".into()), cell: 0.5, tol: camcraft_app::stock_sim::DEV_TOL, packed: None })
}

fn verts(lo: Point3, hi: Point3) -> Vec<[f32; 3]> {
    cube(lo, hi)
        .facets
        .iter()
        .flat_map(|t| [t.a, t.b, t.c])
        .map(|v| [v.x as f32, v.y as f32, v.z as f32])
        .collect()
}

/// A horizontal sheet at height `z` covering the stock's footprint
/// (counter-clockwise from above: the camera sees its front face).
fn plate(z: f32) -> GpuPart {
    let q = [[-20.0, -20.0, z], [30.0, -20.0, z], [30.0, 30.0, z], [-20.0, -20.0, z], [30.0, 30.0, z], [-20.0, 30.0, z]];
    GpuPart { source: None, verts: q.to_vec(), selected: false, stock: false, fill: false, classes: Vec::new() }
}

fn stock_part() -> GpuPart {
    GpuPart { source: None, verts: verts(p(0.0, 0.0, 0.0), p(10.0, 10.0, 5.0)), selected: false, stock: true, fill: false, classes: Vec::new() }
}

/// Render `parts` with or without the traced stock; the centre pixel.
fn centre(dev: &wgpu::Device, q: &wgpu::Queue, parts: &[GpuPart], traced: bool) -> [u8; 4] {
    centre_with(dev, q, parts, traced, false)
}

fn centre_with(dev: &wgpu::Device, q: &wgpu::Queue, parts: &[GpuPart], traced: bool, cpu: bool) -> [u8; 4] {
    centre_at(dev, q, parts, traced, cpu, 1)
}

/// `centre_with` at `samples` per pixel (#2958): the viewport and the
/// composite build their pipelines for the same count.
fn centre_at(dev: &wgpu::Device, q: &wgpu::Queue, parts: &[GpuPart], traced: bool, cpu: bool, samples: u32) -> [u8; 4] {
    let mut view = View3D::new(dev, FORMAT, W, H);
    view.set_samples(dev, samples);
    view.set_document(dev, q, parts);
    let cam = Camera { target: [5.0, 5.0, 2.5], yaw: 0.9, pitch: 0.9, dist: 30.0, ..Camera::default() };
    let mvp = cam.mvp(f64::from(W) / f64::from(H));
    let mut eye = StockEye::new(dev, FORMAT).unwrap();
    if cpu {
        eye = eye.cpu_only();
    }
    eye.set_samples(dev, samples);
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let fv = field_view();
    if traced {
        let mut ready = eye.prepare(dev, q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), None).unwrap();
        if cpu {
            // The CPU march runs off this thread (M13.1): the first
            // call only asks for the picture; it is bound once it lands.
            assert!(!ready, "the first CPU frame is pending, never traced on the caller's thread");
            assert!(eye.wait_cpu_picture(std::time::Duration::from_secs(30)), "the CPU worker finishes the picture");
            ready = eye.prepare(dev, q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), None).unwrap();
        }
        assert!(ready, "a sane field and camera must yield a traced frame");
        let draw = |pass: &mut wgpu::RenderPass<'_>| eye.draw(pass);
        view.render_with(q, &mut enc, &mvp, cam.eye_f32(), DisplayMode::ShadedEdges, Some(&draw));
    } else {
        view.render(q, &mut enc, &mvp, cam.eye_f32(), DisplayMode::ShadedEdges);
    }
    q.submit([enc.finish()]);
    let (rgba, w, h) = view.snapshot_rgba(dev, q).unwrap();
    let i = ((h / 2 * w + w / 2) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn close(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
}

#[test]
fn the_traced_stock_paints_opaque_gray_where_the_sheet_was() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let sheet = centre(&dev, &q, &[stock_part()], false);
    let traced = centre(&dev, &q, &[stock_part()], true);
    assert!(!close(sheet, traced), "the trace must replace the sheet: {sheet:?} vs {traced:?}");
    // Unjudged (no target): a flat gray, never green - r, g, b within a few levels.
    let [r, g, b, a] = traced;
    assert_eq!(a, 255);
    assert!(r.abs_diff(g) <= 6 && g.abs_diff(b) <= 6, "class 3 paints gray: {traced:?}");
    assert!(g > 40, "a lit hit is not the background: {traced:?}");
}

#[test]
fn the_traced_depth_sorts_against_models_both_ways() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let traced_alone = centre(&dev, &q, &[stock_part()], true);
    // A plate above the stock hides it: the pixel is the plate's own.
    let above = [plate(8.0), stock_part()];
    assert!(close(centre(&dev, &q, &above, true), centre(&dev, &q, &[plate(8.0)], false)));
    // A plate below the stock is hidden by it: the pixel is the trace's.
    let below = [plate(-6.0), stock_part()];
    assert!(close(centre(&dev, &q, &below, true), traced_alone));
}

/// M13.1 leftover: the CPU fallback never marches on the caller's
/// thread. The first `prepare` returns inside a short budget with the
/// march in flight (the slot keeps what it drew: `Ok(false)`), the
/// picture arrives on the worker, and the next `prepare` binds it.
#[test]
fn the_cpu_fallback_marches_off_the_ui_thread_and_the_picture_arrives() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let cam = Camera { target: [5.0, 5.0, 2.5], yaw: 0.9, pitch: 0.9, dist: 30.0, ..Camera::default() };
    let mvp = cam.mvp(f64::from(W) / f64::from(H));
    let mut eye = StockEye::new(&dev, FORMAT).unwrap().cpu_only();
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    // A frame big enough that a march on this thread would show in
    // the clock: the CPU thumbnail budget's worth of pixels.
    let big = (1024, 1024);
    let fv = field_view();
    let t0 = std::time::Instant::now();
    let first = eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, big, (0, 0), None).unwrap();
    let dt = t0.elapsed();
    assert!(!first, "the first frame is pending: the slot draws what it drew before");
    assert!(dt < std::time::Duration::from_millis(250), "prepare returned at once with the march in flight: {dt:?}");
    assert!(eye.wait_cpu_picture(std::time::Duration::from_secs(60)), "the worker finishes the picture");
    let second = eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, big, (0, 0), None).unwrap();
    assert!(second, "the finished picture is bound on the next frame");
    // A moved camera keeps the last picture up while the next marches.
    let moved = Camera { target: [5.0, 5.0, 2.5], yaw: 1.2, pitch: 0.7, dist: 28.0, ..Camera::default() };
    let mvp2 = moved.mvp(f64::from(W) / f64::from(H));
    let t1 = std::time::Instant::now();
    let kept = eye.prepare(&dev, &q, &mut enc, Some(&fv), &moved, &mvp2, big, (0, 0), None).unwrap();
    assert!(kept, "the last finished picture stands while the next is pending");
    assert!(t1.elapsed() < std::time::Duration::from_millis(250), "and the frame still did not wait");
}

#[test]
fn the_cpu_fallback_paints_what_the_gpu_eye_paints() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let gpu = centre_with(&dev, &q, &[stock_part()], true, false);
    let cpu = centre_with(&dev, &q, &[stock_part()], true, true);
    // Same field, same eye, same shade law: the fallback is a speedup
    // lost, never a different picture.
    assert!(gpu.iter().zip(cpu).all(|(a, b)| a.abs_diff(b) <= 8), "{gpu:?} vs {cpu:?}");
}

/// #2958: with 4x anti-aliasing the composite draws into the multisample
/// pass (its pipeline is built for the same count), and the traced stock
/// paints as it does at one sample.
#[test]
fn the_traced_stock_paints_the_same_with_msaa() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    let scope = dev.push_error_scope(wgpu::ErrorFilter::Validation);
    let one = centre_at(&dev, &q, &[stock_part()], true, false, 1);
    let four = centre_at(&dev, &q, &[stock_part()], true, false, 4);
    assert!(pollster::block_on(scope.pop()).is_none(), "the 4x pass validates");
    assert!(close(one, four), "the traced stock paints the same at 4x: {one:?} vs {four:?}");
}

/// #5221 review: the CPU fallback never draws the stock at a PREVIOUS
/// rotary angle during playback. The playhead advances mid-march: the
/// march for the new angle is pending, the last picture was marched at
/// the old angle, and the eye stands down (`Ok(false)`) so the scene
/// draws its own turned stock mesh at the CURRENT angle - the old
/// picture must not blit over the current part and tool.
#[test]
fn the_cpu_fallback_draws_the_current_angle_while_a_march_is_pending() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    use camcraft_ui::trace::eye::Turn;
    let a = Turn { origin: [0.0; 3], dir: [1.0, 0.0, 0.0], angle: std::f64::consts::FRAC_PI_2 };
    let b = Turn { angle: std::f64::consts::PI, ..a };
    let cam = Camera { target: [5.0, -2.5, 5.0], yaw: 0.9, pitch: 0.9, dist: 30.0, ..Camera::default() };
    let mvp = cam.mvp(f64::from(W) / f64::from(H));
    let mut eye = StockEye::new(&dev, FORMAT).unwrap().cpu_only();
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let fv = field_view();
    // The first march, for angle A, is asked for and lands.
    assert!(
        !eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), Some(a)).unwrap(),
        "the first CPU frame is pending"
    );
    assert!(eye.wait_cpu_picture(std::time::Duration::from_secs(30)), "the worker finishes angle A");
    assert!(eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), Some(a)).unwrap(), "angle A binds");
    // The playhead advances to angle B while the next march runs: the
    // eye must stand down, never blit the old-angle picture.
    let mid = eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), Some(b)).unwrap();
    assert!(!mid, "the old-angle picture must not draw while angle B is pending");
    assert!(eye.cpu_pending(), "a march for angle B is in flight");
    assert!(eye.wait_cpu_picture(std::time::Duration::from_secs(30)), "the worker finishes angle B");
    assert!(eye.prepare(&dev, &q, &mut enc, Some(&fv), &cam, &mvp, (W, H), (0, 0), Some(b)).unwrap(), "the current-angle picture lands");
}

/// #5221: the traced stock rides the playhead's work turn. The march
/// sees the lattice through the turn's inverse, and the composite maps
/// the hit back through the turn, so the picture lands where the scene
/// part turns to and its depth sorts against the turned meshes both
/// ways. The 90 deg-about-+X turn through the origin carries the cube
/// (x, y, z) -> (x, -z, y): the turned stock stands at y -5..0, z 0..10.
#[test]
fn the_traced_stock_turns_with_the_work_and_sorts_against_the_turned_part() {
    let Some(gpu) = device_and_queue() else {
        eprintln!("trace_composite: no adapter - skipped");
        return;
    };
    let (dev, q) = (gpu.device.clone(), gpu.queue.clone());
    use camcraft_ui::trace::eye::Turn;
    let turn = Turn { origin: [0.0; 3], dir: [1.0, 0.0, 0.0], angle: std::f64::consts::FRAC_PI_2 };
    let cam = Camera { target: [5.0, -2.5, 5.0], yaw: 0.9, pitch: 0.9, dist: 30.0, ..Camera::default() };
    let mvp = cam.mvp(f64::from(W) / f64::from(H));

    // The turned stock alone: the centre pixel paints the trace's gray
    // where the bare turned sheet does not.
    let bare = centre_turned(&dev, &q, &[stock_turned()], false, false, Some(&turn), &cam, &mvp);
    let turned_alone = centre_turned(&dev, &q, &[stock_turned()], true, false, Some(&turn), &cam, &mvp);
    let [r, g, b, a] = turned_alone;
    assert!(!close(turned_alone, bare), "the trace paints over the bare turned sheet: {turned_alone:?} vs {bare:?}");
    assert_eq!(a, 255, "a turned hit paints");
    assert!(r.abs_diff(g) <= 6 && g.abs_diff(b) <= 6, "class 3 paints gray: {turned_alone:?}");

    // A plate above the turned stock (world z 12) hides it; a plate
    // below (z -6) hides behind it - the same two-way law the plain
    // picture obeys, read in the turned place.
    let above = [plate(12.0), stock_turned()];
    assert!(
        close(centre_turned(&dev, &q, &above, true, false, Some(&turn), &cam, &mvp), centre_turned(&dev, &q, &[plate(12.0)], false, false, Some(&turn), &cam, &mvp)),
        "a turned model hides the traced stock"
    );
    let below = [plate(-6.0), stock_turned()];
    assert!(close(centre_turned(&dev, &q, &below, true, false, Some(&turn), &cam, &mvp), turned_alone), "the traced stock hides a turned model behind it");

    // The CPU fallback obeys the same turn.
    let cpu = centre_turned(&dev, &q, &[stock_turned()], true, true, Some(&turn), &cam, &mvp);
    assert!(turned_alone.iter().zip(cpu).all(|(a, b)| a.abs_diff(b) <= 8), "the CPU fallback turns with the work: {turned_alone:?} vs {cpu:?}");
}

/// The centre pixel with `turn` handed to the eye: the traced draw
/// replaces the plain stock sheet, exactly as `centre_with` does.
#[allow(clippy::too_many_arguments)] // the same device, queue, frame five the plain centre_at carries
fn centre_turned(
    dev: &wgpu::Device,
    q: &wgpu::Queue,
    parts: &[GpuPart],
    traced: bool,
    cpu: bool,
    turn: Option<&camcraft_ui::trace::eye::Turn>,
    cam: &Camera,
    mvp: &[[f32; 4]; 4],
) -> [u8; 4] {
    let mut view = View3D::new(dev, FORMAT, W, H);
    view.set_document(dev, q, parts);
    let mut eye = StockEye::new(dev, FORMAT).unwrap();
    if cpu {
        eye = eye.cpu_only();
    }
    let mut enc = dev.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let fv = field_view();
    let mut ready = eye.prepare(dev, q, &mut enc, Some(&fv), cam, mvp, (W, H), (0, 0), turn.copied()).unwrap();
    if cpu {
        assert!(!ready, "the first CPU frame is pending");
        assert!(eye.wait_cpu_picture(std::time::Duration::from_secs(30)), "the CPU worker finishes the picture");
        ready = eye.prepare(dev, q, &mut enc, Some(&fv), cam, mvp, (W, H), (0, 0), turn.copied()).unwrap();
    }
    if traced {
        assert!(ready, "a turned frame must trace");
        let draw = |pass: &mut wgpu::RenderPass<'_>| eye.draw(pass);
        view.render_with(q, &mut enc, mvp, cam.eye_f32(), DisplayMode::ShadedEdges, Some(&draw));
    } else {
        view.render(q, &mut enc, mvp, cam.eye_f32(), DisplayMode::ShadedEdges);
    }
    q.submit([enc.finish()]);
    let (rgba, w, h) = view.snapshot_rgba(dev, q).unwrap();
    let i = ((h / 2 * w + w / 2) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

/// The cube's own vertices under the turn the eye is asked for (the
/// same Rodrigues turn the scene applies): the scene part the eye's
/// picture must land on.
fn stock_turned() -> GpuPart {
    let t = |v: [f32; 3]| [v[0], -v[2], v[1]];
    GpuPart {
        source: None,
        verts: verts(p(0.0, 0.0, 0.0), p(10.0, 10.0, 5.0)).into_iter().map(t).collect(),
        selected: false,
        stock: true,
        fill: false,
        classes: Vec::new(),
    }
}

