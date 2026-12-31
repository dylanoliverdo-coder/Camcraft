//! Platform gate for the custom native application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). CamCraft keeps one main-window frame and
//! omits SolidCraft's class icon, pop-out registry, smooth-drag preference, and
//! off-screen recovery.

use egui_wgpu::wgpu;
use winit::window::{Window, WindowAttributes};

use crate::egui_app::gpu::GpuPick;

#[cfg(target_os = "windows")]
mod frame;
#[cfg(target_os = "windows")]
mod helpers;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod hit;

pub(super) fn prepare(attributes: WindowAttributes, pick: GpuPick) -> (WindowAttributes, bool) {
    // The hook is useful without the egui bar: keep the system decorations
    // until a later stage can draw and answer the caption. The hook only
    // answers caption messages when that stage publishes geometry.
    let hook = cfg!(target_os = "windows") && !matches!(pick, GpuPick::Prefer(wgpu::Backend::Gl));
    (attributes, hook)
}

pub(super) fn install(window: &Window) -> bool {
    #[cfg(target_os = "windows")]
    {
        frame::install(window)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = window;
        false
    }
}

pub(super) fn fallback_for_gl(window: &Window, custom: bool, gl: bool) -> bool {
    let keep = keep_hook(custom, gl);
    if custom && !keep {
        #[cfg(target_os = "windows")]
        {
            frame::uninstall(window);
            window.set_decorations(true);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = window;
    keep
}

fn keep_hook(custom: bool, gl: bool) -> bool {
    custom && !gl
}

/// A saved WNDPROC can only be restored when nothing has replaced ours.
#[cfg(any(target_os = "windows", test))]
fn owned_previous(current: isize, ours: isize, saved: isize) -> Option<isize> {
    (current == ours && saved != 0 && saved != ours).then_some(saved)
}

#[cfg(test)]
mod tests;
