//! The 2D Adaptive's start point at the operation (#3327): what the entry
//! of its Spiral plan can seat, said by name before the planner runs.
//! Provenance: our own rule over the settings that the planner reads
//! (`machining2d::adaptive_pick`); no vendor material consulted.

/// The reason that the 2D Adaptive takes no exit point yet (#3327).
pub(super) const PICK_ADAPTIVE_EXIT: &str =
    "the planner ends the last pass of the 2D Adaptive where its growth ends; an exit point is the next slice of #3327";


/// Why the 2D Adaptive cannot seat a start point under these settings
/// (#3327), or `None`. Each is refused by name, never ignored.
pub(super) fn start_refusal(
    method: crate::machining2d::AdaptiveMethod,
    rest: bool,
    entry: crate::machining3d::Entry3D,
    pass_start: crate::machining2d::PassStart,
) -> Option<&'static str> {
    use crate::machining3d::Entry3D;
    if method == crate::machining2d::AdaptiveMethod::Trochoidal {
        return Some("is read with the Spiral method only: the Trochoidal loops follow the medial line and have no entry spot");
    }
    if rest {
        return Some("is not read with rest machining: the rest pass keeps its own entry");
    }
    if !matches!(entry, Entry3D::Helix | Entry3D::Plunge) {
        return Some("is seated by the Helix and Plunge entries only: the Ramp and Arc entries descend elsewhere");
    }
    (pass_start != crate::machining2d::PassStart::Auto)
        .then_some("is read with Pass starts at Auto only: Inside and Outside have their own start")
}
