//! Physical-pixel caption geometry published by the UI to a native host.
//!
//! The rectangle rule is half-open: the minimum edge is included and the
//! maximum edge is excluded.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `crates/ui-kit/src/window_chrome/caption.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). CamCraft removes SolidCraft's window
//! registry and platform hooks, and adds checked point/pixel conversions.

use egui::{Context, Pos2, Rect, ViewportId};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A rectangle in client-area physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl PxRect {
    #[must_use]
    pub const fn new(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    #[must_use]
    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.min_x && x < self.max_x && y >= self.min_y && y < self.max_y
    }

    /// Convert an egui rectangle to physical pixels, rounding its minimum
    /// outward down and its maximum outward up.
    pub fn from_points(rect: Rect, pixels_per_point: f32) -> Option<Self> {
        if !positive_scale(pixels_per_point) || !rect.is_finite() || !rect.is_positive() {
            return None;
        }
        Some(Self {
            min_x: to_pixel(rect.left(), pixels_per_point, true)?,
            min_y: to_pixel(rect.top(), pixels_per_point, true)?,
            max_x: to_pixel(rect.right(), pixels_per_point, false)?,
            max_y: to_pixel(rect.bottom(), pixels_per_point, false)?,
        })
    }

    /// Convert this physical-pixel rectangle back to egui points.
    pub fn to_points(self, pixels_per_point: f32) -> Option<Rect> {
        if !positive_scale(pixels_per_point) {
            return None;
        }
        let scale = f64::from(pixels_per_point);
        let point = |pixel: i32| {
            let value = f64::from(pixel) / scale;
            (value >= f64::from(f32::MIN) && value <= f64::from(f32::MAX)).then_some(value as f32)
        };
        Some(Rect::from_min_max(
            Pos2::new(point(self.min_x)?, point(self.min_y)?),
            Pos2::new(point(self.max_x)?, point(self.max_y)?),
        ))
    }
}

/// Convert a native physical-pixel pointer point to egui logical points.
pub fn physical_point_to_points(x: i32, y: i32, pixels_per_point: f32) -> Option<Pos2> {
    let rect = PxRect::new(x, y, x, y).to_points(pixels_per_point)?;
    Some(rect.min)
}

/// What the title bar contains at a client pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionHit {
    Drag,
    Client,
    MaximizeButton,
    Outside,
}

/// The caption regions from the last UI pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptionLayout {
    pub bar: PxRect,
    pub interactive: Vec<PxRect>,
    pub maximize: Option<PxRect>,
}

impl CaptionLayout {
    /// Resolve a caption hit by priority: outside, interactive control,
    /// maximize button, then bare drag space.
    #[must_use]
    pub fn hit(&self, x: i32, y: i32) -> CaptionHit {
        if !self.bar.contains(x, y) {
            CaptionHit::Outside
        } else if self.interactive.iter().any(|rect| rect.contains(x, y)) {
            CaptionHit::Client
        } else if self.maximize.is_some_and(|rect| rect.contains(x, y)) {
            CaptionHit::MaximizeButton
        } else {
            CaptionHit::Drag
        }
    }
}

const MAX_PENDING_CLICKS: usize = 4;

struct Window {
    id: u64,
    ui: Option<(Context, ViewportId)>,
    layout: Option<CaptionLayout>,
    pixels_per_point: f32,
    hooked: bool,
    maximize_pressed: bool,
    pointer: Option<(i32, i32)>,
    told: Option<(i32, i32)>,
    presses: Vec<(i32, i32)>,
    secondary_clicks: Vec<(i32, i32)>,
}

impl Window {
    fn new(id: u64) -> Self {
        Self {
            id,
            ui: None,
            layout: None,
            pixels_per_point: 1.0,
            hooked: false,
            maximize_pressed: false,
            pointer: None,
            told: None,
            presses: Vec::new(),
            secondary_clicks: Vec::new(),
        }
    }
}

static WINDOWS: Mutex<Vec<Window>> = Mutex::new(Vec::new());

fn windows() -> MutexGuard<'static, Vec<Window>> {
    WINDOWS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn report(window: u64, change: impl FnOnce(&mut Window) -> bool) {
    let ui = {
        let mut windows = windows();
        let Some(entry) = windows.iter_mut().find(|entry| entry.id == window) else {
            return;
        };
        if !change(entry) {
            return;
        }
        entry.ui.clone()
    };
    if let Some((ctx, viewport)) = ui {
        ctx.request_repaint_of(viewport);
    }
}

/// Publish the title bar laid out for `window` in this pass.
///
/// `None` means that this pass has no caption, for example in full-screen mode.
pub fn publish(
    window: u64,
    ctx: &Context,
    viewport: ViewportId,
    pixels_per_point: f32,
    layout: Option<CaptionLayout>,
) {
    let mut windows = windows();
    let entry = if let Some(entry) = windows.iter_mut().find(|entry| entry.id == window) {
        entry
    } else if layout.is_some() {
        windows.push(Window::new(window));
        let Some(entry) = windows.last_mut() else {
            return;
        };
        entry
    } else {
        return;
    };
    entry.ui = Some((ctx.clone(), viewport));
    if positive_scale(pixels_per_point) {
        entry.pixels_per_point = pixels_per_point;
    }
    entry.layout = layout;
}

/// Mark `window` as one whose native hit test is answered by the platform.
pub fn hooked(window: u64) {
    let mut windows = windows();
    if let Some(entry) = windows.iter_mut().find(|entry| entry.id == window) {
        entry.hooked = true;
    } else {
        let mut entry = Window::new(window);
        entry.hooked = true;
        windows.push(entry);
    }
}

#[must_use]
pub fn is_hooked(window: u64) -> bool {
    windows()
        .iter()
        .any(|entry| entry.id == window && entry.hooked)
}

/// The maximize button of `window` is pressed by the native system.
#[must_use]
pub fn maximize_pressed(window: u64) -> bool {
    windows()
        .iter()
        .any(|entry| entry.id == window && entry.maximize_pressed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PointerChange {
    Same,
    Moved((i32, i32)),
    Left,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Reported {
    pub pointer: PointerChange,
    pub pointer_at: Option<(i32, i32)>,
    pub presses: Vec<(i32, i32)>,
    pub secondary_clicks: Vec<(i32, i32)>,
    pub pixels_per_point: f32,
}

pub(super) fn take_reported(window: u64) -> Option<Reported> {
    let mut windows = windows();
    let entry = windows.iter_mut().find(|entry| entry.id == window)?;
    let pointer = match (entry.pointer, entry.told) {
        (now, told) if now == told => PointerChange::Same,
        (Some(at), _) => PointerChange::Moved(at),
        (None, _) => PointerChange::Left,
    };
    entry.told = entry.pointer;
    let reported = Reported {
        pointer,
        pointer_at: entry.pointer,
        presses: std::mem::take(&mut entry.presses),
        secondary_clicks: std::mem::take(&mut entry.secondary_clicks),
        pixels_per_point: entry.pixels_per_point,
    };
    let changed = reported.pointer != PointerChange::Same
        || !reported.presses.is_empty()
        || !reported.secondary_clicks.is_empty();
    (changed || reported.pointer_at.is_some()).then_some(reported)
}

/// The native hit at client pixel `(x, y)`.
#[must_use]
pub fn hit(window: u64, x: i32, y: i32) -> CaptionHit {
    windows()
        .iter()
        .find(|entry| entry.id == window)
        .and_then(|entry| entry.layout.as_ref())
        .map_or(CaptionHit::Outside, |layout| layout.hit(x, y))
}

/// The bar and maximize rectangle for the system title-bar query.
#[must_use]
pub fn title_bar(window: u64) -> Option<(PxRect, Option<PxRect>)> {
    windows()
        .iter()
        .find(|entry| entry.id == window)
        .and_then(|entry| entry.layout.as_ref())
        .map(|layout| (layout.bar, layout.maximize))
}

pub fn pointer(window: u64, at: Option<(i32, i32)>) {
    report(window, |entry| {
        let changed = entry.ui.is_some() && entry.pointer != at;
        if changed {
            entry.pointer = at;
        }
        changed
    });
}

pub fn set_maximize_pressed(window: u64, pressed: bool) -> bool {
    let mut was = false;
    report(window, |entry| {
        was = entry.maximize_pressed;
        entry.maximize_pressed = pressed;
        was != pressed
    });
    was
}

pub fn pressed(window: u64, x: i32, y: i32) {
    report(window, |entry| {
        let kept = entry.ui.is_some() && entry.presses.len() < MAX_PENDING_CLICKS;
        if kept {
            entry.presses.push((x, y));
        }
        kept
    });
}

pub fn secondary_click(window: u64, x: i32, y: i32) {
    report(window, |entry| {
        let kept = entry.ui.is_some() && entry.secondary_clicks.len() < MAX_PENDING_CLICKS;
        if kept {
            entry.secondary_clicks.push((x, y));
        }
        kept
    });
}

pub fn closed(window: u64) {
    windows().retain(|entry| entry.id != window);
}

fn positive_scale(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

fn to_pixel(point: f32, pixels_per_point: f32, round_down: bool) -> Option<i32> {
    let scaled = f64::from(point) * f64::from(pixels_per_point);
    let rounded = if round_down {
        scaled.floor()
    } else {
        scaled.ceil()
    };
    (rounded >= f64::from(i32::MIN) && rounded <= f64::from(i32::MAX)).then_some(rounded as i32)
}

#[cfg(test)]
mod tests;
