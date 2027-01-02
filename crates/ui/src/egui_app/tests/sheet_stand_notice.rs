//! #9589: the uncut-stock sentence stays painted after the status line
//! moves on and its toast has gone, while the simulation shows.
//! Gate map: covers ui::egui_app::view_notices, ui::egui_app::sheet_stand.
//! Provenance: our own test of the lasting toast.

use super::super::view_notices::STATUS_SECONDS;
use super::structural::painted;
use super::*;

fn painted_text(h: &Harness<'static, ShellUi>) -> String {
    painted(h).into_iter().map(|(t, _)| t).collect::<Vec<_>>().join("\n")
}

/// Past an ordinary status toast's lifetime: the harness clock steps a
/// quarter second a frame.
fn past() -> usize {
    (STATUS_SECONDS * 4.0) as usize + 8
}

#[test]
fn the_uncut_stock_notice_stays_while_the_simulation_shows() {
    let mut h = shell_harness();
    h.run();
    let err = "the device binds no storage buffers to a fragment shader";
    h.state_mut().state.stock_notice_browser = true;
    crate::egui_app::view_pass::say_sheet_stands(&mut h.state_mut().state, err);
    let line = h.state().state.sheet_stand.clone();
    assert!(line.contains("Use the desktop program to examine the cut stock."), "{line}");
    h.run_steps(past());
    assert!(!painted_text(&h).contains(err), "no simulation is open, so no notice: {}", painted_text(&h));
    *h.state_mut().state.status = "opened examples/catalog/2d/first-part.camproj".to_owned();
    *h.state_mut().state.status = "regenerated 3 operation(s)".to_owned();
    h.state_mut().state.sim = Some(crate::state::Sim::new());
    h.run_steps(past());
    let shown = painted_text(&h);
    assert!(!shown.contains("regenerated 3 operation(s)"), "the status toast has gone: {shown}");
    assert!(
        shown.contains("Use the desktop program to examine the cut stock."),
        "the notice stays while the simulation shows: {shown}"
    );
    assert!(shown.contains(err), "the device error stays with it: {shown}");
    assert_eq!(h.state().state.sheet_stand, line);
    assert!(h.state().state.sim.is_some(), "the simulation is showing");

    // A second project tab: the same window and device, so the same notice.
    h.state_mut().state.project_path = Some("first-part.camproj".into());
    h.state_mut().state.new_document();
    assert_eq!(h.state().state.document_count(), 2);
    crate::egui_app::world::seed(&mut h.state_mut().state);
    h.state_mut().state.sim = Some(crate::state::Sim::new());
    h.run_steps(2);
    let shown = painted_text(&h);
    assert!(shown.contains(&line), "the second tab says it too: {shown}");
}
