//! The first setup steps of a new document (#7017): ONE list that the
//! Browser footer and the Properties pane both draw, so the two guides
//! cannot differ. Each step names the control that does it.
//! Provenance: our own UI design (revD mockups, #5498); no HSMWorks material.

use std::sync::LazyLock;

use egui::Ui;

use super::layout::note;

/// One first step: what to set and where the control is.
pub(crate) struct Step {
    pub name: &'static str,
    pub control: &'static str,
}

/// The steps, in the order to do them. The ribbon has no Machine button, and
/// machine selection moves out of Properties (#6570), so the Machine step
/// names no control: it says what to do.
pub(crate) const STEPS: [Step; 4] = [
    Step { name: "Machine", control: "choose the machine for the setup" },
    Step { name: "Stock", control: "Setup ribbon, Stock" },
    Step { name: "Origin (WCS)", control: "Setup ribbon, Origin" },
    Step { name: "Tools", control: "Setup ribbon, Tools" },
];

/// The heading of the guide in both panes.
pub(crate) const HEADING: &str = "Set up first";

/// The text of each step, built once.
static LINES: LazyLock<[String; 4]> = LazyLock::new(|| {
    let mut n = 0;
    STEPS.each_ref().map(|s| {
        n += 1;
        format!("{n}. {} ({})", s.name, s.control)
    })
});

/// The text of the steps, one line each.
pub(crate) fn lines() -> &'static [String; 4] {
    &LINES
}

/// Draw the guide: the heading and the steps. The operations follow in
/// the Properties pane and in the program order of the Browser.
pub(crate) fn guide(ui: &mut Ui) {
    ui.strong(HEADING);
    for line in lines() {
        note(ui, line.as_str());
    }
}
