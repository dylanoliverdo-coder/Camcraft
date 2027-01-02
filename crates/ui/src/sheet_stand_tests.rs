//! #9589: a device that cannot bind a storage buffer to a fragment shader
//! keeps the uncut sheet, and the window keeps saying so after the status
//! line moves on. The browser names the desktop program. A native window
//! does not.
//! Provenance: our own test of the lasting notice.
//!
//! Gate map (M4.4): covers ui::egui_app::view_pass, ui::egui_app::sheet_stand,
//! ui::state (swap_application).

use crate::egui_app::sheet_stand::STATUS_CHARS;
use crate::egui_app::sheet_stand::{after_frame, sheet_stand_line, shown};
use crate::egui_app::view_pass::{land_stock_eye, say_sheet_stands};
use crate::state::State;

const ERR: &str = "the device binds no storage buffers to a fragment shader";

#[test]
fn a_device_without_fragment_storage_is_said_in_the_window() {
    let mut native = State::new();
    say_sheet_stands(&mut native, ERR);
    let native_line = sheet_stand_line(false, ERR);
    assert!(native_line.contains(ERR), "{native_line}");
    assert!(native_line.contains("on this computer"), "{native_line}");
    assert!(native_line.contains("The simulation still runs."), "{native_line}");
    assert!(!native_line.contains("desktop program"), "{native_line}");
    assert!(native_line.chars().count() <= STATUS_CHARS, "{}", native_line.chars().count());
    assert_eq!(native.sheet_stand, native_line);
    assert!(native.status.contains(&native_line), "{}", native.status);
    let once = native.status.clone();
    say_sheet_stands(&mut native, ERR);
    assert_eq!(native.status, once, "the same refusal is said once");
    *native.status = "opened examples/catalog/2d/first-part.camproj".into();
    *native.status = "regenerated 3 operation(s)".into();
    assert_eq!(native.sheet_stand, native_line, "a later command does not clear the notice");

    let mut browser = State::new();
    browser.stock_notice_browser = true;
    say_sheet_stands(&mut browser, ERR);
    let browser_line = sheet_stand_line(true, ERR);
    assert!(browser_line.contains(ERR), "{browser_line}");
    assert!(browser_line.contains("Use the desktop program to examine the cut stock."), "{browser_line}");
    assert!(!browser_line.contains("on this computer"), "{browser_line}");
    assert!(browser_line.chars().count() <= STATUS_CHARS, "{}", browser_line.chars().count());
    assert_eq!(browser.sheet_stand, browser_line);
}

#[test]
fn a_long_device_error_keeps_the_solution_inside_the_toast() {
    let err = "x".repeat(500);
    let line = sheet_stand_line(true, &err);
    assert!(line.chars().count() <= STATUS_CHARS, "{}", line.chars().count());
    assert!(line.contains("Use the desktop program to examine the cut stock."), "{line}");
    assert!(line.contains('\u{2026}'), "{line}");
}

#[test]
fn a_refused_eye_lands_as_the_lasting_notice() {
    let mut state = State::new();
    state.stock_notice_browser = true;
    let mut eye = None;
    land_stock_eye(&mut state, &mut eye, Some(Err("no storage".into())));
    assert!(eye.is_none());
    assert!(state.sheet_stand.contains("desktop program"), "{}", state.sheet_stand);
    let kept = state.sheet_stand.clone();
    land_stock_eye(&mut state, &mut eye, None);
    assert_eq!(state.sheet_stand, kept, "an eye that has not landed does not clear the notice");
}

#[test]
fn the_three_shells_land_a_refused_eye_on_the_lasting_notice() {
    let web = include_str!("egui_app/shell_web.rs");
    let flag = web.find("state.stock_notice_browser = true").expect("the browser shell chooses its sentence");
    let eye = web.find("StockEye::new_async").expect("the browser awaits the eye");
    assert!(flag < eye, "the sentence is chosen before the eye is awaited");
    assert!(web.contains("land_stock_eye"), "the browser shell lands the eye through the shared helper");
    let frame = include_str!("egui_app/shell_window/frame.rs");
    assert!(frame.contains("land_stock_eye"), "the native frame lands the eye through the shared helper");
    let window = include_str!("egui_app/shell_window.rs");
    assert!(window.contains("land_stock_eye"), "the synchronous native fallback lands the eye through the shared helper");
}

/// The refusal belongs to the window: the eye lands one time, so a tab that
/// does not get the sentence is silent for good.
#[test]
fn the_notice_crosses_to_each_project_tab() {
    let mut state = State::new();
    let first = state.document_id();
    state.stock_notice_browser = true;
    land_stock_eye(&mut state, &mut None, Some(Err(ERR.into())));
    let line = state.sheet_stand.clone();
    assert!(line.contains("desktop program"), "{line}");
    state.project_path = Some("first-part.camproj".into());
    state.new_document();
    let second = state.document_id();
    assert_ne!(first, second, "a second tab is open");
    assert_eq!(state.sheet_stand, line, "the second tab has the notice");
    say_sheet_stands(&mut state, "a later refusal");
    assert!(state.sheet_stand.contains("desktop program"), "the second tab is in the browser too: {}", state.sheet_stand);
    let later = state.sheet_stand.clone();
    assert!(state.activate_document(first));
    assert_eq!(state.sheet_stand, later, "the first tab reads the same notice");
    // The cut stock is drawn: the sentence is gone from the other tab too.
    assert!(after_frame(&mut state, true, Ok(true)));
    assert!(state.activate_document(second));
    assert_eq!(state.sheet_stand, "", "no old notice comes back");
}

#[test]
fn only_a_drawn_stock_or_no_stock_asked_for_clears_the_notice() {
    let mut state = State::new();
    assert!(!after_frame(&mut state, true, Err(ERR.into())));
    let line = state.sheet_stand.clone();
    assert!(line.contains(ERR), "{line}");
    assert!(!after_frame(&mut state, true, Ok(false)));
    assert_eq!(state.sheet_stand, line, "a refusal that was said before still stands");
    assert!(after_frame(&mut state, true, Ok(true)));
    assert_eq!(state.sheet_stand, "", "the cut stock is drawn");
    assert!(!after_frame(&mut state, true, Err(ERR.into())));
    assert!(!after_frame(&mut state, false, Ok(false)));
    assert_eq!(state.sheet_stand, "", "no cut stock is asked for");
}

#[test]
fn the_notice_shows_only_where_a_cut_stock_is_expected() {
    let mut state = State::new();
    say_sheet_stands(&mut state, ERR);
    state.sim = Some(crate::state::Sim::new());
    assert!(!shown(&state), "a document without a stock draws no uncut stock");
    state.sim = None;
    crate::egui_app::world::seed(&mut state);
    assert!(!shown(&state), "no simulation is open");
    state.sim = Some(crate::state::Sim::new());
    assert!(shown(&state));
    state.display = crate::state::DisplayMode::Wireframe;
    assert!(!shown(&state), "a wireframe draws no cut stock on any device");
    state.display = crate::state::DisplayMode::Shaded;
    let stock = camcraft_app::setup::stock_entity_name(&state.world, camcraft_app::setup::active(&state.world).as_deref());
    state.hidden_stocks.push(stock);
    assert!(!shown(&state), "the stock is hidden");
    state.hidden_stocks.clear();
    assert!(shown(&state));
    state.sheet_stand.clear();
    assert!(!shown(&state), "the device can draw");
}

/// The stock's slot of the scene: its vertex count, and is it judged?
fn stock_slot(state: &State) -> Option<(usize, bool)> {
    let scene = crate::egui_app::world::collect(state);
    scene.parts.iter().find(|p| p.stock).map(|p| (p.verts.len(), !p.classes.is_empty()))
}

/// Without an eye the Deviate sheet still takes the stock's slot: it is the
/// stock after the program, judged. The sentence must not call it uncut.
#[test]
fn the_notice_is_silent_while_the_judged_sheet_is_drawn() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    say_sheet_stands(&mut state, ERR);
    let line = state.sheet_stand.clone();
    state.sim = Some(crate::state::Sim::new());
    let raw = stock_slot(&state).expect("the raw block is drawn");
    assert!(!raw.1, "no verdict is on the raw block");
    assert!(shown(&state), "the raw block stands for the cut stock");

    crate::actions::toggle_deviate(&mut state);
    assert!(state.program_sim.is_some(), "the sheet stands: {}", *state.status);
    let sheet = stock_slot(&state).expect("the sheet is drawn");
    assert!(sheet.1 && sheet.0 != raw.0, "the judged sheet takes the slot: {sheet:?} against {raw:?}");
    assert!(!shown(&state), "the cut stock is on the view, with the simulation open");
    state.sim = None;
    assert!(!shown(&state), "and with Deviate alone");

    state.sim = Some(crate::state::Sim::new());
    crate::actions::toggle_deviate(&mut state);
    assert_eq!(stock_slot(&state), Some(raw), "the raw block is back");
    assert!(shown(&state), "and the sentence with it");
    assert_eq!(state.sheet_stand, line, "Deviate does not end the refusal");
}

/// The real pass on a real device: a stock that the march refuses keeps its
/// sentence over still frames, and a stock that can be drawn ends it.
#[test]
fn a_refused_frame_keeps_the_notice_until_the_stock_is_drawn() {
    use camcraft_app::geometry::{cube, Point3};
    use camcraft_app::stock_sim::{Backend, Stock, DEV_TOL, FIELD_BAND};
    use camcraft_app::stock_view::FieldView;
    use std::sync::Arc;

    let view_of = |backend: Backend| {
        let f = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 5.0));
        let stock = Stock::from_facets(backend, &f.facets, 0.5).expect("stock");
        Some(Ok(Arc::new(FieldView { stock, target: None, target_note: None, cell: 0.5, tol: DEV_TOL, packed: None })))
    };
    let Some(gpu) = crate::headless_gpu::test_gpu("sheet_stand").unwrap_or_else(|e| panic!("{e}")) else {
        eprintln!("sheet_stand: no adapter - skipped");
        return;
    };
    let fmt = crate::egui_app::shell::VIEW3D_FORMAT;
    let mut state = State::new();
    state.cam = crate::viewport::Camera::frame([5.0, 5.0, 2.5], 20.0);
    let mut view = crate::viewport::View3D::new(&gpu.device, fmt, 96, 72);
    let mut eye = Some(crate::trace::eye::StockEye::new(&gpu.device, fmt).expect("the stock eye builds"));
    let mut frame = |state: &mut State| {
        let mut enc = gpu.device.create_command_encoder(&egui_wgpu::wgpu::CommandEncoderDescriptor { label: Some("sheet-stand") });
        crate::egui_app::view_pass::encode(state, &mut view, &mut eye, &gpu.device, &gpu.queue, &mut enc, 1.0);
        gpu.queue.submit([enc.finish()]);
        if let Some(e) = eye.as_ref().filter(|e| e.cpu_pending()) {
            assert!(e.wait_cpu_picture(std::time::Duration::from_secs(20)), "the picture is ready");
        }
    };
    // The column engine has no field, so the march refuses it by name.
    state.field_view = view_of(Backend::Column);
    frame(&mut state);
    frame(&mut state);
    let line = state.sheet_stand.clone();
    assert!(line.contains("no field to march"), "the refusal is said: {line}");
    for n in 0..3 {
        frame(&mut state);
        assert_eq!(state.sheet_stand, line, "still frame {n}: the uncut stock still shows");
    }
    state.field_view = view_of(Backend::Field { band: FIELD_BAND });
    for _ in 0..3 {
        frame(&mut state);
    }
    assert_eq!(state.sheet_stand, "", "the cut stock is drawn");
}
