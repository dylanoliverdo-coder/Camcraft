//! The 3D Finish's pattern chooser (flow slice 17; ops proposal 6, O15
//! provisional): the six patterns that most parts need sit in the Pattern
//! row; the other twelve wait under "More patterns", each with one line on
//! what it is for. Every pick edits the page draft; Apply sends the
//! undoable `EditOperationParams`.
//!
//! Provenance: our own page code over the operation parameter model; no
//! vendor material consulted.

use camcraft_app::finishing3d::FinishPattern as P;

use super::super::fields::*;
use super::super::layout::{choice_button_enabled, group_open, note};

/// The title of the fold with the other patterns.
pub(crate) const MORE_PATTERNS: &str = "More patterns";

/// The patterns of the Pattern row, in the proposal's order.
pub(crate) const FIRST: [P; 6] = [P::Parallel, P::Waterline, P::Scallop, P::Pencil, P::Flat, P::Spiral];

/// The other patterns, each with what it is for.
const MORE: [(P, &str); 12] = [
    (P::ParallelMulti, "lines along both axes, for ground with ridges in two directions"),
    (P::Radial, "chords through the centre, for round parts and domes"),
    (P::Contour, "loops of the model's outline, for shallow ground"),
    (P::Project, "the outline lifted onto the surface, for rims and edges"),
    (P::SteepShallow, "lines on shallow ground and rings on the walls, each with its own spacing"),
    (P::Corner, "the inside corners that this tool can reach, after a finish that left them"),
    (P::Ramp, "Parallel with sloped links between the lines and ramped ring entries"),
    (P::MorphSpiral, "one spiral whose turns follow the slope of the ground"),
    (P::Geodesic, "rings that march over the surface from its open edge"),
    (P::Blend, "lines on the flat and rings on the slope, overlapping between them"),
    (P::Morph, "the waterline rings with a guide halfway between each two"),
    (P::Flow, "lines along the grain of the surface, such as along a blade"),
];

/// The place of `p` in `FINISH_PATTERNS`.
fn index(p: P) -> usize {
    match p {
        P::Waterline => 0,
        P::Parallel => 1,
        P::ParallelMulti => 2,
        P::Scallop => 3,
        P::Radial => 4,
        P::Spiral => 5,
        P::Contour => 6,
        P::Project => 7,
        P::SteepShallow => 8,
        P::Flat => 9,
        P::Pencil => 10,
        P::Corner => 11,
        P::Ramp => 12,
        P::MorphSpiral => 13,
        P::Geodesic => 14,
        P::Blend => 15,
        P::Morph => 16,
        P::Flow => 17,
    }
}

/// Whether `p` fits lines or arcs in a tolerance (#4627, #5073). Pencil and
/// Corner walk crease loci and Geodesic marches iso contours of the boundary's
/// distance field: a tolerance does nothing there.
pub(crate) fn fits_chords(p: P) -> bool {
    !matches!(p, P::Pencil | P::Corner | P::Geodesic)
}

/// The name of `p` on the page.
pub(crate) fn name(p: P) -> &'static str {
    FINISH_PATTERNS.get(index(p)).copied().unwrap_or("This pattern")
}

/// The Pattern row with its `help`, and the "More patterns" fold. A pattern that cuts the
/// steep flanks itself turns the flank rings on, as the combo did.
pub(super) fn pattern_row(ui: &mut Ui, pattern: &mut P, waterlines: &mut bool, help: &str) {
    let before = *pattern;
    let names = FIRST.map(name);
    let mut idx = FIRST.iter().position(|p| *p == before).unwrap_or(FIRST.len());
    let shown = idx;
    prop_row(ui, "Pattern", |ui| combo_with_missing(ui, "f3_pattern", &mut idx, &names, Some(name(before))));
    if idx != shown
        && let Some(p) = FIRST.get(idx)
    {
        *pattern = *p;
    }
    hint(ui, help);
    // Open on first show when the pattern in use is one of these.
    group_open(ui, MORE_PATTERNS, None, !FIRST.contains(&before), |ui| {
        for (p, what) in MORE {
            if choice_button_enabled(ui, true, *pattern == p, name(p)).clicked() {
                *pattern = p;
            }
            note(ui, what);
        }
    });
    if *pattern != before && matches!(*pattern, P::Waterline | P::Blend | P::Morph) {
        *waterlines = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each pattern is offered once: six in the row, twelve in the fold.
    #[test]
    fn each_pattern_is_offered_once() {
        let mut all: Vec<usize> = FIRST.iter().map(|p| index(*p)).chain(MORE.iter().map(|(p, _)| index(*p))).collect();
        all.sort_unstable();
        assert_eq!(all, (0..FINISH_PATTERNS.len()).collect::<Vec<_>>());
        assert_eq!(FIRST.map(name), ["Parallel", "Waterline", "Scallop", "Pencil", "Flat", "Spiral"]);
    }
}
