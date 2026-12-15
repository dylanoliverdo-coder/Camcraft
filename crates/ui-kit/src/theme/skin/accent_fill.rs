//! The fill under text on the accent (#5546): the built-in tables' passing
//! fills for the open operation tab, the Donate pill and an accent button.
//! Provenance: our own colours, checked with the WCAG 2.x contrast formula
//! (1.4.3 AA, 4.5:1); no HSMWorks material.

use egui::Color32;

use super::super::Tokens;

/// The dark accent (#3A88EE) darkened toward black until the app bar's
/// #E6EAF2 label reads 4.5:1 on it even fully hovered (the kit lifts a
/// hovered pill 8 % toward its label): 5.31:1 at rest, 4.55:1 hovered;
/// white reads 6.40:1.
const DARK_FILL: Color32 = Color32::from_rgb(0x29, 0x5F, 0xA6);
/// The light accent (#2678DA), the same way: #E6EAF2 reads 5.30:1 at
/// rest and 4.56:1 hovered; white reads 6.39:1.
const LIGHT_FILL: Color32 = Color32::from_rgb(0x1E, 0x5F, 0xAC);

impl Tokens {
    /// The fill to paint under text on the accent. A built-in table gets
    /// its passing fill, chosen by the ground as `on_accent` chooses its
    /// ink, so fill and ink never come from different palettes. A theme
    /// file keeps its own accent, where `on_accent` is `contrast::on_fill`.
    #[must_use]
    pub fn accent_fill(&self) -> Color32 {
        if !self.is_built_in() {
            self.accent
        } else if crate::contrast::light_ground(self.ink) {
            LIGHT_FILL
        } else {
            DARK_FILL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{BODY, ratio};
    use crate::theme::{app_bar, on_accent};

    /// Both inks that sit on the fill read 4.5:1: `on_accent` (the op tab,
    /// an accent button) and the app bar's text (the kit paints the Donate
    /// pill's label in it), also on the 8 % hover lift toward that text.
    #[test]
    fn the_built_in_accent_fill_carries_body_text() {
        for t in [Tokens::DARK, Tokens::LIGHT] {
            let fill = t.accent_fill();
            let bar = app_bar(&t).text;
            assert!(ratio(on_accent(&t), fill) >= BODY, "on_accent on {fill:?}");
            assert!(ratio(bar, fill) >= BODY, "app bar text on {fill:?}");
            assert!(ratio(bar, fill.lerp_to_gamma(bar, 0.08)) >= BODY, "app bar text on hovered {fill:?}");
        }
    }

    #[test]
    fn a_theme_file_keeps_its_own_accent_as_the_fill() {
        let mut file = Tokens::DARK;
        file.accent = Color32::from_rgb(200, 90, 40);
        assert_eq!(file.accent_fill(), file.accent);
        assert!(ratio(on_accent(&file), file.accent_fill()) >= BODY);
    }
}
