//! #6443: a find-a-field request. The command search names a field of the
//! open operation by its row label; the property page focuses that row's
//! control when it draws the row, without changing a value. The request is
//! one slot of egui temp data (no list, nothing that grows) and goes stale
//! after a few frames, so a closed or other page never takes it later.
//! Provenance: our own design over egui's temp data; no vendor material.

use egui::{Context, Id};

/// Frames a request stays valid: the search closes and the page draws in
/// the next frames.
const FRESH_FRAMES: u64 = 3;

fn key() -> Id {
    Id::unique("camcraft.field_find")
}

/// Ask the property page to focus the row labelled `label`.
pub fn request(ctx: &Context, label: &'static str) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(key(), (label, frame)));
}

/// Whether a fresh request names `label`; a matching request is used up.
/// A stale request is dropped.
pub fn take(ctx: &Context, label: &str) -> bool {
    let now = ctx.cumulative_frame_nr();
    let slot: Option<(&'static str, u64)> = ctx.data(|d| d.get_temp(key()));
    match slot {
        Some((l, f)) if now.saturating_sub(f) <= FRESH_FRAMES => {
            let hit = l == label;
            if hit {
                ctx.data_mut(|d| d.remove::<(&'static str, u64)>(key()));
            }
            hit
        }
        Some(_) => {
            ctx.data_mut(|d| d.remove::<(&'static str, u64)>(key()));
            false
        }
        None => false,
    }
}

/// The number of open requests (0 or 1); for the leak pin.
#[cfg(test)]
pub fn open_requests(ctx: &Context) -> usize {
    usize::from(ctx.data(|d| d.get_temp::<(&'static str, u64)>(key())).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One egui pass; the texture deltas are cleared as egui asks.
    fn pass(ctx: &Context) {
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    }

    /// `passes` frames after the request, is it still taken?
    fn taken_after(passes: usize) -> bool {
        let ctx = Context::default();
        pass(&ctx);
        request(&ctx, "Stepdown");
        for _ in 0..passes {
            pass(&ctx);
        }
        take(&ctx, "Stepdown")
    }

    #[test]
    fn a_request_is_fresh_for_three_frames_and_not_a_fourth() {
        assert!(taken_after(3), "three frames later it is still taken");
        assert!(!taken_after(4), "four frames later it is stale");
    }

    #[test]
    fn a_stale_or_used_request_leaves_no_slot() {
        let ctx = Context::default();
        request(&ctx, "Stepdown");
        assert_eq!(open_requests(&ctx), 1);
        assert!(!take(&ctx, "Other"), "another label does not take it");
        assert!(take(&ctx, "Stepdown"));
        assert_eq!(open_requests(&ctx), 0, "a used request is removed");
    }
}
