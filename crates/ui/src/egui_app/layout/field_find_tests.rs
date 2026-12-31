//! Pins of the find-a-field request (#6443, #7202): it stays until the
//! claimed control kept the focus, ends at the frame limit, and ends with
//! no word when the user moves the focus or leaves the page.
//! Provenance: our own tests over egui's temp data.

use super::*;

/// One egui pass in which `draw` runs; the texture deltas are cleared as
/// egui asks.
fn pass(ctx: &Context, mut draw: impl FnMut(&mut egui::Ui)) {
    ctx.run_ui(Default::default(), |ui| draw(ui)).textures_delta.clear();
}

/// A context that drew one frame, with an open request for Stepdown.
fn asked() -> Context {
    let ctx = Context::default();
    pass(&ctx, |_| {});
    request(&ctx, "Stepdown");
    ctx
}

/// What the Stepdown row does in a frame.
#[derive(Clone, Copy)]
enum Row {
    /// Drawn: its control claims the focus while the request wants it.
    Drawn,
    /// Out of reach: its control claims, but egui never sees it.
    OutOfReach,
}

/// One frame of the page of `op`: what [`on_page`] said, and whether the
/// row was asked to claim the focus.
fn page(ctx: &Context, op: &str, row: Row) -> (Option<&'static str>, bool) {
    let mut out = (None, false);
    pass(ctx, |ui| {
        let said = on_page(ui.ctx(), op);
        let want = take(ui.ctx(), "Stepdown");
        let id = match row {
            Row::Drawn => ui.button("Stepdown").id,
            Row::OutOfReach => Id::unique("never drawn"),
        };
        let _ = ui.button("Other");
        if want {
            ui.memory_mut(|m| m.request_focus(id));
            claimed(ui.ctx(), id);
        }
        out = (out.0.or(said), out.1 || want);
    });
    out
}

#[test]
fn a_held_focus_ends_the_request() {
    let ctx = asked();
    for _ in 0..4 {
        assert_eq!(page(&ctx, "Op", Row::Drawn).0, None, "a focused field needs no word");
    }
    assert_eq!(open_requests(&ctx), 0, "the used request is removed");
    assert!(ctx.memory(|m| m.focused()).is_some(), "the field has the focus");
}

#[test]
fn a_focus_that_egui_drops_keeps_the_request_until_the_row_is_drawn() {
    let ctx = asked();
    for _ in 0..6 {
        page(&ctx, "Op", Row::OutOfReach);
    }
    assert_eq!(open_requests(&ctx), 1, "a claim that egui dropped does not end the request");
    for _ in 0..4 {
        page(&ctx, "Op", Row::Drawn);
    }
    assert_eq!(open_requests(&ctx), 0);
    assert!(ctx.memory(|m| m.focused()).is_some(), "the field has the focus");
}

#[test]
fn a_focus_that_is_never_kept_is_named_once_past_the_frame_limit() {
    let ctx = asked();
    for n in 0..FRAME_LIMIT {
        assert_eq!(page(&ctx, "Op", Row::OutOfReach).0, None, "page frame {n}: still within the limit");
        assert_eq!(open_requests(&ctx), 1, "page frame {n}: still open");
    }
    let said: Vec<_> = (0..4).filter_map(|_| page(&ctx, "Op", Row::OutOfReach).0).collect();
    assert_eq!(said, ["Stepdown"], "the end is named once");
    assert_eq!(open_requests(&ctx), 0);
}

#[test]
fn another_label_never_takes_the_request() {
    let ctx = asked();
    pass(&ctx, |ui| {
        on_page(ui.ctx(), "Op");
        assert!(!take(ui.ctx(), "Other"));
        assert!(take(ui.ctx(), "Stepdown"));
    });
    assert_eq!(open_requests(&ctx), 1, "a wanted request stays until its field holds the focus");
}

#[test]
fn a_focus_that_the_user_moves_is_not_taken_back() {
    let ctx = asked();
    assert!(page(&ctx, "Op", Row::Drawn).1, "the row claims the focus");
    let mut other = None;
    pass(&ctx, |ui| {
        on_page(ui.ctx(), "Op");
        take(ui.ctx(), "Stepdown");
        let _ = ui.button("Stepdown");
        let r = ui.button("Other");
        r.request_focus();
        other = Some(r.id);
    });
    for _ in 0..4 {
        assert_eq!(page(&ctx, "Op", Row::Drawn), (None, false), "no claim and no word");
    }
    assert!(other.is_some());
    assert_eq!(ctx.memory(|m| m.focused()), other, "the user's field keeps the focus");
    assert_eq!(open_requests(&ctx), 0);
}

#[test]
fn a_request_whose_page_is_never_drawn_ends_silently_on_the_next_page() {
    for gap in [PAGE_GAP + 1, FRAME_LIMIT + 5] {
        let ctx = asked();
        for _ in 0..gap {
            pass(&ctx, |_| {});
        }
        assert_eq!(page(&ctx, "Op", Row::Drawn), (None, false), "{gap} frames without a page");
        assert_eq!(open_requests(&ctx), 0);
        assert_eq!(ctx.memory(|m| m.focused()), None, "no focus is taken");
    }
}

#[test]
fn a_page_that_draws_within_the_gap_answers_the_request() {
    let ctx = asked();
    for _ in 0..PAGE_GAP {
        pass(&ctx, |_| {});
    }
    assert_eq!(page(&ctx, "Op", Row::Drawn), (None, true), "the row claims the focus");
}

#[test]
fn a_page_that_is_left_ends_the_request_silently() {
    let ctx = asked();
    page(&ctx, "Op", Row::OutOfReach);
    for _ in 0..FRAME_LIMIT {
        pass(&ctx, |_| {});
    }
    assert_eq!(page(&ctx, "Op", Row::Drawn), (None, false), "the same page, later");
    assert_eq!(open_requests(&ctx), 0);
}

#[test]
fn another_operations_page_never_answers_the_request() {
    let ctx = asked();
    page(&ctx, "Op", Row::OutOfReach);
    assert_eq!(page(&ctx, "Op 2", Row::Drawn), (None, false), "a row with the same label on another page");
    assert_eq!(open_requests(&ctx), 0);
}

#[test]
fn a_row_outside_an_operation_page_never_answers_the_request() {
    let ctx = asked();
    pass(&ctx, |ui| assert!(!take(ui.ctx(), "Stepdown"), "no page was announced"));
    page(&ctx, "Op", Row::OutOfReach);
    pass(&ctx, |ui| assert!(!take(ui.ctx(), "Stepdown"), "the page is not drawn in this frame"));
    assert_eq!(open_requests(&ctx), 1);
}

/// #7414: a page that answers only its own requests (the tool library's
/// Tool tab) leaves an operation's request alone, and its own request
/// answers there and nowhere else.
#[test]
fn an_own_page_answers_only_its_own_request() {
    let ctx = asked();
    pass(&ctx, |ui| {
        assert_eq!(on_own_page(ui.ctx(), "Tool tab"), None);
        assert!(!take(ui.ctx(), "Stepdown"), "the Tool tab does not answer the operation's request");
    });
    assert_eq!(open_requests(&ctx), 1, "the operation's request stays open");
    assert!(page(&ctx, "Op", Row::Drawn).1, "its operation page still answers it");

    let ctx = Context::default();
    pass(&ctx, |_| {});
    request_on(&ctx, "Stepdown", "Tool tab");
    pass(&ctx, |ui| assert!(!take(ui.ctx(), "Stepdown"), "no row answers before its page drew"));
    pass(&ctx, |ui| {
        assert_eq!(on_own_page(ui.ctx(), "Tool tab"), None);
        assert!(take(ui.ctx(), "Stepdown"), "the Tool tab answers its own request");
    });
    assert!(!page(&ctx, "Op", Row::Drawn).1, "an operation page does not answer it");
    assert_eq!(open_requests(&ctx), 0, "an operation page drawn meanwhile ends it as a left page");
}
