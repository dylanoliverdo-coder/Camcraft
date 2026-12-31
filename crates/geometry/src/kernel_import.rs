//! What the Solidcraft and the STEP import share (#1456, #917): the time
//! bound (a thread that cancels the import's token after [`TIME_BOUND`]),
//! the user's Cancel (#5955, [`with_user_stop`]) and the machining mesh
//! turned into geometry facets.
//! Provenance: our own glue over camcraft-kernel's public API and the
//! standard library's channels; no HSMWorks material consulted.

use camcraft_kernel::machining_mesh::MachiningMesh;

use crate::geometry::{Point3, Triangle};

/// Appends the triangles of `mesh` to `out`. A triangle that names a vertex
/// the mesh does not have is refused by name, never read out of bounds.
pub(crate) fn push_facets(mesh: &MachiningMesh, out: &mut Vec<Triangle>) -> Result<(), String> {
    let at = |i: u32| -> Result<Point3, String> {
        let p = mesh
            .positions
            .get(i as usize)
            .ok_or_else(|| format!("the body's mesh names vertex {i}, which it does not have"))?;
        Ok(Point3::new(p[0], p[1], p[2]))
    };
    out.try_reserve(mesh.triangles.len()).map_err(|e| format!("no memory for the mesh: {e}"))?;
    for [a, b, c] in &mesh.triangles {
        out.push(Triangle::new(at(*a)?, at(*b)?, at(*c)?));
    }
    Ok(())
}

/// Request cooperative cancellation after 300 seconds. Parts of the kernel
/// have no cancellation hook, so this is not a deadline for completion.
pub(crate) const TIME_BOUND: std::time::Duration = std::time::Duration::from_secs(300);

/// How often the watchdog reads the user's Cancel.
const USER_POLL: std::time::Duration = std::time::Duration::from_millis(100);

thread_local! {
    /// The user's Cancel for the imports this thread starts (#5955).
    static USER_STOP: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>> =
        const { std::cell::RefCell::new(None) };
}

/// #5955: run `f` with `stop` as the user's Cancel of the kernel imports
/// (STEP, Solidcraft) that it starts on this thread. Once `stop` is set,
/// the import's watchdog cancels the kernel's token within [`USER_POLL`];
/// the kernel stops at its next cancellation point and the import is
/// refused. Parts of the kernel have no cancellation hook, so this is not
/// a deadline either.
pub fn with_user_stop<R>(stop: std::sync::Arc<std::sync::atomic::AtomicBool>, f: impl FnOnce() -> R) -> R {
    // A drop guard restores the previous Cancel on every exit, a panic
    // unwinding out of `f` included.
    struct Restore(Option<std::sync::Arc<std::sync::atomic::AtomicBool>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let before = self.0.take();
            // `try_with`: no panic in a drop while the thread's locals end.
            let _ = USER_STOP.try_with(|s| *s.borrow_mut() = before);
        }
    }
    let _restore = Restore(USER_STOP.with(|s| s.replace(Some(stop))));
    f()
}

/// Cancels the import's token after [`TIME_BOUND`], or when the user's
/// Cancel ([`with_user_stop`]) is set; ends at once when the import ends
/// first (dropped), so no thread outlives the import by more than a
/// wake-up.
pub(crate) struct Watchdog(Option<std::sync::mpsc::Sender<()>>);

impl Watchdog {
    /// `what` names the import in the log ("Solidcraft import").
    pub(crate) fn start(stop: camcraft_kernel::CancelToken, what: &'static str) -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let user = USER_STOP.with(|s| s.borrow().clone());
        let spawned = std::thread::Builder::new().name("import-watchdog".into()).spawn(move || {
            let started = std::time::Instant::now();
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(USER_POLL) {
                if user.as_ref().is_some_and(|u| u.load(std::sync::atomic::Ordering::Acquire)) {
                    tracing::info!("{what} cancelled by the user");
                    stop.cancel();
                    break;
                }
                if started.elapsed() >= TIME_BOUND {
                    tracing::warn!("{what} passed its {TIME_BOUND:?} bound; cancelling");
                    stop.cancel();
                    break;
                }
            }
        });
        match spawned {
            Ok(_) => Watchdog(Some(tx)),
            Err(e) => {
                // No watchdog: the reader's own size bounds still hold.
                tracing::warn!("{what} runs without its time bound: {e}");
                Watchdog(None)
            }
        }
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        // Dropping the sender wakes the watchdog with `Disconnected`.
        self.0.take();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// #5955: the user's Cancel reaches the kernel's token through the
    /// watchdog, and only while the import runs under it.
    #[test]
    fn the_users_cancel_cancels_the_kernel_token() {
        let stop = Arc::new(AtomicBool::new(false));
        let token = camcraft_kernel::CancelToken::new();
        let watch = super::with_user_stop(Arc::clone(&stop), || super::Watchdog::start(token.clone(), "test import"));
        stop.store(true, Ordering::Release);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !token.is_cancelled() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(token.is_cancelled(), "the watchdog cancels the token on the user's Cancel");
        drop(watch);
        // Outside `with_user_stop` a watchdog has no user's Cancel.
        let other = camcraft_kernel::CancelToken::new();
        let watch = super::Watchdog::start(other.clone(), "test import");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!other.is_cancelled(), "no Cancel, no cancellation");
        drop(watch);
    }

    /// #5955: the previous Cancel comes back when `f` unwinds, so a panic
    /// caught above cannot leave a stale Cancel on the thread.
    #[test]
    fn a_panic_in_the_import_still_restores_the_previous_cancel() {
        let outer = Arc::new(AtomicBool::new(false));
        let inner = Arc::new(AtomicBool::new(false));
        super::with_user_stop(Arc::clone(&outer), || {
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                super::with_user_stop(Arc::clone(&inner), || panic!("import failed"));
            }));
            assert!(caught.is_err());
            let now = super::USER_STOP.with(|s| s.borrow().clone());
            assert!(now.is_some_and(|n| Arc::ptr_eq(&n, &outer)), "the outer Cancel is back after the unwind");
        });
        assert!(super::USER_STOP.with(|s| s.borrow().is_none()), "no Cancel is left after the outer call");
    }
}
