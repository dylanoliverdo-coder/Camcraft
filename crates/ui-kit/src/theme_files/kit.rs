//! The SolidCraft kit's themes in CamCraft's token table (#5964). The
//! kit's built-in themes (`solidcraft_look::themes`) and its theme files
//! (`solidcraft-theme/1`) are read by the kit's own reader, which this
//! crate cannot see (the full kit stays out of `camcraft-ui-kit`, decision
//! 655): the shell installs the converted list and the file reader here
//! once, and this crate lists, resolves and publishes them. The kit's
//! palette fills the chrome; the CAM groups (viewport furniture, tool
//! drawings, overlays, verdict and warning inks) and the dense geometry
//! stay CamCraft's own, from the classic table of the theme's ground.
//! Provenance: our own registry over SolidCraft's public theme contract
//! (`crates/theme`, `crates/look`, used with the maintainers' permission,
//! decision 655); no HSMWorks material.

use std::sync::OnceLock;

use solidcraft_theme::Tokens as Sc;

use super::Theme;
use crate::contrast;
use crate::theme::{Tokens, from_solidcraft};

/// The kit's theme file format; a file in it is read by the kit's reader.
pub const KIT_FORMAT: &str = "solidcraft-theme/1";

/// One kit built-in theme: its kit id and name, CamCraft's table for it,
/// and the kit palette it resolved to (published to the kit controls).
#[derive(Clone, Debug, PartialEq)]
pub struct KitTheme {
    pub id: String,
    pub name: String,
    pub tokens: Tokens,
    pub kit: Sc,
}

/// The kit's file reader, as the shell installs it: the file's text and
/// its origin (for the refusal) to a theme, or a refusal by name.
pub type KitFileReader = fn(&str, &str) -> Result<Theme, String>;

struct Installed {
    themes: Vec<KitTheme>,
    read_file: KitFileReader,
}

static KIT: OnceLock<Installed> = OnceLock::new();

/// Install the kit's built-in themes and its file reader, once per
/// process; a later call finds them installed and does nothing.
pub fn install_kit(themes: impl FnOnce() -> Vec<KitTheme>, read_file: KitFileReader) {
    KIT.get_or_init(|| Installed { themes: themes(), read_file });
}

/// The kit's built-in themes in the kit's order; none before
/// [`install_kit`].
#[must_use]
pub fn kit_themes() -> &'static [KitTheme] {
    KIT.get().map_or(&[], |k| k.themes.as_slice())
}

/// The kit built-in theme with id `id`.
#[must_use]
pub fn kit_theme(id: &str) -> Option<&'static KitTheme> {
    kit_themes().iter().find(|k| k.id == id)
}

/// The kit palette of a kit built-in table: `None` for the two built-in
/// tables and for a theme file.
#[must_use]
pub fn kit_palette_of(t: &Tokens) -> Option<Sc> {
    if t.is_built_in() {
        return None;
    }
    kit_themes().iter().find(|k| k.tokens == *t).map(|k| k.kit)
}

/// CamCraft's table for a kit palette: the chrome from `sc`
/// (`from_solidcraft`), the CAM groups and the dense geometry from the
/// classic table of its ground, refused by name when its text cannot be
/// read (the same gate as a `camcraft-theme/1` file).
///
/// The viewport is a CAM surface, not chrome: its ground is the built-in
/// table's of the same ground (`Tokens::DARK` or `Tokens::LIGHT`), never
/// the kit theme's. The toolpath move, overlay and wire inks are two
/// fixed sets pinned at 3:1 against exactly those two grounds; on a kit
/// viewport (SolidCraft 95's teal) a rapid move read 1.3:1.
pub fn from_kit(sc: &Sc, origin: &str) -> Result<Tokens, String> {
    let dark = !contrast::light_ground(sc.panel);
    let base = if dark { Tokens::CLASSIC_DARK } else { Tokens::CLASSIC_LIGHT };
    let mut tokens = from_solidcraft(sc, base, dark);
    tokens.viewport = if dark { Tokens::DARK.viewport } else { Tokens::LIGHT.viewport };
    match contrast::readable(&tokens) {
        Some(why) => Err(format!("{origin}: {why}")),
        None => Ok(tokens),
    }
}

/// Read a `solidcraft-theme/1` file through the installed kit reader.
pub(super) fn read_kit_file(text: &str, origin: &str) -> Result<Theme, String> {
    match KIT.get() {
        Some(k) => (k.read_file)(text, origin),
        None => Err(format!(
            "{origin}: format \"{KIT_FORMAT}\" needs the kit's theme reader, which is not installed - refused whole"
        )),
    }
}
