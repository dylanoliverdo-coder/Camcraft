//! Screenshot capture for #6866 (run by hand, `#[ignore]`): the issue's
//! own project, each tilted Face selected and its Boundary group open,
//! rendered through the real `view_pass::encode` path. It reads only APIs
//! that `main` has too, so the before and after heads run this same file
//! and the pixels differ only by the code under review.
//!
//! Gate map: covers ui::region_plane.
//! Provenance: the headless render rig of the playback screenshot tests.

use crate::state::{CommandKind, State};

/// `CAMCRAFT_6866_PROJECT` names the issue's project file and
/// `CAMCRAFT_6866_SHOTS` the output directory: one `<op>.png` each.
#[ignore = "screenshot capture for #6866, run by hand with CAMCRAFT_6866_PROJECT and CAMCRAFT_6866_SHOTS set"]
#[test]
fn the_tilted_region_shots_capture_each_face() {
    use crate::viewport::{Camera, View3D};
    use image::ImageEncoder;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};

    let var = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from).unwrap_or_else(|| panic!("{k} is not set"));
    let (project, dir) = (var("CAMCRAFT_6866_PROJECT"), var("CAMCRAFT_6866_SHOTS"));
    let Some(gpu) = crate::headless_gpu::test_gpu("region_plane_shots").unwrap_or_else(|e| panic!("{e}")) else {
        eprintln!("region_plane_shots: no adapter - skipped");
        return;
    };
    let fmt = crate::egui_app::shell::VIEW3D_FORMAT;
    for (file, op) in [("upper", "Face Upper slope"), ("left", "Face Left slope")] {
        let mut state = State::new();
        state.pending.push_back(CommandKind::OpenProjectFile(project.clone()));
        state.drain_actions();
        state.pending.push_back(CommandKind::Select(Some(op.into())));
        state.drain_actions();
        state.sync_ops_ui();
        assert_eq!(state.op_ui.name, op, "{}", state.status);
        // The Boundary group open: its area preview fills too.
        state.boundary_view.shown = true;
        crate::boundary_draft::refresh_preview(&mut state);
        // Framed on the stock, from the front, above and to the side: the
        // A line (X) runs across the picture, so a tilted plane shows its
        // slope.
        let b = camcraft_app::model::stock_world_aabb(&state.world).expect("a stock");
        let c = [(b.min.x + b.max.x) * 0.5, (b.min.y + b.max.y) * 0.5, (b.min.z + b.max.z) * 0.5];
        let r = 0.5 * ((b.max.x - b.min.x).powi(2) + (b.max.y - b.min.y).powi(2) + (b.max.z - b.min.z).powi(2)).sqrt();
        state.cam = Camera::frame(c, r).toward([0.7, -1.2, 0.5]);
        let mut view = View3D::new(&gpu.device, fmt, 1200, 760);
        let scene = crate::egui_app::world::collect(&state);
        // The reading: where the fills stand along the op's tool axis,
        // against the region level the height planes draw at.
        let op_now = camcraft_app::model::find_by_name(&state.world, op).and_then(|e| camcraft_app::model::operation_of(&state.world, &e)).expect("op");
        let f = op_now.params.tilt().and_then(|t| t.frame()).expect("a tilted op");
        let level = camcraft_app::operation::region_z(&state.world, op_now.setup.as_deref(), Some(&op_now.src), &op_now.params).expect("a level") - f.origin.z;
        for (i, part) in scene.parts.iter().filter(|p| p.fill).enumerate() {
            let z: Vec<f64> = part.verts.iter().map(|v| f.to_local(camcraft_app::geometry::Point3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))).z).collect();
            let (lo, hi) = z.iter().fold((f64::MAX, f64::MIN), |(lo, hi), z| (lo.min(*z), hi.max(*z)));
            eprintln!("region_plane_shots: {op}: fill {i} along the tool axis {lo:.3}..{hi:.3}, region level {level:.3}");
        }
        view.set_document(&gpu.device, &gpu.queue, &scene.parts);
        view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
        let mut eye = Some(crate::trace::eye::StockEye::new(&gpu.device, fmt).expect("the stock eye builds"));
        let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("region-shots") });
        crate::egui_app::view_pass::encode(&mut state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
        gpu.queue.submit([enc.finish()]);
        let (rgba, w, h) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("readback");
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let mut png = Vec::new();
        PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
            .write_image(img.as_raw(), img.width() as u32, img.height() as u32, image::ExtendedColorType::Rgba8)
            .expect("encode PNG");
        let out = dir.join(format!("{file}.png"));
        std::fs::write(&out, &png).unwrap_or_else(|e| panic!("write {}: {e}", out.display()));
        eprintln!("region_plane_shots: wrote {}", out.display());
    }
}
