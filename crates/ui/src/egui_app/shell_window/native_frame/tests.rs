use super::{keep_hook, owned_previous, prepare};
use egui_wgpu::wgpu;
use winit::window::WindowAttributes;

use crate::egui_app::gpu::GpuPick;

#[test]
fn native_hook_keeps_decorations_until_the_caption_is_drawn() {
    let (attributes, hook) = prepare(WindowAttributes::default(), GpuPick::Auto);
    assert_eq!(hook, cfg!(target_os = "windows"));
    assert!(attributes.decorations);
    let (attributes, hook) = prepare(
        WindowAttributes::default().with_decorations(false),
        GpuPick::Auto,
    );
    assert_eq!(hook, cfg!(target_os = "windows"));
    assert!(!attributes.decorations, "the caller's decoration choice is preserved");
}

#[test]
fn explicit_gl_keeps_the_system_title_bar() {
    let (attributes, hook) = prepare(
        WindowAttributes::default(),
        GpuPick::Prefer(wgpu::Backend::Gl),
    );
    assert!(attributes.decorations);
    assert!(!hook);
}

#[test]
fn automatic_gl_fallback_uninstalls_only_an_active_hook() {
    assert!(!keep_hook(true, true));
    assert!(keep_hook(true, false));
    assert!(!keep_hook(false, true));
    assert!(!keep_hook(false, false));
}

#[test]
fn wndproc_restore_requires_our_current_hook_and_a_valid_saved_address() {
    assert_eq!(owned_previous(20, 20, 10), Some(10));
    assert_eq!(owned_previous(30, 20, 10), None, "do not replace a later subclass");
    assert_eq!(owned_previous(0, 20, 10), None);
    assert_eq!(owned_previous(20, 20, 0), None);
    assert_eq!(owned_previous(20, 20, 20), None);
}

#[test]
fn the_resize_border_is_scaled_and_never_zero() {
    for (scale, expected) in [(1.0, 8.0), (1.25, 10.0), (1.5, 12.0), (2.0, 16.0)] {
        assert_eq!(super::hit::resize_border_px(scale), expected);
    }
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(super::hit::resize_border_px(bad), 8.0);
    }
    assert!(super::hit::resize_border_px(f32::MAX).is_finite());
}

#[test]
fn native_hit_geometry_is_portable_and_prioritizes_corners() {
    use egui::{Rect, ResizeDirection, pos2};
    let rect = Rect::from_min_max(pos2(100.0, 50.0), pos2(1100.0, 750.0));
    let hit = |x, y| super::hit::resize_hit(rect, pos2(x, y), 8.0);
    for (point, direction) in [
        ((600.0, 53.0), ResizeDirection::North),
        ((600.0, 749.0), ResizeDirection::South),
        ((100.0, 400.0), ResizeDirection::West),
        ((1099.0, 400.0), ResizeDirection::East),
        ((100.0, 50.0), ResizeDirection::NorthWest),
        ((1099.0, 50.0), ResizeDirection::NorthEast),
        ((100.0, 749.0), ResizeDirection::SouthWest),
        ((1099.0, 749.0), ResizeDirection::SouthEast),
    ] {
        assert_eq!(hit(point.0, point.1), Some(direction));
    }
    assert_eq!(hit(1100.0, 400.0), None);
    assert_eq!(hit(600.0, 750.0), None);
    assert_eq!(hit(500.0, 400.0), None);
    assert_eq!(super::hit::resize_hit(rect, pos2(600.0, 53.0), f32::NAN), None);
}

#[test]
fn dpi_frame_dimensions_refuse_overflow_and_invalid_sizes_portably() {
    use camcraft_ui_kit::window_chrome::dpi_scaled_size;
    use super::hit::framed_dimensions;
    let limit = i32::MAX;
    assert_eq!(framed_dimensions(Some((limit - 16, limit - 8)), Some((8, 8, 8))), Some((limit, limit)));
    assert!(framed_dimensions(Some((limit, 100)), Some((1, 0, 0))).is_none());
    assert!(framed_dimensions(Some((limit - 1, 100)), Some((1, 1, 0))).is_none());
    assert!(framed_dimensions(Some((100, limit)), Some((0, 0, 1))).is_none());
    assert!(framed_dimensions(Some((0, 100)), Some((0, 0, 0))).is_none());
    assert!(framed_dimensions(Some((100, 100)), Some((-1, 0, 0))).is_none());
    assert!(framed_dimensions(None, Some((0, 0, 0))).is_none());
    assert!(framed_dimensions(Some((100, 100)), None).is_none());
    let scaled = dpi_scaled_size((limit, 100), 96, 192);
    assert!(framed_dimensions(scaled, Some((1, 0, 0))).is_none());
}

#[test]
fn native_caption_has_no_layout_until_published() {
    use camcraft_ui_kit::window_chrome::caption::{self, CaptionHit, CaptionLayout, PxRect};
    const WINDOW: u64 = 0xCA70_7183;
    caption::hooked(WINDOW);
    assert!(caption::is_hooked(WINDOW));
    assert!(caption::title_bar(WINDOW).is_none());
    assert_eq!(caption::hit(WINDOW, 500, 20), CaptionHit::Outside);
    let ctx = egui::Context::default();
    caption::publish(WINDOW, &ctx, egui::ViewportId::ROOT, 1.0, Some(CaptionLayout {
        bar: PxRect::new(0, 0, 1000, 40),
        maximize: Some(PxRect::new(900, 0, 946, 40)),
        ..CaptionLayout::default()
    }));
    assert_eq!(caption::hit(WINDOW, 920, 20), CaptionHit::MaximizeButton);
    caption::closed(WINDOW);
}

#[test]
fn maximized_rect_leaves_one_pixel_at_auto_hide_edges() {
    let rect = (0, 0, 1920, 1080);
    let edges = super::hit::AutoHideEdges {
        left: true,
        top: true,
        right: true,
        bottom: true,
    };
    assert_eq!(super::hit::shrink_for_auto_hide(rect, edges), (1, 1, 1919, 1079));
    assert_eq!(
        super::hit::shrink_for_auto_hide((0, 0, 1, 1), edges),
        (0, 0, 1, 1),
        "do not collapse a tiny rectangle"
    );
    assert_eq!(
        super::hit::shrink_for_auto_hide((i32::MAX - 1, 0, i32::MAX, 10), edges),
        (i32::MAX - 1, 0, i32::MAX, 10),
    );
}

#[cfg(target_os = "windows")]
mod windows {
    use super::super::{helpers, prepare};
    use windows_sys::Win32::Foundation::{LPARAM, RECT, SIZE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTMAXBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    };
    use winit::window::WindowAttributes;

    use crate::egui_app::gpu::GpuPick;

    #[test]
    fn automatic_windows_start_requests_the_custom_frame() {
        let (attributes, custom) = prepare(WindowAttributes::default(), GpuPick::Auto);
        assert!(custom);
        assert!(attributes.decorations, "the system bar stays usable without an egui caption");
    }

    #[test]
    fn caption_and_maximize_hits_have_windows_codes() {
        assert_eq!(
            helpers::caption_code(camcraft_ui_kit::window_chrome::caption::CaptionHit::Drag),
            Some(HTCAPTION)
        );
        assert_eq!(
            helpers::caption_code(
                camcraft_ui_kit::window_chrome::caption::CaptionHit::MaximizeButton
            ),
            Some(HTMAXBUTTON)
        );
    }

    #[test]
    fn top_edges_and_corners_have_resize_hits() {
        let rect = RECT {
            left: 100,
            top: 50,
            right: 1100,
            bottom: 750,
        };
        assert_eq!(helpers::border_hit_code(rect, 600, 53, 8.0), Some(HTTOP));
        assert_eq!(
            helpers::border_hit_code(rect, 100, 50, 8.0),
            Some(HTTOPLEFT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 1099, 50, 8.0),
            Some(HTTOPRIGHT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 100, 749, 8.0),
            Some(HTBOTTOMLEFT)
        );
        assert_eq!(
            helpers::border_hit_code(rect, 1099, 749, 8.0),
            Some(HTBOTTOMRIGHT)
        );
    }

    #[test]
    fn dpi_frame_size_keeps_the_logical_client_size() {
        assert_eq!(
            helpers::framed_size(Some((1500, 1000)), Some((8, 8, 8)))
                .map(|size: SIZE| (size.cx, size.cy)),
            Some((1516, 1008))
        );
    }

    #[test]
    fn dpi_frame_size_refuses_overflow_and_invalid_frame_sizes() {
        let at_limit = i32::MAX;
        assert_eq!(
            helpers::framed_size(Some((at_limit - 16, at_limit - 8)), Some((8, 8, 8)))
                .map(|size: SIZE| (size.cx, size.cy)),
            Some((at_limit, at_limit))
        );
        assert!(helpers::framed_size(Some((at_limit, 100)), Some((1, 0, 0))).is_none());
        assert!(helpers::framed_size(Some((at_limit - 1, 100)), Some((1, 1, 0))).is_none());
        assert!(helpers::framed_size(Some((100, at_limit)), Some((0, 0, 1))).is_none());
        assert!(helpers::framed_size(Some((0, 100)), Some((0, 0, 0))).is_none());
        assert!(helpers::framed_size(Some((100, 100)), Some((-1, 0, 0))).is_none());
        assert!(helpers::framed_size(None, Some((0, 0, 0))).is_none());
        assert!(helpers::framed_size(Some((100, 100)), None).is_none());
    }

    #[test]
    fn signed_screen_coordinates_are_preserved() {
        let message = |x: i16, y: i16| ((y as u16 as u32) << 16 | x as u16 as u32) as LPARAM;
        assert_eq!(helpers::screen_point(message(-1280, -40)), (-1280, -40));
    }

    #[test]
    fn wndproc_rejects_null_and_misaligned_message_pointers() {
        use super::super::frame::message_pointer;
        assert!(message_pointer::<u64>(0).is_none());
        assert!(message_pointer::<u64>(1).is_none());
        let mut value = 0_u64;
        let pointer = (&mut value as *mut u64) as usize as LPARAM;
        assert!(message_pointer::<u64>(pointer).is_some());
    }

}
