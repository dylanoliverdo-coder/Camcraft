//! #9589: the native shell keeps the uncut-stock sentence after the eye
//! refuses. A later status write, while the simulation shows, does not
//! clear it. Removing `take_eye`'s call leaves this red.
//! Gate map: covers ui::egui_app::shell_window::frame, ui::egui_app::sheet_stand.
//! Provenance: our own test of `Shell::take_eye`.

#[test]
fn a_refused_eye_stays_on_the_window_after_the_status_moves_on() {
    let mut shell = super::Shell::new(super::gpu::GpuPick::Auto, None);
    let err = "the device binds no storage buffers to a fragment shader";
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(Err(err.to_owned())).unwrap();
    shell.eye_rx = Some(rx);
    shell.take_eye();
    let line = shell.state.sheet_stand.clone();
    assert!(line.contains(err), "{line}");
    assert!(line.contains("on this computer"), "{line}");
    assert!(line.contains("The simulation still runs."), "{line}");
    assert!(!line.contains("desktop program"), "{line}");
    assert!(shell.stock_eye.is_none(), "a refused eye is not stored");
    *shell.state.status = "opened examples/catalog/2d/first-part.camproj".to_owned();
    *shell.state.status = "regenerated 3 operation(s)".to_owned();
    shell.state.sim = Some(crate::state::Sim::new());
    shell.take_eye();
    assert_eq!(shell.state.sheet_stand, line, "a later command does not clear the notice");
    assert!(shell.state.sim.is_some(), "the simulation is showing");
}
