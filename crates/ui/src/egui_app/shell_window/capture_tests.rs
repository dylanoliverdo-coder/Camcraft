//! Report capture completion regressions (#2745).
//! Provenance: our own callback/channel and status tests; no device loss.
use super::*;
use crate::egui_app::{panes, report, theme};
use crate::egui_app::test_harness::Harness;

fn harness() -> Harness<'static, State> {
    let mut fonts_installed = false;
    Harness::builder().with_size(egui::vec2(1200.0, 400.0)).build_ui_state(
        move |ui, state| {
            if !fonts_installed {
                solidcraft_look::fonts::install(ui.ctx());
                fonts_installed = true;
            }
            report::window(ui.ctx(), state);
            let pal = theme::current();
            egui::Panel::bottom("status")
                .frame(egui::Frame::NONE)
                .exact_size(theme::status_h(&pal))
                .show(ui, |ui| {
                    panes::status(ui, state, &pal, None);
                });
        },
        State::new(),
    )
}

fn report_request(ctx: &egui::Context) -> Request {
    let callback = report::screenshot_callback(ctx);
    Request {
        for_report: report::take_screenshot_callbacks(ctx).contains(&callback),
        callback,
    }
}

#[test]
fn failed_readback_reaches_visible_status_without_copying_an_image() {
    let mut h = harness();
    *h.state_mut().status = "copying the whole window".to_owned();
    let mut capture = Capture::new();
    capture.in_flight.store(true, Ordering::Release);
    capture.shot_since = Some(Instant::now());
    // None is the real callback's result for a map/range/decode failure.
    complete(
        &capture.tx,
        &capture.in_flight,
        vec![report_request(&h.ctx)],
        None,
    );
    assert!(capture.busy(), "a queued failure still needs a frame");
    capture.drain(h.state_mut());
    h.step();
    assert_eq!(
        h.state().status,
        "Screenshot: picture was not copied - the text report is complete"
    );
    // #5955: the status shows as a kit toast over the view (pinned in
    // `tests/view_notices.rs`); this harness draws the strip only.
    assert!(!h
        .output()
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyImage(_))));
    assert!(!capture.busy());
}

#[test]
fn cancelled_map_uses_the_real_callback_failure_path() {
    let Some(gpu) = crate::headless_gpu::test_gpu("report capture cancellation").expect("GPU policy") else {
        return;
    };
    let mut h = harness();
    let mut capture = Capture::new();
    capture.want(report_request(&h.ctx), Instant::now());
    let shot = capture
        .begin(&gpu.device, [2, 2], wgpu::TextureFormat::Rgba8UnormSrgb)
        .expect("shot");
    let buffer = shot.buffer.clone();
    shot.finish();
    // wgpu's public cancellation API fails the pending map. This is not
    // device loss and requires no permanent fault-injection option.
    buffer.unmap();
    capture.pump(&gpu.device);
    *h.state_mut().status = "copying the whole window".to_owned();
    capture.drain(h.state_mut());
    h.step();
    assert_eq!(
        h.state().status,
        "Screenshot: picture was not copied - the text report is complete"
    );
    assert!(!capture.busy());
}

#[test]
fn foreign_failure_preserves_status_and_closed_report_still_gets_its_failure() {
    let mut h = harness();
    assert!(!h.state().report_open);
    let mut capture = Capture::new();
    for (request, expected) in [
        (
            Request {
                callback: ScreenshotCallback::new(|_| panic!("failure must not carry an image")),
                for_report: false,
            },
            "keep me",
        ),
        (
            report_request(&h.ctx),
            "Screenshot: picture was not copied - the text report is complete",
        ),
    ] {
        *h.state_mut().status = "keep me".to_owned();
        capture.shot_since = Some(Instant::now());
        complete(&capture.tx, &capture.in_flight, vec![request], None);
        capture.drain(h.state_mut());
        h.step();
        assert_eq!(h.state().status, expected);
        assert!(!capture.busy());
    }
}

#[test]
fn success_answers_all_callbacks_and_a_waiting_request_recovers_after_failure() {
    let Some(gpu) = crate::headless_gpu::test_gpu("report capture recovery").expect("GPU policy") else {
        return;
    };
    let mut h = harness();
    let mut capture = Capture::new();
    capture.want(report_request(&h.ctx), Instant::now());
    let failed = capture
        .begin(&gpu.device, [2, 2], wgpu::TextureFormat::Rgba8UnormSrgb)
        .expect("shot");
    let other_image = Arc::new(egui::mutex::Mutex::new(None));
    let other_mailbox = Arc::clone(&other_image);
    capture.want(
        Request {
            callback: ScreenshotCallback::new(move |image| *other_mailbox.lock() = Some(image)),
            for_report: false,
        },
        Instant::now(),
    );
    capture.want(report_request(&h.ctx), Instant::now());
    complete(&failed.tx, &failed.in_flight, failed.requests, None);
    capture.drain(h.state_mut());
    assert!(other_image.lock().is_none(), "the waiting request has not been answered");
    assert!(capture.busy(), "later requests survive the failed shot");
    assert!(capture.due(h.state_mut(), Instant::now()));
    let shot = capture
        .begin(&gpu.device, [2, 2], wgpu::TextureFormat::Rgba8UnormSrgb)
        .expect("fresh shot");
    shot.finish();
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("map callback");
    assert!(capture.busy(), "a completed image still needs a frame");
    capture.drain(h.state_mut());
    assert_eq!(
        other_image.lock().as_ref().map(|image| image.size),
        Some([2, 2]),
        "the other requester got the same capture"
    );
    h.step();
    assert!(h
        .output()
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::CopyImage(_))));
    assert_eq!(
        h.state().status,
        "Screenshot: CamCraft copied the whole window to the clipboard"
    );
    assert!(!capture.busy());
}

#[test]
fn timeout_discards_late_replies_without_releasing_a_fresh_shot() {
    let Some(gpu) = crate::headless_gpu::test_gpu("report capture timeout").expect("GPU policy") else {
        return;
    };
    let now = Instant::now();
    let mut capture = Capture::new();
    let mut state = State::new();
    let ctx = egui::Context::default();
    capture.want(
        Request {
            callback: ScreenshotCallback::new(|_| panic!("an expired request must not be answered")),
            for_report: true,
        },
        now,
    );
    let old = capture
        .begin(&gpu.device, [2, 2], wgpu::TextureFormat::Rgba8UnormSrgb)
        .expect("old shot");
    let later = capture.shot_since.expect("started") + CAPTURE_TIMEOUT + Duration::from_secs(1);
    assert!(!capture.due(&mut state, later));
    assert!(!capture.busy());
    for image in [None, Some(Arc::new(ColorImage::filled([1, 1], Color32::RED)))] {
        capture.want(report_request(&ctx), later);
        let fresh = capture
            .begin(&gpu.device, [2, 2], wgpu::TextureFormat::Rgba8UnormSrgb)
            .expect("fresh shot");
        *state.status = "fresh request".to_owned();
        complete(&old.tx, &old.in_flight, old.requests.clone(), image);
        capture.drain(&mut state);
        assert_eq!(state.status, "fresh request");
        assert!(capture.in_flight.load(Ordering::Acquire));
        assert!(capture.shot_since.is_some());
        complete(&fresh.tx, &fresh.in_flight, fresh.requests, None);
        capture.drain(&mut state);
        assert!(!capture.busy());
    }
    capture.want(report_request(&ctx), now);
    assert!(!capture.due(&mut state, later));
    assert!(!capture.busy(), "an unread waiting request also times out");
}
