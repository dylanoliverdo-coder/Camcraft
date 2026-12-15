//! The font guard of the kit Browser rows (#5952): the rows draw only once the
//! kit's weight families have faces; why they do not is kept and logged one time.
//! Provenance: our own guard around the public SolidCraft UI kit (MIT OR Apache-2.0); no HSMWorks material consulted.

/// Whether the kit's weight families (its row text) have faces. A context
/// without them would fail the text layout: they are bound over the fonts
/// in use (`workspace::bind_weights`, as the panel cards do) and the rows
/// draw from the next pass on.
pub(super) fn weights_bound(ctx: &egui::Context) -> bool {
    // A still frame checks; only a context that lacks them copies its fonts.
    if ctx.fonts(|f| super::workspace::weights_bound(f.definitions())) {
        ctx.data_mut(|d| d.remove::<String>(refusal_id()));
        return true;
    }
    let fonts = ctx.fonts(|f| f.definitions().clone());
    match super::workspace::bind_weights(fonts) {
        Ok(fonts) => {
            ctx.set_fonts(fonts);
            ctx.request_repaint();
        }
        Err(why) => {
            if note_refusal(ctx, &why) {
                tracing::warn!("the Browser rows are not drawn: {why}");
            }
        }
    }
    false
}

fn refusal_id() -> egui::Id {
    egui::Id::unique("camcraft.browser_kit.weights_refused")
}

/// Keep why the rows are not drawn; true the first time this reason is
/// kept (the one time it is logged, not on each frame). No line in the
/// pane says it: a refusal means the interface font has no regular face,
/// and egui draws no text at all (a label would panic) until one exists.
fn note_refusal(ctx: &egui::Context, why: &str) -> bool {
    ctx.data_mut(|d| {
        let same = d.get_temp::<String>(refusal_id()).is_some_and(|kept| kept == why);
        if !same {
            d.insert_temp(refusal_id(), why.to_owned());
        }
        !same
    })
}

#[cfg(test)]
mod refusal_tests {
    use super::*;

    #[test]
    fn a_refusal_is_kept_and_logged_one_time() {
        let ctx = egui::Context::default();
        assert!(note_refusal(&ctx, "no regular face"), "the first time is logged");
        assert!(!note_refusal(&ctx, "no regular face"), "the next frames are not");
        assert!(note_refusal(&ctx, "another reason"), "a new reason is logged");
    }
}
