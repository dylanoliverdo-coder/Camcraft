//! The CPU fallback's pending-picture policy (M13.1 leftover), split
//! from `eye.rs` for the 400-line law: the march runs on `cpu_eye`'s
//! worker and never blocks the frame. While the first picture is
//! pending the slot draws what it drew before (`Ok(false)`: the sheet
//! or the machined mesh); after that the last finished picture is
//! blitted exactly as it was marched (its own camera and `mvp`) until
//! the next one lands - a playback frame of the same session keeps the
//! picture, never a sheet flicker between two marches. A turn change
//! is the exception (#5221): the last picture was marched at the old
//! angle, so it stands down and the scene's own turned stock mesh
//! draws until the march for the new angle lands.
//! Provenance: our own code over the eye's own state.

use std::sync::Arc;

use camcraft_app::stock_sim::{Preview, PreviewCamera};
use camcraft_app::stock_view::FieldView;

use super::super::cpu_eye::{CpuEye, CpuJob};
use super::{Key, StockEye};

impl StockEye {
    /// The worker's picture for `key`, with the view it marched: `fv`
    /// itself, or an older view of the same playback session (the
    /// newest is asked for, and the finished one stands meanwhile -
    /// a march slower than the transport still lands every picture it
    /// finishes). Asked for when not already in flight; `Ok(None)`
    /// while pending. A picture for a moved camera is thrown away.
    pub(super) fn cpu_picture(
        &mut self,
        fv: &Arc<FieldView>,
        pcam: &PreviewCamera,
        key: Key,
        (w, h): (u32, u32),
    ) -> Result<Option<(Preview, Arc<FieldView>)>, String> {
        if self.cpu.is_none() {
            self.cpu = Some(CpuEye::spawn()?);
        }
        let cpu = self.cpu.as_ref().ok_or("the CPU eye has no worker")?;
        let shows = |f: &Arc<FieldView>| Arc::ptr_eq(f, fv) || same_session(f, fv);
        if let Some(p) = cpu.take() {
            if p.key == Key::NONE {
                return Err(p.frame.err().unwrap_or_else(|| "cpu eye: the worker is lost".into()));
            }
            if p.key == key && let Some(src) = p.fv.filter(shows) {
                let pv = p.frame?;
                if !cpu.in_flight(key, fv) && !Arc::ptr_eq(&src, fv) {
                    cpu.request(CpuJob { fv: Arc::clone(fv), cam: *pcam, w, h, key });
                }
                return Ok(Some((pv, src)));
            }
        }
        if !cpu.in_flight(key, fv) {
            cpu.request(CpuJob { fv: Arc::clone(fv), cam: *pcam, w, h, key });
        }
        Ok(None)
    }
}

/// Two views of one playback session: the same packed base.
pub(super) fn same_session(a: &FieldView, b: &FieldView) -> bool {
    match (&a.packed, &b.packed) {
        (Some(x), Some(y)) => Arc::ptr_eq(&x.base, &y.base),
        _ => false,
    }
}
