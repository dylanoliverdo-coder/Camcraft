#![allow(unsafe_code)]

//! One Windows window procedure for the custom application frame.
//!
//! Provenance: adapted with recorded permission from SolidCraft
//! `apps/solidcraft/src/native_frame.rs` at
//! `f6c96216790db2919f160f531981975550bf5c6c`, under Apache-2.0
//! (SolidCraft is MIT OR Apache-2.0). CamCraft keeps the main-window frame,
//! caption hit test, snapping, DPI scaling, and auto-hide taskbar adjustment.

use std::sync::{Mutex, MutexGuard, PoisonError};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, SIZE, WPARAM};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetWindowLongPtrW, GetWindowThreadProcessId,
    HTCAPTION, HTCLIENT, HTMAXBUTTON, IsZoomed, NCCALCSIZE_PARAMS, SW_MAXIMIZE, SW_RESTORE,
    SetWindowLongPtrW, ShowWindow, TITLEBARINFOEX, WM_GETDPISCALEDSIZE, WM_GETTITLEBARINFOEX,
    WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_NCMBUTTONDBLCLK, WM_NCMBUTTONDOWN, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
    WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP, WM_NCXBUTTONDBLCLK, WM_NCXBUTTONDOWN,
    WNDPROC,
};

use camcraft_ui_kit::window_chrome::caption;

use super::owned_previous;
use super::helpers::{
    border_hit, caption_code, client_point, framed_size, leave_auto_hide_taskbar_reachable,
    report_press, report_title_bar, resizable, screen_point, side_frame, snapped, watch_for_leave,
};

static PREVIOUS: Mutex<Vec<(u64, isize)>> = Mutex::new(Vec::new());

fn replaced() -> MutexGuard<'static, Vec<(u64, isize)>> {
    PREVIOUS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn install(window: &winit::window::Window) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return false;
    };
    attach(window.hwnd.get() as HWND)
}

pub(super) fn uninstall(window: &winit::window::Window) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let hwnd = window.hwnd.get() as HWND;
    let id = window_id(hwnd);
    if restore(hwnd) {
        replaced().retain(|(known, _)| *known != id);
    }
    // A later subclass can still forward to us. Keep the saved procedure
    // until WM_NCDESTROY in that case, but stop reporting input to egui now.
    caption::closed(id);
}

pub(super) fn window_id(hwnd: HWND) -> u64 {
    hwnd as usize as u64
}

fn attach(hwnd: HWND) -> bool {
    let ours = caption_proc as *const () as isize;
    // SAFETY: `hwnd` came from a live winit window; these calls only read its
    // thread and current procedure, using a null output parameter for the PID.
    let (thread, current) = unsafe {
        (
            GetWindowThreadProcessId(hwnd, std::ptr::null_mut()),
            GetWindowLongPtrW(hwnd, GWLP_WNDPROC),
        )
    };
    // SAFETY: GetCurrentThreadId has no parameters or invalid return value.
    if current == 0 || thread == 0 || thread != unsafe { GetCurrentThreadId() } {
        return false;
    }
    let id = window_id(hwnd);
    if current == ours {
        if previous_address(hwnd) == 0 {
            return false;
        }
    } else {
        {
            let mut entries = replaced();
            entries.retain(|(known, _)| *known != id);
            entries.push((id, current));
        }
        // SAFETY: `hwnd` is a live window owned by this thread; `ours` is
        // the `caption_proc` function with the exact Win32 WNDPROC ABI.
        let previous = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, ours) };
        let mut entries = replaced();
        if previous == 0 {
            entries.retain(|(known, _)| *known != id);
            return false;
        }
        if let Some(entry) = entries.iter_mut().find(|(known, _)| *known == id) {
            entry.1 = previous;
        }
    }
    caption::hooked(id);
    true
}

fn restorable(hwnd: HWND) -> Option<isize> {
    // SAFETY: `hwnd` is a live window from winit, or the window delivering
    // WM_NCDESTROY; this call only reads its current WNDPROC.
    let current = unsafe { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) };
    owned_previous(current, caption_proc as *const () as isize, previous_address(hwnd))
}

fn restore(hwnd: HWND) -> bool {
    let Some(previous) = restorable(hwnd) else {
        return false;
    };
    // SAFETY: `hwnd` is the live window from winit (or delivering
    // WM_NCDESTROY); `restorable` checked that our hook is current and
    // `previous` is the nonzero procedure saved by `attach`.
    let current = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, previous) };
    current == caption_proc as *const () as isize
}

fn previous_address(hwnd: HWND) -> isize {
    let id = window_id(hwnd);
    replaced()
        .iter()
        .find(|(known, _)| *known == id)
        .map_or(0, |(_, address)| *address)
}

fn previous(hwnd: HWND) -> WNDPROC {
    let address = previous_address(hwnd);
    // SAFETY: `attach` saved this nonzero WNDPROC from the live window; the
    // address is retained while a later subclass may forward messages to us.
    (address != 0).then(|| unsafe {
        std::mem::transmute::<isize, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>(
            address,
        )
    })
}

pub(super) fn message_pointer<T>(value: LPARAM) -> Option<*mut T> {
    let pointer = value as usize as *mut T;
    (!pointer.is_null() && pointer.is_aligned()).then_some(pointer)
}

unsafe extern "system" fn caption_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let previous = previous(hwnd);
    // SAFETY: Win32 gives this live HWND and message data; `previous` is the
    // saved WNDPROC if present, otherwise DefWindowProcW is the system fallback.
    let call_previous = || unsafe {
        if previous.is_some() {
            CallWindowProcW(previous, hwnd, message, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
    };
    let id = window_id(hwnd);
    match message {
        WM_NCHITTEST => {
            let default = call_previous();
            let (x, y) = screen_point(lparam);
            if let Some(border) = border_hit(hwnd, x, y) {
                return border as LRESULT;
            }
            if default != HTCLIENT as LRESULT {
                return default;
            }
            client_point(hwnd, x, y)
                .and_then(|(x, y)| caption_code(caption::hit(id, x, y)))
                .map_or(default, |code| code as LRESULT)
        }
        WM_NCMOUSEMOVE => {
            let result = call_previous();
            let (x, y) = screen_point(lparam);
            caption::pointer(id, client_point(hwnd, x, y));
            watch_for_leave(hwnd);
            if wparam != HTMAXBUTTON as WPARAM {
                caption::set_maximize_pressed(id, false);
            }
            result
        }
        WM_MOUSEMOVE | WM_NCMOUSELEAVE => {
            caption::pointer(id, None);
            caption::set_maximize_pressed(id, false);
            call_previous()
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam == HTMAXBUTTON as WPARAM => {
            if caption::title_bar(id).is_some_and(|(_, maximize)| maximize.is_some()) {
                report_press(hwnd, lparam);
                caption::set_maximize_pressed(id, true);
                0
            } else {
                call_previous()
            }
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK | WM_NCMBUTTONDOWN | WM_NCMBUTTONDBLCLK
        | WM_NCXBUTTONDOWN | WM_NCXBUTTONDBLCLK => {
            if wparam == HTCAPTION as WPARAM {
                report_press(hwnd, lparam);
            }
            call_previous()
        }
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as WPARAM => {
            if caption::title_bar(id).is_some_and(|(_, maximize)| maximize.is_some()) {
                if caption::set_maximize_pressed(id, false) {
                    // SAFETY: `hwnd` is the live window that delivered this
                    // message; both calls are valid for that window.
                    unsafe {
                        ShowWindow(
                            hwnd,
                            if IsZoomed(hwnd) != 0 {
                                SW_RESTORE
                            } else {
                                SW_MAXIMIZE
                            },
                        );
                    }
                }
                0
            } else {
                call_previous()
            }
        }
        WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK if wparam == HTCAPTION as WPARAM => {
            if caption::title_bar(id).is_some() {
                0
            } else {
                call_previous()
            }
        }
        WM_NCRBUTTONUP if wparam == HTCAPTION as WPARAM => {
            if caption::title_bar(id).is_some() {
                let (x, y) = screen_point(lparam);
                if let Some((x, y)) = client_point(hwnd, x, y) {
                    caption::secondary_click(id, x, y);
                }
                0
            } else {
                call_previous()
            }
        }
        WM_GETTITLEBARINFOEX => {
            let result = call_previous();
            // SAFETY: Win32 supplies a writable TITLEBARINFOEX pointer for
            // this message; reject null/misaligned pointers and a too-small
            // declared structure before accessing its fields.
            if let Some(info) = unsafe { message_pointer::<TITLEBARINFOEX>(lparam).and_then(|p| p.as_mut()) }
                && info.cbSize as usize >= std::mem::size_of::<TITLEBARINFOEX>()
            {
                report_title_bar(hwnd, info);
            }
            result
        }
        WM_GETDPISCALEDSIZE => {
            let dpi = wparam as u32;
            // SAFETY: Win32 supplies a writable SIZE pointer for this
            // message and guarantees its size; reject null/misaligned pointers.
            match (
                resizable(hwnd) && !snapped(hwnd),
                super::helpers::client_size(hwnd),
                unsafe { message_pointer::<SIZE>(lparam).and_then(|p| p.as_mut()) },
            ) {
                (true, Some(size), Some(output)) => {
                    // SAFETY: this is the live HWND that delivered the
                    // message and GetDpiForWindow only reads its DPI.
                    let old_dpi = unsafe { GetDpiForWindow(hwnd) };
                    match framed_size(
                        camcraft_ui_kit::window_chrome::dpi_scaled_size(size, old_dpi, dpi),
                        side_frame(hwnd, dpi),
                    ) {
                        Some(size) => {
                            *output = size;
                            1
                        }
                        None => call_previous(),
                    }
                }
                _ => call_previous(),
            }
        }
        WM_NCCALCSIZE => {
            let result = call_previous();
            // SAFETY: for wparam != 0 Win32 supplies writable
            // NCCALCSIZE_PARAMS and guarantees its size; reject null/misaligned
            // pointers before accessing its three RECTs.
            if wparam != 0
                && let Some(params) = unsafe { message_pointer::<NCCALCSIZE_PARAMS>(lparam).and_then(|p| p.as_mut()) }
            {
                leave_auto_hide_taskbar_reachable(hwnd, &mut params.rgrc[0]);
            }
            result
        }
        WM_NCDESTROY => {
            caption::closed(id);
            restore(hwnd);
            let result = call_previous();
            replaced().retain(|(known, _)| *known != id);
            result
        }
        _ => call_previous(),
    }
}
