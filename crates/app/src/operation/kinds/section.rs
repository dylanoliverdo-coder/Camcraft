//! The catalog's sections (M6.2, #6648): the taxonomy column of the
//! operation-kind registry - the ribbon's family sections, the type
//! combo's grouping and the machine-family derivation - split out of
//! `kinds.rs` along its domain seam. Pure move: the paths stay
//! `operation::Section` and `operation::shown_for`.
//!
//! Provenance: our own domain model. No vendor source was consulted.

use super::{Family, KindInfo};

/// The catalog's taxonomy, as registry data (M6.2): the five sections
/// the ROADMAP's Operation Catalog heads divide into, so the ribbon's
/// family sections and the page's type combo quote the same table the
/// tree and the sheet already read - no second truth. `Family` (the
/// two machine kinds, M5.2 stage A) is derived, not stored: Turning is
/// the lathe's work, the five mill sections are the mill's, and a
/// mill-turn admits both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Mill2D,
    Mill3D,
    Drilling,
    /// The probe's work (#6648): measuring cycles of a stylus that cuts
    /// nothing and never spins (#6552) - not a hole cycle.
    Probing,
    MultiAxis,
    Turning,
    /// The plasma table's work (#670): the torch's 2D through-cuts.
    Plasma,
    /// The wire EDM's work (#532, #290): the wire's through-cuts.
    WireEdm,
    /// The sinker EDM's work (#541): an electrode burned down Z.
    Sinker,
    /// The waterjet's work (#1883): the abrasive jet's 2D through-cuts.
    Waterjet,
    /// The laser cutter's work (#4081): the beam's 2D through-cuts.
    Laser,
}

impl Section {
    /// The catalog's order, which is the ribbon's: the sections appear
    /// left to right in exactly this sequence, each one's kinds in the
    /// registry's own order (the row order is the product order).
    pub const ORDER: [Section; 11] = [
        Section::Mill2D,
        Section::Mill3D,
        Section::Drilling,
        Section::Probing,
        Section::MultiAxis,
        Section::Turning,
        Section::Plasma,
        Section::WireEdm,
        Section::Sinker,
        Section::Waterjet,
        Section::Laser,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Section::Mill2D => "Milling 2D",
            Section::Mill3D => "Milling 3D",
            Section::Drilling => "Drilling",
            Section::Probing => "Probing",
            Section::MultiAxis => "Multi-axis",
            Section::Turning => "Turning",
            Section::Plasma => "Plasma",
            Section::WireEdm => "Wire EDM",
            Section::Sinker => "Sinker EDM",
            Section::Waterjet => "Waterjet",
            Section::Laser => "Laser",
        }
    }

    /// Whose machine this section's kinds drive - the derivation that
    /// replaces the stored `family` field (M6.2): one taxonomy column,
    /// two read-outs, the command door and the ribbon cannot disagree.
    #[must_use]
    pub fn family(self) -> Family {
        match self {
            Section::Turning => Family::Turn,
            Section::Plasma => Family::Plasma,
            Section::WireEdm => Family::WireEdm,
            Section::Sinker => Family::Sinker,
            Section::Waterjet => Family::Waterjet,
            Section::Laser => Family::Laser,
            _ => Family::Mill,
        }
    }

    /// The kinds in this section, as registry indices (product order
    /// within the section). A surface that lists a section walks this,
    /// never a hand-typed slice of `KindInfo::ALL`.
    #[must_use]
    pub fn kinds(self) -> Vec<usize> {
        KindInfo::ALL
            .iter()
            .enumerate()
            .filter(|(_, k)| k.section == self)
            .map(|(i, _)| i)
            .collect()
    }

    /// The kinds of this section a document mounted on `machine` may
    /// create (M13.5 B): `kinds` filtered through [`KindInfo::admits`],
    /// the command door's own word - so the ribbon's section lists
    /// and the door cannot disagree about the lathe's Drill cell.
    #[must_use]
    pub fn kinds_for(self, machine: crate::machine::Kind) -> Vec<usize> {
        self.kinds()
            .into_iter()
            .filter(|i| KindInfo::ALL.get(*i).is_some_and(|k| k.admits(machine)))
            .collect()
    }
}

/// The sections a machine kind can run, in catalog order: a section
/// shows when any of its kinds is admitted by [`KindInfo::admits`] -
/// the mill document's ribbon never shows a Turning section, a
/// lathe's shows Drilling (the axial Drill, M13.5 A) and Turning, and
/// a mill-turn shows all six. This is the hiding law's data (M6.2) -
/// the ribbon's darkening (M3.2 E) is retired because cells for work
/// the steel cannot spin should not be there to darken. The command
/// door's `family_gate` reads the same per-kind word.
#[must_use]
pub fn shown_for(machine: crate::machine::Kind) -> Vec<Section> {
    Section::ORDER
        .into_iter()
        .filter(|s| !s.kinds_for(machine).is_empty())
        .collect()
}
