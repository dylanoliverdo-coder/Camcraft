//! #4200: the structural pin of the synthetic twisted rotor. The
//! reporter's 3.7 MB file was never attached, so
//! `testdata/models/twisted_rotor.step` stands in: a closed twisted
//! solid with 8 spline side faces and 2 planar caps. The pin holds the
//! *shape* of the read and the mesh, not a speed: one solid, 10 faces,
//! the edge-gap stage timed like the other read stages (#4200 found it
//! the largest untimed part of a read), one chord plan and one measure
//! per cap (this fixture does not overshoot, so the #4632 probe sweeps
//! in full), bounded triangle counts, and the verdict within each
//! tolerance.
//! Provenance: our own fixture, written from ISO 10303-21/-42; the
//! event names are the kernel's own (`machining_mesh`, `solidcore_step`).
//!
//! Gate map: the #4200 pin over camcraft_kernel::solidcore_step and
//! camcraft_kernel::machining_mesh; release lane, ignored by default.

mod step_util;

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::read_step;
use solidcore::kernel::CancelToken;
use step_util::bounded_cancel;

/// The read bound for this fixture: about 10 s in release, with margin
/// for a slower host. A cancel here is a finding, never noise.
const READ_LIMIT: Duration = Duration::from_secs(300);

/// One buffer for all threads: the read's events fire on
/// [`bounded_cancel`]'s thread, the mesher's on this one.
static CAPTURE: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct Capture;

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        CAPTURE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

static INIT: OnceLock<()> = OnceLock::new();

fn capture_init() {
    INIT.get_or_init(|| {
        tracing::subscriber::set_global_default(
            tracing_subscriber::fmt()
                .with_max_level(tracing::Level::DEBUG)
                .with_ansi(false)
                .with_writer(|| Capture)
                .finish(),
        )
        .expect("the subscriber is set once per test binary");
    });
}

fn capture_clear() {
    CAPTURE.lock().expect("capture lock").clear();
}

fn capture_take() -> String {
    let bytes = CAPTURE.lock().expect("capture lock").clone();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The chords the mesher planned at, in event order (the
/// `chord <x> mm: plan made` lines).
fn planned_chords(text: &str) -> Vec<f64> {
    text.lines()
        .filter(|l| l.contains("plan made"))
        .filter_map(|l| l.split_once("chord ")?.1.split_once(" mm")?.0.parse::<f64>().ok())
        .collect()
}

/// The sample count of each deviation measure, in event order: the
/// probe first (it stops early, #4632), then the full sweep.
fn measured_samples(text: &str) -> Vec<usize> {
    text.lines()
        .filter(|l| l.contains("measured, samples="))
        .filter_map(|l| l.split_once("samples=")?.1.split_once(' ')?.0.parse::<usize>().ok())
        .collect()
}

/// The fixture's shape at both of the app's chord caps. Ignored by
/// default: the read takes about 10 s in release and longer in debug.
#[test]
#[ignore = "kernel release lane: #4200 fixture pin (cargo test --release -p camcraft-kernel --test twisted_rotor -- --ignored)"]
fn twisted_rotor_read_and_mesh_hold_their_shape() {
    capture_init();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models/twisted_rotor.step");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("fixture {}: {e}", path.display()));

    // The read, bounded the way the app's import bounds it.
    capture_clear();
    let started = std::time::Instant::now();
    let read = bounded_cancel("rotor read", READ_LIMIT, move |stop| {
        read_step(&mut SolidcoreKernel::default(), &bytes, stop)
    });
    println!("read: {:.1} s", started.elapsed().as_secs_f64());
    let read_events = capture_take();
    let read = match read {
        Ok(r) => r,
        Err(e) => panic!("the fixture read was refused: {e}"),
    };
    for n in &read.notes {
        println!("note: {n}");
    }

    // #4200: the edge-gap proof is timed like the other read stages.
    assert!(
        read_events.contains("proved edge-gap bounds done"),
        "the edge-gap stage emits no timing event"
    );

    // One closed twisted solid: 8 spline side faces and 2 planar caps.
    assert_eq!(read.solids.len(), 1, "the fixture is one solid");
    let solid = &read.solids[0];
    assert_eq!(solid.record.faces.len(), 10, "8 spline faces and 2 caps");

    // At each cap: one plan and one measure. The #4632 probe runs on
    // the first pass but finds no overshoot in this fixture, so it
    // sweeps in full and the pass is accepted; the mesh stays bounded
    // and within the tolerance. The caps are headroom over the
    // fixture's counts (51670 and 25894 triangles): they catch a
    // tessellation blow-up without freezing the numbers.
    for (tol, chords, max_tris) in [
        (0.005_f64, vec![0.005], 100_000usize),
        (0.01, vec![0.01], 50_000),
    ] {
        capture_clear();
        let mesh = match machining_mesh(solid, tol, &CancelToken::new()) {
            Ok(m) => m,
            Err(e) => panic!("machining_mesh @ {tol} mm: {e}"),
        };
        let events = capture_take();
        println!("mesh @ {tol} mm: {} triangles", mesh.triangles.len());
        assert_eq!(
            planned_chords(&events),
            chords,
            "planned chords @ {tol} mm changed - re-triage"
        );
        let samples = measured_samples(&events);
        println!("samples @ {tol} mm: {samples:?}");
        assert_eq!(
            samples.len(),
            1,
            "one measure @ {tol} mm: a second one means the pass overshot and replanned"
        );
        assert!(
            mesh.triangles.len() <= max_tris,
            "mesh @ {tol} mm: {} triangles over the cap {max_tris}",
            mesh.triangles.len()
        );
        assert!(
            mesh.report.deviation.gated <= tol,
            "mesh @ {tol} mm: judged {:e} past the tolerance",
            mesh.report.deviation.gated
        );
    }
}