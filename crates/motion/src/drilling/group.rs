//! Hole classification and grouping by diameter and hole type (#6131).
//!
//! Provenance: ISO 261 metric coarse pitches, DIN 336 tap-drill sizes, and
//! ISO 724 basic minor diameters (`D - 1.082532 * P`); our own grouping law
//! over recognized [`Hole`] records. No vendor source was consulted.

use super::cylinder::cmp64;
use super::hole::Hole;
use crate::cl::lattice;

/// Maximum diameter spread (mm) for two holes of the same type to share one
/// group. Absorbs mesh chord noise (`2 * FIT_TOL = 0.04` mm) while separating
/// adjacent standard drill sizes (0.1 mm apart).
pub const DIAMETER_GROUP_TOL: f64 = 0.05;

/// Tolerance (mm) when matching a hole diameter to a standard ISO tap-drill
/// or ISO 724 basic minor diameter without a document tap tool. Kept tight
/// (`0.02` mm) so nearby ISO 273 clearance bores (such as M6 clearance 6.60 mm
/// next to M8 basic minor 6.647 mm) are never misclassified as tapped.
pub const STD_TAP_TOL: f64 = 0.02;

/// Tolerance (mm) when matching a hole diameter to a document tap or thread
/// mill's minor or tap-drill diameter.
pub const TAP_MATCH_TOL: f64 = 0.10;

/// Unambiguous non-integer ISO 261 / DIN 336 metric coarse tap-drill sizes
/// (mm): M4 (3.3), M5 (4.2), M8 (6.8), M10 (8.5), M12 (10.2).
/// Whole-millimeter tap drills (M3 2.5, M6 5.0, M14 12.0, M16 14.0) stay
/// through/blind unless a matching document tap or thread mill is present,
/// or the bore is modelled at its ISO 724 basic minor diameter below.
const DISTINCTIVE_METRIC_TAP_DRILLS: [f64; 5] = [3.3, 4.2, 6.8, 8.5, 10.2];

/// ISO 724 basic minor diameters (`D - 1.082532 * P`, mm) for metric coarse
/// threads M3 through M16: CAD models tapped holes at this minor cylinder.
const ISO724_COARSE_MINOR_DIAMETERS: [f64; 9] = [
    2.459, // M3 x 0.5
    3.242, // M4 x 0.7
    4.134, // M5 x 0.8
    4.917, // M6 x 1.0
    6.647, // M8 x 1.25
    8.376, // M10 x 1.5
    10.106, // M12 x 1.75
    11.835, // M14 x 2.0
    13.835, // M16 x 2.0
];

/// Functional type of a recognized hole for grouping and operation planning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HoleType {
    Through,
    Blind,
    Counterbored,
    Tapped,
}

impl HoleType {
    /// Canonical lowercase label for JSON, MCP, and UI display.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Through => "through",
            Self::Blind => "blind",
            Self::Counterbored => "counterbored",
            Self::Tapped => "tapped",
        }
    }

    /// Parse a hole-type word (case-insensitive).
    #[must_use]
    pub fn from_word(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "through" => Some(Self::Through),
            "blind" => Some(Self::Blind),
            "counterbored" | "counterbore" | "stepped" => Some(Self::Counterbored),
            "tapped" | "tap" | "threaded" => Some(Self::Tapped),
            _ => None,
        }
    }
}

/// One group of holes that share a diameter (within [`DIAMETER_GROUP_TOL`])
/// and a [`HoleType`].
#[derive(Clone, Debug, PartialEq)]
pub struct HoleGroup {
    /// Representative diameter (mm), snapped to the cl lattice.
    pub diameter: f64,
    pub hole_type: HoleType,
    pub holes: Vec<Hole>,
}

fn is_standard_tapped_diameter(d: f64) -> bool {
    DISTINCTIVE_METRIC_TAP_DRILLS
        .iter()
        .chain(ISO724_COARSE_MINOR_DIAMETERS.iter())
        .any(|&std_d| (d - std_d).abs() <= STD_TAP_TOL)
}

/// Classify one recognized hole using its geometry and optional document
/// tap/thread minor and tap-drill diameters (`tap_diameters`, mm).
#[must_use]
pub fn classify_hole(hole: &Hole, tap_diameters: &[f64]) -> HoleType {
    if hole.stepped {
        return HoleType::Counterbored;
    }
    let d = 2.0 * hole.radius;
    if d.is_finite() && d > 0.0 {
        let matches_doc_tap = tap_diameters
            .iter()
            .any(|&td| td.is_finite() && td > 0.0 && (d - td).abs() <= TAP_MATCH_TOL);
        if matches_doc_tap || is_standard_tapped_diameter(d) {
            return HoleType::Tapped;
        }
    }
    if hole.through {
        HoleType::Through
    } else {
        HoleType::Blind
    }
}

/// Group usable holes by `(diameter, hole_type)`, sorted deterministically by
/// ascending diameter and then [`HoleType`].
#[must_use]
pub fn group_holes(holes: &[Hole], tap_diameters: &[f64]) -> Vec<HoleGroup> {
    let mut items: Vec<(HoleType, f64, Hole)> = holes
        .iter()
        .copied()
        .filter(Hole::is_usable)
        .map(|h| (classify_hole(&h, tap_diameters), lattice(2.0 * h.radius), h))
        .collect();

    items.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(cmp64(a.1, b.1))
            .then(cmp64(a.2.xy.y, b.2.xy.y))
            .then(cmp64(a.2.xy.x, b.2.xy.x))
            .then(cmp64(b.2.entry_z, a.2.entry_z))
    });

    let mut groups: Vec<HoleGroup> = Vec::new();
    for (hole_type, dia, hole) in items {
        if let Some(last) = groups.last_mut()
            && last.hole_type == hole_type
            && (dia - last.diameter).abs() <= DIAMETER_GROUP_TOL
        {
            last.holes.push(hole);
            continue;
        }
        groups.push(HoleGroup {
            diameter: dia,
            hole_type,
            holes: vec![hole],
        });
    }

    groups.sort_by(|a, b| cmp64(a.diameter, b.diameter).then(a.hole_type.cmp(&b.hole_type)));
    groups
}
