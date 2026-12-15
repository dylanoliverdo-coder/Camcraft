//! Settings About section with local build facts and release credits.
//! Provenance: the maintainer's request in #5202 and the trademark note in AGENTS.md.

use std::sync::LazyLock;

use egui::{Label, ScrollArea, Ui};

use super::layout;
use crate::build_info;

const MANIFEST: &str = include_str!("../../../../assets/ui/contributors.json");
const REPOSITORY: &str = "https://github.com/NeoTech/Camcraft";

struct Contributor {
    label: String,
    profile: String,
}

// Parse and prepare the build-time data once on the first visit.
static CONTRIBUTORS: LazyLock<Option<Vec<Contributor>>> = LazyLock::new(|| {
    let logins = serde_json::from_str::<Vec<String>>(MANIFEST).ok()?;
    Some(
        logins
            .into_iter()
            .map(|login| Contributor {
                label: format!("@{login}"),
                profile: format!("https://github.com/{login}"),
            })
            .collect(),
    )
});

pub(super) fn draw(ui: &mut Ui) {
    let _span = crate::frame_cost::span("ui/settings.about");
    ScrollArea::vertical()
        .id_salt("settings-about")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            // Egui's text selection gives visible links a plain label role in AccessKit.
            ui.style_mut().interaction.selectable_labels = false;
            ui.heading("CamCraft");
            ui.add(Label::new("CamCraft turns 3D models and 2D sketches into G-code for CNC mills.").wrap());
            ui.add(Label::new("CamCraft is independent of Autodesk, which owns the HSMWorks trademark.").wrap());
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to("@NeoTech", "https://github.com/NeoTech");
                ui.label("Maintainer / Creator");
            });
            ui.hyperlink_to("CamCraft on GitHub", REPOSITORY);
            ui.separator();
            layout::prop_row(ui, "Version", |ui| ui.label(build_info::VERSION));
            layout::prop_row(ui, "Build time", |ui| ui.label(build_info::BUILT_UTC));
            ui.label("Source commit");
            ui.add(Label::new(build_info::SOURCE_SHA).wrap().selectable(true));
            ui.horizontal_wrapped(|ui| {
                ui.hyperlink_to(
                    "Third-party notices",
                    "https://github.com/NeoTech/Camcraft/blob/main/assets/ui/LICENSES.md",
                );
                ui.hyperlink_to(
                    "CamCraft licence",
                    "https://github.com/NeoTech/Camcraft/blob/main/LICENSE",
                );
            });
            ui.separator();
            ui.heading("Contributors");
            match CONTRIBUTORS.as_deref() {
                Some([]) => {
                    ui.label("No contributors listed in this build.");
                }
                Some(contributors) => {
                    for contributor in contributors {
                        ui.hyperlink_to(contributor.label.as_str(), contributor.profile.as_str());
                    }
                }
                None => {
                    ui.label("The contributor list is unavailable in this build.");
                }
            }
        });
}
