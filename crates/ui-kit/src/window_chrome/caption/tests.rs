//! Gate map (M4.4): covers ui_kit::window_chrome::caption.

use super::*;
use egui::{Vec2, pos2};

fn layout() -> CaptionLayout {
    CaptionLayout {
        bar: PxRect::new(0, 0, 1000, 40),
        interactive: vec![
            PxRect::new(10, 5, 120, 35),
            PxRect::new(862, 0, 908, 40),
            PxRect::new(954, 0, 1000, 40),
        ],
        maximize: Some(PxRect::new(908, 0, 954, 40)),
    }
}

#[test]
fn caption_rect_boundaries_are_half_open() {
    let rect = PxRect::new(10, 20, 30, 40);
    assert!(rect.contains(10, 20));
    assert!(rect.contains(29, 39));
    assert!(!rect.contains(30, 39));
    assert!(!rect.contains(29, 40));
    assert!(!rect.contains(9, 20));
}

#[test]
fn caption_interactive_area_wins_over_maximize_and_drag() {
    let mut layout = layout();
    assert_eq!(layout.hit(500, 20), CaptionHit::Drag);
    assert_eq!(layout.hit(50, 20), CaptionHit::Client);
    assert_eq!(layout.hit(930, 20), CaptionHit::MaximizeButton);
    assert_eq!(layout.hit(980, 20), CaptionHit::Client);
    layout.interactive.push(PxRect::new(900, 0, 1000, 40));
    assert_eq!(layout.hit(930, 20), CaptionHit::Client);
}

#[test]
fn caption_points_outside_the_bar_are_not_caption_hits() {
    let layout = layout();
    assert_eq!(layout.hit(-1, 20), CaptionHit::Outside);
    assert_eq!(layout.hit(1000, 20), CaptionHit::Outside);
    assert_eq!(layout.hit(500, 40), CaptionHit::Outside);
}

#[test]
fn egui_rects_convert_to_physical_pixels_with_outward_rounding() {
    let rect = Rect::from_min_size(pos2(10.2, 20.2), Vec2::new(20.6, 10.6));
    assert_eq!(
        PxRect::from_points(rect, 1.5),
        Some(PxRect::new(15, 30, 47, 47))
    );
}

#[test]
fn physical_pixels_convert_to_egui_points_at_dpi() {
    assert_eq!(
        physical_point_to_points(180, 90, 1.5),
        Some(pos2(120.0, 60.0))
    );
    assert_eq!(
        PxRect::new(15, 30, 45, 60).to_points(1.5),
        Some(Rect::from_min_max(pos2(10.0, 20.0), pos2(30.0, 40.0)))
    );
}

#[test]
fn point_and_pixel_conversion_refuses_bad_scales_and_rectangles() {
    let valid = Rect::from_min_size(Pos2::ZERO, Vec2::new(10.0, 10.0));
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        assert_eq!(PxRect::from_points(valid, scale), None, "{scale}");
        assert_eq!(PxRect::new(0, 0, 1, 1).to_points(scale), None, "{scale}");
        assert_eq!(physical_point_to_points(1, 1, scale), None, "{scale}");
    }
    assert_eq!(PxRect::from_points(Rect::NOTHING, 1.0), None);
}

#[test]
fn the_platform_reads_the_published_bar_and_queued_input() {
    const WINDOW: u64 = 0xCA70_0001;
    let ctx = egui::Context::default();
    let layout = layout();
    hooked(WINDOW);
    publish(
        WINDOW,
        &ctx,
        egui::ViewportId::ROOT,
        1.5,
        Some(layout.clone()),
    );
    assert!(is_hooked(WINDOW));
    assert_eq!(hit(WINDOW, 930, 20), CaptionHit::MaximizeButton);
    assert_eq!(
        title_bar(WINDOW),
        Some((layout.bar, layout.maximize)),
        "the system reads the same caption geometry"
    );
    pointer(WINDOW, Some((930, 20)));
    pressed(WINDOW, 500, 20);
    secondary_click(WINDOW, 500, 20);
    set_maximize_pressed(WINDOW, true);
    let reported = take_reported(WINDOW).expect("native events are waiting");
    assert_eq!(reported.pointer, PointerChange::Moved((930, 20)));
    assert_eq!(reported.pointer_at, Some((930, 20)));
    assert_eq!(reported.presses, [(500, 20)]);
    assert_eq!(reported.secondary_clicks, [(500, 20)]);
    assert_eq!(reported.pixels_per_point, 1.5);
    assert!(maximize_pressed(WINDOW));
    pointer(WINDOW, None);
    assert_eq!(
        take_reported(WINDOW).expect("the pointer left").pointer,
        PointerChange::Left
    );
    publish(WINDOW, &ctx, egui::ViewportId::ROOT, 1.5, None);
    assert_eq!(hit(WINDOW, 500, 20), CaptionHit::Outside);
    assert!(title_bar(WINDOW).is_none());
    closed(WINDOW);
    assert!(!is_hooked(WINDOW));
}
