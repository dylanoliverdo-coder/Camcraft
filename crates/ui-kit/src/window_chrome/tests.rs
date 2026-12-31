//! Gate map (M4.4): covers ui_kit::window_chrome.

use super::*;
use egui::{Vec2, pos2};

#[test]
fn the_title_bar_contract_pins_34_46_and_138_points() {
    assert_eq!(HEIGHT, 34.0);
    assert_eq!(BUTTON_WIDTH, 46.0);
    assert_eq!(WIDTH, 138.0);
}

#[test]
fn title_bar_reserves_138_points_at_common_widths() {
    let title_bar = TitleBar {
        caption_buttons: true,
        ..TitleBar::default()
    };
    for width in [960.0, 1280.0, 1600.0] {
        let bar = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(width, HEIGHT));
        let layout = title_bar.layout(bar);
        assert_eq!(layout.content.height(), HEIGHT, "{width}");
        assert_eq!(layout.captions.expect("captions").width(), WIDTH, "{width}");
        assert_eq!(layout.content.right(), width - WIDTH, "{width}");
        assert_eq!(
            layout.captions.expect("captions").left(),
            layout.content.right(),
            "{width}"
        );
    }
}

#[test]
fn hidden_caption_buttons_free_the_content_reservation() {
    let title_bar = TitleBar {
        caption_buttons: true,
        hide_caption_buttons: true,
        ..TitleBar::default()
    };
    let bar = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(960.0, HEIGHT));
    let layout = title_bar.layout(bar);
    assert!(layout.captions.is_none());
    assert_eq!(layout.content.right(), bar.right());
}

#[test]
fn traffic_lights_reduce_only_the_left_content_edge() {
    let title_bar = TitleBar {
        traffic_lights: true,
        ..TitleBar::default()
    };
    let bar = Rect::from_min_size(pos2(12.0, 4.0), Vec2::new(960.0, HEIGHT));
    let layout = title_bar.layout(bar);
    assert_eq!(layout.drag, Some(bar));
    assert_eq!(layout.content.left(), bar.left() + TRAFFIC_LIGHTS);
    assert_eq!(layout.content.right(), bar.right());
}

#[test]
fn narrow_caption_layout_has_no_content_caption_overlap() {
    for title_bar in [
        TitleBar {
            caption_buttons: true,
            ..TitleBar::default()
        },
        TitleBar {
            traffic_lights: true,
            caption_buttons: true,
            ..TitleBar::default()
        },
    ] {
        let bar = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(80.0, HEIGHT));
        let layout = title_bar.layout(bar);
        assert!(layout.content.width() <= 0.01);
        assert_eq!(
            layout.content.right(),
            layout.captions.expect("captions").left()
        );
    }
}

#[test]
fn window_action_names_round_trip_and_refuse_unknown() {
    for action in WindowAction::ALL {
        assert_eq!(WindowAction::parse(action.name()), Ok(action));
    }
    assert_eq!(
        WindowAction::parse("shrink"),
        Err("unknown window action `shrink` (minimize, maximize, restore, toggle, close)".into())
    );
}

#[test]
fn dpi_change_preserves_logical_window_size() {
    assert_eq!(dpi_scaled_size((1600, 1000), 96, 144), Some((2400, 1500)));
    assert_eq!(dpi_scaled_size((2400, 1500), 144, 96), Some((1600, 1000)));
    assert_eq!(dpi_scaled_size((1001, 777), 120, 192), Some((1602, 1243)));
    assert_eq!(dpi_scaled_size((1001, 777), 96, 96), Some((1001, 777)));
}

#[test]
fn dpi_change_refuses_zero_or_negative_inputs() {
    assert_eq!(dpi_scaled_size((1001, 777), 0, 96), None);
    assert_eq!(dpi_scaled_size((1001, 777), 96, 0), None);
    assert_eq!(dpi_scaled_size((0, 777), 96, 144), None);
    assert_eq!(dpi_scaled_size((1001, -1), 96, 144), None);
}

#[test]
fn caption_input_plugin_installs_once_per_context() {
    let ctx = egui::Context::default();
    let other = egui::Context::default();
    let key = egui::Id::NULL.with("camcraft-system-caption-installed");
    assert!(!ctx.data(|data| data.get_temp::<bool>(key).unwrap_or(false)));
    install(&ctx);
    install(&ctx);
    assert!(ctx.data(|data| data.get_temp::<bool>(key).unwrap_or(false)));
    assert!(!other.data(|data| data.get_temp::<bool>(key).unwrap_or(false)));
    install(&other);
    assert!(other.data(|data| data.get_temp::<bool>(key).unwrap_or(false)));
}
