//! #5964: the built-in themes come from SolidCraft's look
//! (`solidcraft_look::themes`); the kit's palette fills the chrome and the
//! CAM groups stay CamCraft's own; `camcraft-theme/1` files keep loading
//! through CamCraft's reader (the converter), and `solidcraft-theme/1`
//! files load through the kit's. The two built-in tables are unchanged.
//! Provenance: our own tests over SolidCraft's public theme contract.

use std::path::Path;

use camcraft_ui::egui_app::theme::{self, Tokens, from_solidcraft};
use camcraft_ui::egui_app::theme_files as tf;
use egui::Color32;
use solidcraft_theme::Tokens as Sc;

fn kit() -> &'static [tf::KitTheme] {
    tf::install();
    tf::kit_themes()
}

#[test]
fn every_kit_built_in_theme_is_listed_and_resolves_by_its_id() {
    let themes = kit();
    // #6623: every kit built-in theme passes CamCraft's readability floor
    // and is listed, so no built-in can ship below it. `solarized-light`
    // passes with CamCraft's colour correction (its kit text reads 4.3:1 on
    // its panel header).
    let refused = tf::builtin_refusals();
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(themes.len(), solidcraft_look::themes::BUILTIN.len(), "every built-in theme is listed");
    for k in themes {
        assert_eq!(camcraft_ui_kit::contrast::readable(&k.tokens), None, "{}", k.id);
    }
    let solarized = themes.iter().find(|k| k.id == "solarized-light").expect("solarized-light is listed");
    assert_eq!(solarized.tokens.text, Color32::from_rgb(0x4c, 0x5f, 0x66), "the corrected body text");
    let mut cache = tf::Cache::new();
    for k in themes {
        assert!(!k.name.is_empty(), "{}", k.id);
        assert_eq!(themes.iter().filter(|o| o.id == k.id).count(), 1, "{} is unique", k.id);
        let (tokens, notes) =
            tf::resolve_source(&mut cache, tf::ThemeSource::Named(&k.id)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(tokens, k.tokens, "{}", k.id);
        assert!(notes.is_empty());
        assert!(!k.tokens.is_built_in(), "{} is not one of the two built-in tables", k.id);
        assert_eq!(tf::named_label(&k.id), k.name);
    }
    let err = tf::resolve_source(&mut cache, tf::ThemeSource::Named("no-such-theme")).unwrap_err();
    assert!(err.contains("no-such-theme"), "{err}");
}

/// The pixels of the two built-in tables do not move: they are still
/// SolidCraft's dark and light palettes over the classic tables.
#[test]
fn the_two_built_in_tables_are_unchanged() {
    let mut cache = tf::Cache::new();
    let dark = tf::resolve_source(&mut cache, tf::ThemeSource::Named("dark")).map(|(t, _)| t);
    let light = tf::resolve_source(&mut cache, tf::ThemeSource::Named("light")).map(|(t, _)| t);
    assert_eq!(dark, Ok(Tokens::DARK));
    assert_eq!(light, Ok(Tokens::LIGHT));
    assert_eq!(Tokens::DARK, from_solidcraft(&Sc::dark(), Tokens::CLASSIC_DARK, true));
    assert_eq!(Tokens::LIGHT, from_solidcraft(&Sc::light(), Tokens::CLASSIC_LIGHT, false));
    assert_eq!(tf::named_label("light"), "Light");
}

/// The kit gives the chrome; the CAM groups (viewport furniture, tool
/// drawings, overlays, warning inks) and the dense geometry come from the
/// classic table of the theme's ground, never from the theme.
#[test]
fn a_kit_theme_s_cam_groups_stay_camcraft_s() {
    for k in kit() {
        let light = camcraft_ui_kit::contrast::light_ground(k.kit.panel);
        let c = if light { Tokens::CLASSIC_LIGHT } else { Tokens::CLASSIC_DARK };
        let t = k.tokens;
        assert_eq!((t.ink, t.text, t.accent, t.border), (k.kit.panel, k.kit.text, k.kit.accent, k.kit.border), "{}", k.id);
        assert_eq!(
            (t.tool_ground, t.cube_label, t.overlay_panel, t.gcode_line, t.bad_ink, t.warn_ink, t.axis_x),
            (c.tool_ground, c.cube_label, c.overlay_panel, c.gcode_line, c.bad_ink, c.warn_ink, c.axis_x),
            "{}",
            k.id
        );
        assert_eq!((t.control_height, t.row_height), (c.control_height, c.row_height));
        let built_in = if light { Tokens::LIGHT } else { Tokens::DARK };
        assert_eq!(t.viewport, built_in.viewport, "{}: the viewport ground is not chrome", k.id);
    }
}

/// A kit theme wears the kit's own palette in the kit controls and the
/// menu bar; the built-in tables publish no custom palette.
#[test]
fn a_kit_theme_publishes_its_own_palette() {
    for k in kit() {
        theme::publish(&k.tokens);
        let custom = solidcraft_theme::custom().unwrap_or_else(|| panic!("{} publishes its palette", k.id));
        assert_eq!(custom.tokens, k.kit, "{}", k.id);
        assert_eq!(theme::app_bar(&k.tokens).fill, k.kit.app_bar, "{}", k.id);
        assert_eq!(theme::solidcraft_palette(&k.tokens), Some(k.kit));
    }
    theme::publish(&Tokens::DARK);
    assert_eq!(solidcraft_theme::custom(), None);
}

/// Every committed theme file still loads (the converter of
/// `camcraft-theme/1`), and every one clears the readability gate.
#[test]
fn every_committed_theme_file_keeps_loading() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes");
    let (files, notes) = tf::discover(&dir);
    assert!(notes.is_empty(), "{notes:?}");
    assert!(files.len() >= 2, "{files:?}");
    for path in files {
        let theme = tf::load(&path).unwrap_or_else(|e| panic!("{e}"));
        assert!(!theme.name.is_empty());
        assert_eq!(camcraft_ui_kit::contrast::readable(&theme.tokens), None);
    }
}

/// A hand-made old-format file: chrome, a CAM colour and a geometry row
/// land by name, every key it leaves out is its base's, and an unknown
/// top-level key is reported, not dropped.
#[test]
fn a_hand_made_camcraft_theme_file_keeps_loading() {
    let text = r##"{
        "format": "camcraft-theme/1",
        "descriptor": { "name": "Old Shop", "creator": "a user" },
        "base": "light",
        "colors": { "accent": "#1F6A3A", "tool_ground": "#E0E4E8" },
        "geometry": { "row_height": 22 },
        "comment": "kept from an older build"
    }"##;
    let theme = tf::parse_text(text, "old-shop.json").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(theme.name, "Old Shop");
    assert_eq!(theme.creator, "a user");
    let t = theme.tokens;
    assert_eq!(t.accent, Color32::from_rgb(0x1F, 0x6A, 0x3A));
    assert_eq!(t.tool_ground, Color32::from_rgb(0xE0, 0xE4, 0xE8));
    assert!((t.row_height - 22.0).abs() < f32::EPSILON);
    assert_eq!((t.ink, t.text, t.border), (Tokens::LIGHT.ink, Tokens::LIGHT.text, Tokens::LIGHT.border));
    assert_eq!(t.cube_label, Tokens::LIGHT.cube_label);
    assert!(theme.notes.iter().any(|n| n.contains("\"comment\"")), "{:?}", theme.notes);
}

/// A `solidcraft-theme/1` file loads through the kit's reader into the
/// same table as the kit theme it spells; a broken one refuses by name.
#[test]
fn a_solidcraft_theme_file_loads_through_the_kit_reader() {
    let themes = kit();
    // A file without per-tab surfaces: a user's file that names a tab the
    // host lacks refuses (the kit's rule), so take one that names none.
    let Some(&(id, text)) = solidcraft_look::themes::BUILTIN.iter().find(|(_, text)| !text.contains("\"tabs\"")) else {
        panic!("the kit ships a built-in theme without tabs");
    };
    let theme = tf::parse_text(text, "kit.json").unwrap_or_else(|e| panic!("{e}"));
    let Some(k) = themes.iter().find(|k| k.id == id) else { panic!("{id} is listed") };
    assert_eq!(theme.tokens, k.tokens);
    assert_eq!(theme.name, k.name);
    let err = tf::parse_text(r#"{"format": "solidcraft-theme/1"}"#, "broken.json").unwrap_err();
    assert!(err.starts_with("broken.json: "), "{err}");
}

/// A `solidcraft-theme/1` file cannot carry CamCraft's CAM groups: a CAM
/// colour key is refused by the kit's reader, by name. A top-level key the
/// kit's format does not know is reported in a note, never silently
/// dropped (as in a `camcraft-theme/1` file).
#[test]
fn a_solidcraft_theme_file_refuses_a_cam_colour_and_reports_a_stranger_key() {
    tf::install();
    let cam = r##"{"format": "solidcraft-theme/1", "name": "Shop", "base": "dark", "colors": {"tool_ground": "#202020"}}"##;
    let err = tf::parse_text(cam, "shop.json").unwrap_err();
    assert!(err.starts_with("shop.json: ") && err.contains("tool_ground"), "{err}");
    let stranger = r##"{"format": "solidcraft-theme/1", "name": "Shop", "base": "dark", "comment": "mine"}"##;
    let theme = tf::parse_text(stranger, "shop.json").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(theme.name, "Shop");
    assert!(theme.notes.iter().any(|n| n.contains("\"comment\"")), "{:?}", theme.notes);
    assert_eq!(theme.tokens.viewport, Tokens::DARK.viewport, "the viewport ground stays the built-in one");
}
