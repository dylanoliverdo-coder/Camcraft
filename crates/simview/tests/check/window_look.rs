//! #9456: the look of the window: SolidCraft's palettes and fonts, for the
//! theme of the system. Run with
//! `cargo test -p camcraft-simview --features window`.
//!
//! Gate map: covers camcraft-simview src/window/look.rs.
//!
//! Provenance: our own tests over the public palettes of `solidcraft-theme`.

use camcraft_simview::window::look;
use egui::{FontFamily, TextStyle, Theme};
use solidcraft_theme::Tokens;

/// One empty frame on a system that has `theme`.
fn frame(ctx: &egui::Context, theme: Option<Theme>) {
    let mut out = ctx.run_ui(egui::RawInput { system_theme: theme, ..Default::default() }, |_| {});
    out.textures_delta.clear();
}

#[test]
fn the_window_wears_the_palette_of_the_theme_of_the_system() {
    let ctx = egui::Context::default();
    look::install(&ctx);
    // Each change while the window is open, and dark when none is named.
    let (light, dark) = (Tokens::light(), Tokens::dark());
    for (theme, t) in [(Some(Theme::Light), light), (Some(Theme::Dark), dark), (Some(Theme::Light), light), (None, dark)] {
        frame(&ctx, theme);
        let v = ctx.global_style().visuals.clone();
        assert_eq!((v.dark_mode, v.panel_fill, v.extreme_bg_color), (theme != Some(Theme::Light), t.panel, t.field), "{theme:?}");
        assert_eq!((v.text_color(), look::view_ground(&v)), (t.text, t.viewport_top), "{theme:?}");
        // The window paints a selected row with the fill of a selection.
        assert_eq!(v.selection.bg_fill, t.accent_soft, "{theme:?}: the ground of a selected row");
    }
}

#[test]
fn each_text_is_in_the_fonts_and_the_sizes_of_the_look() {
    let ctx = egui::Context::default();
    look::install(&ctx);
    frame(&ctx, None);
    let faces = |family: &FontFamily| ctx.fonts(|f| f.definitions().families[family].clone());
    assert_eq!(faces(&FontFamily::Proportional)[0], "plex-sans");
    assert_eq!(faces(&FontFamily::Monospace)[0], "plex-mono");
    // Each theme has the sizes of its own palette.
    for (theme, t) in [(Theme::Light, Tokens::light()), (Theme::Dark, Tokens::dark())] {
        let style = ctx.style_of(theme);
        let size = |name: TextStyle| style.text_styles[&name].size;
        let sizes = [size(TextStyle::Body), size(TextStyle::Button), size(TextStyle::Monospace), size(TextStyle::Small), size(TextStyle::Heading)];
        assert_eq!(sizes, [t.font_body, t.font_body, t.font_body, t.font_small, t.font_heading], "{theme:?}");
    }
}
