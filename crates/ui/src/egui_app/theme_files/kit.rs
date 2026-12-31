//! The kit's themes for the shell (#5964): the built-in themes of
//! SolidCraft's look (`solidcraft_look::themes`) and the kit's
//! `solidcraft-theme/1` reader (`solidcraft_ui_kit::theme_files`),
//! converted onto CamCraft's token table and installed into
//! `camcraft-ui-kit`, which cannot see the full kit (decision 655).
//! Provenance: our own glue over SolidCraft's public theme contract (used
//! with the maintainers' permission, decision 655); no HSMWorks material.

use camcraft_ui_kit::theme_files::{KitTheme, Theme, from_kit, install_kit, kit_themes};
use solidcraft_ui_kit::theme_files::{self as kit_files, ThemeFile};

/// Install the kit's built-in themes and its file reader, once per
/// process, and hand their ids to the document's theme law
/// (`camcraft_app::commands::theme`), so a pick and a stored preference
/// of a kit theme pass. Cheap after the first call; every theme read,
/// every pick and the preferences load call it first.
pub fn install() {
    install_kit(builtins, read_file);
    camcraft_app::commands::theme::install_builtins(|| kit_themes().iter().map(|k| k.id.clone()).collect());
}

/// The kit's built-in themes, in the kit's order. A theme that the kit's
/// reader or CamCraft's readability gate refuses is left out and logged by
/// name (the tests pin that none is: [`builtin_refusals`]).
fn builtins() -> Vec<KitTheme> {
    let (themes, refusals) = read_builtins();
    for why in refusals {
        tracing::error!("{why} - left out");
    }
    themes
}

/// Why each kit built-in theme that is left out was refused; empty when
/// every one is listed.
#[must_use]
pub fn builtin_refusals() -> Vec<String> {
    read_builtins().1
}

/// Each kit built-in theme read on its own, so that one refusal leaves out
/// that theme only, then sorted by the kit's `order`.
fn read_builtins() -> (Vec<KitTheme>, Vec<String>) {
    let mut read = Vec::new();
    let mut refusals = Vec::new();
    for &(id, text) in solidcraft_look::themes::BUILTIN {
        let origin = format!("built-in theme {id}");
        let file = without_icon_palette(text)
            .and_then(|(text, _)| with_colour_fixes(id, text))
            .and_then(|text| kit_files::read_builtin(&[(id, text.as_str())]))
            .and_then(|mut files| files.pop().ok_or_else(|| "no theme".to_owned()))
            .map_err(|why| format!("{origin}: {why}"));
        let order = serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|v| v.get("order").and_then(serde_json::Value::as_u64))
            .unwrap_or(u64::MAX);
        match file.and_then(|file| {
            let kit = kit_files::resolve(&file);
            from_kit(&kit, &origin).map(|tokens| KitTheme { id: file.id.clone(), name: file.name.clone(), tokens, kit })
        }) {
            Ok(theme) => read.push((order, theme)),
            Err(why) => refusals.push(why),
        }
    }
    read.sort_by_key(|(order, _)| *order);
    (read.into_iter().map(|(_, theme)| theme).collect(), refusals)
}

/// The top-level keys of the kit's format (what its reader and writer
/// know, and the built-ins' `order` and `provenance`).
const KIT_KEYS: [&str; 14] = [
    "format", "id", "name", "base", "requires", "colors", "radii", "borders", "icon_palette", "tabs", "options",
    "overlays", "order", "provenance",
];

/// A note for each top-level key the kit's format does not know: the
/// kit's reader passes over it, and CamCraft reports it, as the
/// `camcraft-theme/1` reader does (never silently dropped). A colour key
/// the kit does not know (a CAM colour such as `tool_ground`) is the kit
/// reader's refusal, by name: a kit file cannot carry CamCraft's groups.
fn unknown_keys(text: &str, origin: &str) -> Vec<String> {
    let Ok(serde_json::Value::Object(top)) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    top.keys()
        .filter(|k| !KIT_KEYS.contains(&k.as_str()))
        .map(|k| format!("{origin}: unknown top-level key \"{k}\" ignored (reported, not silently dropped)"))
        .collect()
}

/// The theme's text without its `icon_palette` tables (its own and its
/// overlays'), and whether it had one.
/// The kit checks that table against the installed SVG icon set, and
/// CamCraft installs none (it draws its own icons), so the kit would refuse
/// the whole theme; the table colours no CamCraft drawing.
fn without_icon_palette(text: &str) -> Result<(String, bool), String> {
    let mut value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("not a theme file: {e}"))?;
    let mut dropped = false;
    if let Some(top) = value.as_object_mut() {
        dropped |= top.remove("icon_palette").is_some();
        // An overlay can carry its own `icon_palette` table too.
        if let Some(serde_json::Value::Array(overlays)) = top.get_mut("overlays") {
            for overlay in overlays.iter_mut().filter_map(serde_json::Value::as_object_mut) {
                dropped |= overlay.remove("icon_palette").is_some();
            }
        }
    }
    if !dropped {
        return Ok((text.to_owned(), false));
    }
    serde_json::to_string(&value).map(|t| (t, true)).map_err(|e| e.to_string())
}

/// CamCraft's colour corrections of kit built-in themes that read under
/// its contrast floor (`camcraft_ui_kit::contrast::readable`), by theme id:
/// `(colour key, new value)` in the theme's `colors` table (#6623).
///
/// `solarized-light` as SolidCraft ships it: body text `#536970` reads
/// 4.27:1 on its panel header `#e3ddc9` (floor 4.5), and its accent
/// `#268bd2`, the selection stroke, reads 2.71:1 there (floor 3.0). The
/// darker text reads 4.9:1 and the darker accent 4.0:1, in the same hues.
///
/// The kit draws its primary button (each dialog OK, "New blank") from the
/// theme's `form_primary_fill` and `on_accent`, not from `accent`, so the
/// same fix must reach them (#5962): as shipped, `solarized-light` paints
/// white on `#268bd2` (3.68:1); on `#1f6fa8` white reads 5.3:1.
/// `solarized-dark` keeps its accent `#268bd2`, and the kit picks white ink
/// on it (3.68:1); black ink reads 5.8:1.
/// Remove an entry when the kit's own colours pass (the test
/// `every_kit_built_in_theme_is_listed_and_resolves_by_its_id` keeps each
/// built-in at the floor either way).
const KIT_COLOUR_FIXES: &[(&str, &[(&str, &str)])] = &[
    (
        "solarized-light",
        &[("text", "#4c5f66"), ("accent", "#1f6fa8"), ("form_primary", "#1f6fa8"), ("form_primary_fill", "#1f6fa8")],
    ),
    ("solarized-dark", &[("on_accent", "#000000")]),
];

/// The built-in theme's text with CamCraft's colour corrections for its id
/// ([`KIT_COLOUR_FIXES`]); the text unchanged for every other id. A theme
/// with a correction but no `colors` table is refused by name.
fn with_colour_fixes(id: &str, text: String) -> Result<String, String> {
    let Some((_, fixes)) = KIT_COLOUR_FIXES.iter().find(|(fix_id, _)| *fix_id == id) else {
        return Ok(text);
    };
    let mut value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("not a theme file: {e}"))?;
    let Some(colors) = value.get_mut("colors").and_then(serde_json::Value::as_object_mut) else {
        return Err("no colors table for CamCraft's contrast correction".to_owned());
    };
    for &(key, colour) in *fixes {
        colors.insert(key.to_owned(), serde_json::Value::String(colour.to_owned()));
    }
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

/// Read one `solidcraft-theme/1` file: the kit's parse and resolve (its
/// options at their defaults), then CamCraft's table for its palette.
fn read_file(text: &str, origin: &str) -> Result<Theme, String> {
    let (text, dropped) = without_icon_palette(text).map_err(|why| format!("{origin}: {why}"))?;
    let file: ThemeFile = kit_files::parse(&text).map_err(|why| format!("{origin}: {why}"))?;
    let tokens = from_kit(&kit_files::resolve(&file), origin)?;
    let mut notes = unknown_keys(&text, origin);
    if dropped {
        notes.push(format!("{origin}: icon_palette ignored - CamCraft draws its own icons, not the kit's SVG set"));
    }
    if !file.options.is_empty() || !file.overlays.is_empty() {
        notes.push(format!("{origin}: the theme's options are worn at their defaults"));
    }
    Ok(Theme { name: file.name, creator: String::new(), description: String::new(), tokens, notes })
}
