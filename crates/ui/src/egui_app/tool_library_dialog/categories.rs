//! #3897 (U6 of #3663): the tool categories on the left of the tool list,
//! as in the #3663 mock-up: one category for each family of tool kinds,
//! grouped under Milling, Hole making, Turning and Other, each with the
//! count of the shown tools. A pick is view state; it filters the rows.
//! #4335 (U9): every category shows, also one without a tool, and its
//! count is the count of the rows that match the search.
//! Provenance: our own grouping of our own tool kinds; no HSMWorks
//! material involved.

use egui::{RichText, Ui};

use camcraft_app::tools::{Tool, ToolKind};

use crate::state::ToolCategory;

/// The groups and their categories, in the order the column shows them.
pub(crate) const GROUPS: [(&str, &[ToolCategory]); 4] = [
    (
        "Milling",
        &[
            ToolCategory::FlatEndMills,
            ToolCategory::BallNose,
            ToolCategory::BullNose,
            ToolCategory::ChamferMills,
            ToolCategory::ThreadSlotForm,
        ],
    ),
    (
        "Hole making",
        &[ToolCategory::Drills, ToolCategory::Taps, ToolCategory::BoringBars, ToolCategory::ReamersCounterbores],
    ),
    ("Turning", &[ToolCategory::Turning]),
    ("Other", &[ToolCategory::Probes, ToolCategory::BeamAndWire]),
];

/// The label of the row that shows every category.
pub(crate) const ALL: &str = "All tools";

/// The category of each tool kind. A new kind must name its category here.
#[must_use]
pub(crate) fn category_of(kind: ToolKind) -> ToolCategory {
    match kind {
        ToolKind::EndMill => ToolCategory::FlatEndMills,
        ToolKind::BallNose => ToolCategory::BallNose,
        ToolKind::BullNose => ToolCategory::BullNose,
        ToolKind::Taper => ToolCategory::ChamferMills,
        ToolKind::ThreadMill
        | ToolKind::ThreadMillSingle
        | ToolKind::TSlot
        | ToolKind::Keyseat
        | ToolKind::Dovetail
        | ToolKind::Lollipop
        // #3369: the form mill joins the form cutters of this family.
        | ToolKind::FormMill => ToolCategory::ThreadSlotForm,
        ToolKind::Drill => ToolCategory::Drills,
        ToolKind::Tap => ToolCategory::Taps,
        ToolKind::Bore => ToolCategory::BoringBars,
        // #3573: the hole finishing cutters.
        ToolKind::Reamer | ToolKind::Counterbore => ToolCategory::ReamersCounterbores,
        ToolKind::Turning | ToolKind::Groove | ToolKind::Thread | ToolKind::Form => ToolCategory::Turning,
        ToolKind::Probe => ToolCategory::Probes,
        ToolKind::Torch | ToolKind::Waterjet | ToolKind::Laser | ToolKind::Electrode | ToolKind::Wire => ToolCategory::BeamAndWire,
    }
}

/// The name the column shows for a category.
#[must_use]
pub(crate) fn label(c: ToolCategory) -> &'static str {
    match c {
        ToolCategory::FlatEndMills => "Flat end mills",
        ToolCategory::BallNose => "Ball nose",
        ToolCategory::BullNose => "Bull nose",
        ToolCategory::ChamferMills => "Chamfer mills",
        ToolCategory::ThreadSlotForm => "Thread, T-slot, undercut",
        ToolCategory::Drills => "Drills",
        ToolCategory::Taps => "Taps",
        ToolCategory::BoringBars => "Boring bars",
        ToolCategory::ReamersCounterbores => "Reamers, counterbores",
        ToolCategory::Turning => "Inserts and blades",
        ToolCategory::Probes => "Touch probes",
        ToolCategory::BeamAndWire => "Wire, electrode, torch, jet",
    }
}

/// The column: "All tools", then each group with all its categories and
/// the count of each (`counts`; `total` for all). Gives the new pick when
/// the user clicks a row.
pub(super) fn draw(ui: &mut Ui, counts: &[(ToolCategory, usize)], total: usize, picked: Option<ToolCategory>) -> Option<Option<ToolCategory>> {
    let count = |c: ToolCategory| counts.iter().find(|(k, _)| *k == c).map_or(0, |(_, n)| *n);
    let mut out = None;
    if row(ui, picked.is_none(), ALL, total) {
        out = Some(None);
    }
    for (group, cats) in GROUPS {
        ui.add_space(4.0);
        ui.label(RichText::new(group.to_uppercase()).small().weak());
        for c in cats {
            if row(ui, picked == Some(*c), label(*c), count(*c)) {
                out = Some(Some(*c));
            }
        }
    }
    out
}

/// One category row: the name as a selectable label, the count at the
/// column's right (none for an empty category). #7023: the count takes
/// its room first and the name is cut to what is left, so a long name
/// never runs under its count.
fn row(ui: &mut Ui, selected: bool, text: &str, n: usize) -> bool {
    let gap = ui.spacing().item_spacing.x;
    let count = (n > 0).then(|| n.to_string());
    // The room of the digits from the font's glyph widths (each digit's own): no layout and no
    // allocation in the frame (crates/ui/AGENTS.md, Frame cost).
    let count_w = count.as_ref().map_or(0.0, |c| {
        let font = egui::TextStyle::Body.resolve(ui.style());
        ui.ctx().fonts_mut(|f| c.chars().map(|d| f.glyph_width(&font, d)).sum::<f32>()) + gap
    });
    let name_w = (ui.available_width() - count_w).max(0.0);
    ui.horizontal(|ui| {
        let clicked = ui
            .scope(|ui| {
                ui.set_max_width(name_w);
                ui.add(egui::Button::selectable(selected, text).truncate()).on_hover_text(text).clicked()
            })
            .inner;
        if let Some(c) = count {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.weak(c));
        }
        clicked
    })
    .inner
}

/// Does `t` pass the category pick?
#[must_use]
pub(super) fn passes(picked: Option<ToolCategory>, t: &Tool) -> bool {
    picked.is_none_or(|c| category_of(t.kind) == c)
}
