//! The Bore strategy rows and the Helical notes (#2830), split out of
//! `holes_page.rs` to keep it under the 400-line law. Provenance: our
//! own page code over the operation parameter model; no vendor material.

use super::super::fields::*;
use super::super::layout::prop_row_hint;
use camcraft_app::machining2d::BoreStrategy;

/// The Lead-in hint of a Helical Bore (#2830 x #3828): its helix is the
/// entry of each hole.
pub(crate) const HELICAL_ENTRY_HINT: &str =
    "Helical: each hole opens with a helix on the wall radius from the plunge height; the helix is the entry, and the level links do not apply";
/// The note under the Entry group when a Bore is Helical and the entry is
/// Ramp or Helix (#2830 x #3828): the generator refuses the operation.
pub(crate) const HELICAL_ENTRY_REFUSED: &str =
    "Ramp and Helix entries are not available with the Helical strategy (the helix is the entry): set the entry to Plunge, or the operation is refused";

/// The Bore strategy (#2830): the ring ladder, or one helix per hole
/// with an optional spring pass.
pub(super) fn bore_strategy_rows(ui: &mut Ui, strategy: &mut BoreStrategy) {
    const NAMES: [&str; 2] = ["Rings (level by level)", "Helical"];
    let mut idx = usize::from(*strategy != BoreStrategy::Rings);
    let before = idx;
    prop_row_hint(ui, "Strategy", "how the tool cuts each hole", |ui| combo(ui, "bore_strategy", &mut idx, &NAMES));
    if idx != before {
        *strategy = if idx == 1 { BoreStrategy::Helical { spring_pass: false } } else { BoreStrategy::Rings };
    }
    if let BoreStrategy::Helical { spring_pass } = strategy {
        check_row(ui, "Spring pass", spring_pass);
        hint(ui, "one helix on the wall radius to the floor, then a floor circle - holes up to twice the tool diameter");
    } else {
        hint(ui, "a dive at the centre, then rings out to the wall at each stepdown");
    }
}
