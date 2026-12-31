#![allow(unsafe_code)]

//! Win32 caption and sizing helpers for the custom application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0).

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ScreenToClient,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTMAXBUTTON, HTRIGHT, HTTOP,
    HTTOPLEFT, HTTOPRIGHT, IsIconic, IsZoomed, SM_CXPADDEDBORDER, SM_CXSIZEFRAME, TITLEBARINFOEX,
    WINDOWPLACEMENT, WS_THICKFRAME,
};

use camcraft_ui_kit::window_chrome::caption::{self, CaptionHit, PxRect};

use super::frame::window_id;
use super::hit::{AutoHideEdges, framed_dimensions, resize_border_px, resize_hit, shrink_for_auto_hide};

pub(super) fn screen_point(lparam: LPARAM) -> (i32, i32) {
    (
        i32::from(lparam as u16 as i16),
        i32::from((lparam >> 16) as u16 as i16),
    )
}

pub(super) fn client_point(hwnd: HWND, x: i32, y: i32) -> Option<(i32, i32)> {
    let mut point = POINT { x, y };
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the live window that delivered this message; both
    // output pointers are valid and live for the call.
    let known =
        unsafe { ScreenToClient(hwnd, &mut point) != 0 && GetClientRect(hwnd, &mut client) != 0 };
    (known && point.x >= 0 && point.y >= 0 && point.x < client.right && point.y < client.bottom)
        .then_some((point.x, point.y))
}

pub(super) fn report_press(hwnd: HWND, lparam: LPARAM) {
    let (x, y) = screen_point(lparam);
    if let Some((x, y)) = client_point(hwnd, x, y) {
        caption::pressed(window_id(hwnd), x, y);
    }
}

pub(super) fn watch_for_leave(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    // SAFETY: a complete TRACKMOUSEEVENT for the live window.
    unsafe {
        TrackMouseEvent(&mut track);
    }
}

pub(super) fn report_title_bar(hwnd: HWND, info: &mut TITLEBARINFOEX) {
    let Some((bar, Some(maximize))) = caption::title_bar(window_id(hwnd)) else {
        return;
    };
    let screen = |rect: PxRect| {
        let mut first = POINT {
            x: rect.min_x,
            y: rect.min_y,
        };
        let mut last = POINT {
            x: rect.max_x,
            y: rect.max_y,
        };
        // SAFETY: `hwnd` is the live window; the two points are valid for
        // the call, and a failed conversion keeps their initialized values.
        unsafe {
            ClientToScreen(hwnd, &mut first);
            ClientToScreen(hwnd, &mut last);
        }
        RECT {
            left: first.x,
            top: first.y,
            right: last.x,
            bottom: last.y,
        }
    };
    let width = i64::from(maximize.max_x) - i64::from(maximize.min_x);
    let beside = |offset: i64| {
        let pixel = |value: i32| (i64::from(value) + offset).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        PxRect::new(
            pixel(maximize.min_x),
            maximize.min_y,
            pixel(maximize.max_x),
            maximize.max_y,
        )
    };
    info.rcTitleBar = screen(bar);
    info.rgrect[2] = screen(beside(-width));
    info.rgrect[3] = screen(maximize);
    info.rgrect[5] = screen(beside(width));
}

pub(super) fn caption_code(hit: CaptionHit) -> Option<u32> {
    match hit {
        CaptionHit::Drag => Some(HTCAPTION),
        CaptionHit::MaximizeButton => Some(HTMAXBUTTON),
        CaptionHit::Client | CaptionHit::Outside => None,
    }
}

pub(super) fn framed_size(
    client: Option<(i32, i32)>,
    frame: Option<(i32, i32, i32)>,
) -> Option<SIZE> {
    framed_dimensions(client, frame).map(|(cx, cy)| SIZE { cx, cy })
}

pub(super) fn side_frame(hwnd: HWND, dpi: u32) -> Option<(i32, i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 100,
        bottom: 100,
    };
    // SAFETY: `hwnd` is a live window; `rect` is a valid output RECT and
    // the style values come from that window.
    let ok = unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        AdjustWindowRectExForDpi(&mut rect, style, 0, ex_style, dpi)
    };
    if ok == 0 {
        return None;
    }
    Some((
        rect.left.checked_neg()?,
        rect.right.checked_sub(100)?,
        rect.bottom.checked_sub(100)?,
    ))
}

pub(super) fn leave_auto_hide_taskbar_reachable(hwnd: HWND, client: &mut RECT) {
    // SAFETY: `hwnd` is the live window that delivered the message; both
    // queries only read its state.
    let (zoomed, monitor) = unsafe {
        (
            IsZoomed(hwnd) != 0,
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
        )
    };
    if !zoomed || monitor.is_null() {
        return;
    }
    // SAFETY: MONITORINFO contains only plain Win32 fields and is initialized
    // with its size before it is passed to GetMonitorInfoW.
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    // SAFETY: `monitor` is the non-null handle returned above and `info` is
    // a valid output with the required size.
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    let auto_hide = |edge| unsafe {
        // SAFETY: APPBARDATA contains only plain Win32 fields; size and edge
        // are set, and the initialized data is valid for SHAppBarMessage.
        let mut data: APPBARDATA = std::mem::zeroed();
        data.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        data.uEdge = edge;
        data.rc = info.rcMonitor;
        SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut data) != 0
    };
    let edges = AutoHideEdges {
        left: auto_hide(ABE_LEFT),
        top: auto_hide(ABE_TOP),
        right: auto_hide(ABE_RIGHT),
        bottom: auto_hide(ABE_BOTTOM),
    };
    let (left, top, right, bottom) = shrink_for_auto_hide(
        (client.left, client.top, client.right, client.bottom),
        edges,
    );
    *client = RECT {
        left,
        top,
        right,
        bottom,
    };
}

pub(super) fn resizable(hwnd: HWND) -> bool {
    // SAFETY: `hwnd` is the live window; these calls only read its style and
    // minimized/maximized state.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        style & WS_THICKFRAME != 0 && IsZoomed(hwnd) == 0 && IsIconic(hwnd) == 0
    }
}

pub(super) fn snapped(hwnd: HWND) -> bool {
    let mut window = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the live window; the initialized placement and
    // window RECT are writable for the duration of both calls.
    let normal = unsafe {
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) == 0 || GetWindowRect(hwnd, &mut window) == 0 {
            return false;
        }
        placement.rcNormalPosition
    };
    differs_in_size(window, normal)
}

fn differs_in_size(first: RECT, second: RECT) -> bool {
    let size = |rect: RECT| {
        (rect.right.checked_sub(rect.left), rect.bottom.checked_sub(rect.top))
    };
    size(first) != size(second)
}

pub(super) fn client_size(hwnd: HWND) -> Option<(i32, i32)> {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the live window and `rect` is a valid output RECT.
    if unsafe { GetClientRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    Some((rect.right.checked_sub(rect.left)?, rect.bottom.checked_sub(rect.top)?))
}

fn border_px(hwnd: HWND) -> f32 {
    // SAFETY: `hwnd` is the live window; these queries only read its DPI and
    // the system metrics for that DPI.
    let (dpi, metric) = unsafe {
        let dpi = GetDpiForWindow(hwnd);
        (
            dpi,
            GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi)
                .saturating_add(GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)),
        )
    };
    let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
    if metric > 0 {
        metric as f32
    } else {
        resize_border_px(scale)
    }
}

pub(super) fn border_hit(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    if !resizable(hwnd) {
        return None;
    }
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the live window and `rect` is a valid output RECT.
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return None;
    }
    border_hit_code(rect, x, y, border_px(hwnd))
}

pub(super) fn border_hit_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    corner_code(rect, x, y, edge).or_else(|| top_border_code(rect, x, y, edge))
}

fn top_border_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    if (i64::from(y) - i64::from(rect.top)) as f32 >= edge {
        return None;
    }
    let window = egui::Rect::from_min_max(
        egui::pos2(rect.left as f32, rect.top as f32),
        egui::pos2(rect.right as f32, rect.bottom as f32),
    );
    resize_hit(window, egui::pos2(x as f32, y as f32), edge).map(hit_code)
}

fn corner_code(rect: RECT, x: i32, y: i32, edge: f32) -> Option<u32> {
    use egui::ResizeDirection::{NorthEast, NorthWest, SouthEast, SouthWest};
    let window = egui::Rect::from_min_max(
        egui::pos2(rect.left as f32, rect.top as f32),
        egui::pos2(rect.right as f32, rect.bottom as f32),
    );
    match resize_hit(window, egui::pos2(x as f32, y as f32), edge)? {
        direction @ (NorthWest | NorthEast | SouthWest | SouthEast) => Some(hit_code(direction)),
        _ => None,
    }
}

fn hit_code(direction: egui::ResizeDirection) -> u32 {
    use egui::ResizeDirection::*;
    match direction {
        North => HTTOP,
        South => HTBOTTOM,
        West => HTLEFT,
        East => HTRIGHT,
        NorthWest => HTTOPLEFT,
        NorthEast => HTTOPRIGHT,
        SouthWest => HTBOTTOMLEFT,
        SouthEast => HTBOTTOMRIGHT,
    }
}
