//! The look of the window (#9456): SolidCraft's dark and light palettes and
//! its interface fonts, which are also the look of CamCraft.
//! Provenance: our own glue over the public API of `solidcraft-theme` and
//! `solidcraft-look`; the licence record is `RECOMMENDED.md`, #655.

use egui::{Color32, Context, FontId, TextStyle, Theme, ThemePreference, Visuals};
use solidcraft_theme::Tokens;

use crate::check::report::Kind;

/// Give `ctx` the look, for the dark and for the light theme. The window
/// then follows the theme of the system, dark when the system names none.
pub fn install(ctx: &Context) {
    for dark in [false, true] {
        // Both calls style the active theme only, so each theme gets its turn.
        solidcraft_theme::set_dark(dark);
        solidcraft_theme::apply(ctx);
        solidcraft_look::fonts::install(ctx);
    }
    // Each theme takes the sizes of its own palette.
    for (theme, t) in [(Theme::Light, Tokens::light()), (Theme::Dark, Tokens::dark())] {
        ctx.style_mut_of(theme, |style| {
            for (name, font) in [
                (TextStyle::Body, FontId::proportional(t.font_body)),
                (TextStyle::Button, FontId::proportional(t.font_body)),
                (TextStyle::Small, FontId::proportional(t.font_small)),
                (TextStyle::Monospace, FontId::monospace(t.font_body)),
            ] {
                style.text_styles.insert(name, font);
            }
            if let Some(heading) = style.text_styles.get_mut(&TextStyle::Heading) {
                heading.size = t.font_heading;
            }
        });
    }
    // `apply` holds the window on one theme: give it back to the system.
    ctx.set_theme(ThemePreference::System);
}

/// The palette of the theme that `visuals` draws.
fn palette(visuals: &Visuals) -> Tokens {
    if visuals.dark_mode { Tokens::dark() } else { Tokens::light() }
}

/// The colour of a kind. Each reads at 4.5:1 (WCAG 2.x) on the panels and
/// on the fields: the palette's plain warning does not on the light ones.
pub(super) fn ink(visuals: &Visuals, kind: Kind) -> Color32 {
    let t = palette(visuals);
    match kind {
        Kind::Fail => t.form_error,
        Kind::NotJudged => t.surface_ink,
        Kind::Pass => visuals.text_color(),
        Kind::Note => t.text_dim,
    }
}

/// The colour of each text on a selected row.
pub(super) fn on_selection(visuals: &Visuals) -> Color32 {
    palette(visuals).selected_ink
}

/// The ground of the 3D view.
#[must_use]
pub fn view_ground(visuals: &Visuals) -> Color32 {
    palette(visuals).viewport_top
}
