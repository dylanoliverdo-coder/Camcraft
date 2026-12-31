//! #3897 (U6 of #3663): the tool categories of the tool list: one category
//! for each family of tool kinds, in the order Milling, Hole making, Turning
//! and Other. Flow v2 slice 34a: they are the group rows of the Library page
//! (the column at the left of the list is gone).
//! Provenance: our own grouping of our own tool kinds; no HSMWorks
//! material involved.

use camcraft_app::tools::ToolKind;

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

/// Every category, in the order of [`GROUPS`]: the group rows of the list.
pub(crate) fn all() -> impl Iterator<Item = ToolCategory> {
    GROUPS.iter().flat_map(|(_, cats)| cats.iter().copied())
}

/// The place of a tool kind's category in [`all`].
#[must_use]
pub(crate) fn slot_of(kind: ToolKind) -> usize {
    all().position(|c| c == category_of(kind)).unwrap_or(0)
}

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
        ToolKind::Drill | ToolKind::SpotDrill | ToolKind::CenterDrill => ToolCategory::Drills,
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
