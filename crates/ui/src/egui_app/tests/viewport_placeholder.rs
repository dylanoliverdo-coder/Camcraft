//! The shell harness's stand-in for the 3D pass (#5545). Provenance: our own test harness.

use super::{ShellUi, theme};
use egui::{ColorImage, TextureOptions};

/// The harness's stand-in for the 3D pass (#5545): the real pass clears to
/// the live theme's viewport ground, so the placeholder texture wears that
/// ground too, and follows a theme switch. A fixed dark colour here put
/// light-theme inks on a dark ground that no user ever sees.
pub(super) fn stand_in(sh: &mut ShellUi, ctx: &egui::Context) -> egui::TextureId {
    let ground = theme::current().viewport;
    let img = ColorImage::new([8, 8], vec![ground; 64]);
    match &mut sh.viewport_tex {
        Some(handle) if sh.viewport_ground != Some(ground) => handle.set(img, TextureOptions::NEAREST),
        Some(_) => {}
        None => sh.viewport_tex = Some(ctx.load_texture("egui-viewport", img, TextureOptions::NEAREST)),
    }
    sh.viewport_ground = Some(ground);
    sh.viewport_tex.as_ref().map(egui::TextureHandle::id).unwrap_or_default()
}
