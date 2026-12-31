//! Apply the commands that egui emits for the root native viewport.
//!
//! SolidCraft's window-GPU runner dispatches these through
//! `egui_winit::process_viewport_commands`; CamCraft uses the same public
//! seam because this shell owns its winit loop directly.

use std::time::Instant;

use egui::{Event, FullOutput, ScreenshotCallback, ViewportCommand, ViewportId};
use winit::window::Window;

use super::capture::{Capture, Request};

pub(super) fn process(
    ctx: &egui::Context,
    winit: &mut egui_winit::State,
    window: &Window,
    output: &mut FullOutput,
    capture: &mut Capture,
    report_callbacks: &[ScreenshotCallback],
    now: Instant,
) -> bool {
    let Some(root) = output.viewport_output.remove(&ViewportId::ROOT) else {
        return false;
    };
    let (mut commands, screenshots, minimized) = split(root.commands, cfg!(target_os = "windows"));
    dispatch_minimize(&mut commands, minimized, |value| direct_minimize(window, value));
    for callback in screenshots {
        capture.want(
            Request {
                for_report: report_callbacks.contains(&callback),
                callback,
            },
            now,
        );
    }
    let mut actions = Vec::new();
    let info = winit
        .egui_input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default();
    egui_winit::process_viewport_commands(ctx, info, commands, window, &mut actions);
    let mut paint_while_hidden = false;
    for action in actions {
        match action {
            egui_winit::ActionRequested::Screenshot(_) => {}
            egui_winit::ActionRequested::Cut => {
                winit.egui_input_mut().events.push(Event::Cut);
            }
            egui_winit::ActionRequested::Copy => {
                winit.egui_input_mut().events.push(Event::Copy);
            }
            egui_winit::ActionRequested::Paste => paste(winit),
            egui_winit::ActionRequested::PaintWhileHidden => {
                paint_while_hidden = true;
            }
        }
    }
    paint_while_hidden
}

fn paste(winit: &mut egui_winit::State) {
    if let Some(text) = winit.clipboard_text() {
        let text = text.replace("\r\n", "\n");
        if !text.is_empty() {
            winit.egui_input_mut().events.push(Event::Paste(text));
        }
    } else if let Some(image) = winit.clipboard_image() {
        winit
            .egui_input_mut()
            .events
            .push(Event::PasteImage(std::sync::Arc::new(image)));
    }
}

fn split(
    commands: Vec<ViewportCommand>,
    direct_minimize: bool,
) -> (Vec<ViewportCommand>, Vec<ScreenshotCallback>, Vec<bool>) {
    let mut native = Vec::new();
    let mut screenshots = Vec::new();
    let mut minimized = Vec::new();
    for command in commands {
        match command {
            ViewportCommand::Screenshot(callback) => screenshots.push(callback),
            ViewportCommand::Minimized(value) if direct_minimize => minimized.push(value),
            command => native.push(command),
        }
    }
    (native, screenshots, minimized)
}

fn dispatch_minimize(
    commands: &mut Vec<ViewportCommand>,
    minimized: Vec<bool>,
    mut direct: impl FnMut(bool) -> bool,
) {
    for value in minimized {
        if !direct(value) {
            commands.push(ViewportCommand::Minimized(value));
        }
    }
}

fn direct_minimize(window: &Window, minimized: bool) -> bool {
    #[cfg(target_os = "windows")]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SW_MINIMIZE, SW_RESTORE, ShowWindow};

        let Ok(handle) = window.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return false;
        };
        // SAFETY: `hwnd` came from this live winit window. ShowWindow applies
        // exactly the native operation the caption control requested.
        unsafe {
            ShowWindow(
                handle.hwnd.get() as HWND,
                if minimized { SW_MINIMIZE } else { SW_RESTORE },
            );
        }
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, minimized);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{dispatch_minimize, split};
    use egui::ViewportCommand;

    #[test]
    fn root_window_state_commands_reach_the_native_dispatcher() {
        let (native, screenshots, minimized) = split(
            vec![
                ViewportCommand::Minimized(true),
                ViewportCommand::Maximized(false),
            ],
            cfg!(target_os = "windows"),
        );
        assert!(screenshots.is_empty());
        if cfg!(target_os = "windows") {
            assert_eq!(minimized, [true]);
            assert!(matches!(
                native.first(),
                Some(ViewportCommand::Maximized(false))
            ));
        } else {
            assert!(minimized.is_empty());
            assert!(matches!(
                native.first(),
                Some(ViewportCommand::Minimized(true))
            ));
        }
    }

    #[test]
    fn non_windows_viewport_commands_stay_with_egui_winit() {
        for command in [
            ViewportCommand::Minimized(true),
            ViewportCommand::Minimized(false),
            ViewportCommand::Maximized(true),
            ViewportCommand::Fullscreen(true),
            ViewportCommand::Title("portable".into()),
            ViewportCommand::Close,
        ] {
            let (mut native, screenshots, minimized) = split(vec![command.clone()], false);
            assert!(screenshots.is_empty());
            assert!(minimized.is_empty());
            dispatch_minimize(&mut native, minimized, |_| panic!("non-Windows must not call Win32"));
            assert!(matches!((&native[0], &command), (ViewportCommand::Minimized(a), ViewportCommand::Minimized(b)) if a == b)
                || matches!((&native[0], &command), (ViewportCommand::Maximized(a), ViewportCommand::Maximized(b)) if a == b)
                || matches!((&native[0], &command), (ViewportCommand::Fullscreen(a), ViewportCommand::Fullscreen(b)) if a == b)
                || matches!((&native[0], &command), (ViewportCommand::Title(a), ViewportCommand::Title(b)) if a == b)
                || matches!((&native[0], &command), (ViewportCommand::Close, ViewportCommand::Close)));
        }
    }

    #[test]
    fn windows_minimize_requeues_failed_direct_calls_for_egui_winit() {
        let (mut native, _, minimized) = split(
            vec![ViewportCommand::Minimized(true), ViewportCommand::Maximized(true), ViewportCommand::Minimized(false)],
            true,
        );
        let mut tried = Vec::new();
        dispatch_minimize(&mut native, minimized, |value| {
            tried.push(value);
            !value
        });
        assert_eq!(tried, [true, false]);
        assert!(matches!(native.as_slice(), [ViewportCommand::Maximized(true), ViewportCommand::Minimized(true)]));
    }

    #[test]
    fn screenshot_commands_remain_separate_from_native_viewport_commands() {
        let callback = egui::ScreenshotCallback::new(|_| {});
        let (native, screenshots, minimized) = split(
            vec![ViewportCommand::Screenshot(callback.clone()), ViewportCommand::Minimized(true)],
            false,
        );
        assert_eq!(screenshots, [callback]);
        assert!(minimized.is_empty());
        assert!(matches!(native.as_slice(), [ViewportCommand::Minimized(true)]));
    }
}
