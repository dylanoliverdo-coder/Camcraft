//! #5955: the layout of the post refusal's Details and the failed import's
//! notice, each the kit's `Confirm` centred over the view.
//! Provenance: our own structural tests over the shipping shell.
//! Gate map: covers ui::egui_app::post_refusal, ui::egui_app::import_failure.

use super::page_layout_windows::assert_modal_layout;
use super::*;

#[test]
fn layout_window_post_refusal() {
    // #5955: the Details notice of a refused post, the kit's Confirm.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let mut refusal = super::super::post_refusal::PostRefusal::new(
        st,
        std::path::PathBuf::from("program.nc"),
        "Refused move at X0".to_owned(),
    );
    refusal.recall();
    st.post_refusal = Some(refusal);
    st.doc_version += 1;
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "post-refusal",
        "Post refused notice",
        &[
            "Refused move at X0",
            "Nothing was written to program.nc; a program already there is unchanged.",
            "The document has changed since this post was refused - post again to check it.",
        ],
        "OK",
    );
    // #6191: the dismiss and the message stay reachable at 1280 x 720.
    let modal = h.ctx.memory(|m| m.area_rect(egui::Id::unique("post-refusal"))).expect("modal area");
    super::fit_rule::assert_reachable(&mut h, "Post refused", modal, &["Refused move at X0"]);
}

#[test]
fn layout_window_import_failure() {
    // #5955: a failed import's notice, the kit's Confirm with OK.
    let _g = snapshot_guard();
    let mut h = shell_harness();
    *h.state_mut().state.import_failure_mut() = Some(super::super::import_failure::ImportFailure::new(
        "bracket.step".to_owned(),
        "the file has no solid".to_owned(),
    ));
    h.run_steps(3);
    assert_modal_layout(
        &h,
        "import-failure",
        "Import failed notice",
        &["Import failed", "bracket.step could not be imported. The document is unchanged.", "the file has no solid"],
        "OK",
    );
}
