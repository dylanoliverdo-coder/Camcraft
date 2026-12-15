//! #6021, #6232: the scoped stamp salt of the swarf kinds. Their ruled pose
//! is stated only with its flank proved in air (#6021), and every leaning
//! move of the path is proved for its whole length (#6232), so a Swarf or
//! Advanced Swarf cache saved before either law can hold a flank in the
//! part: it reads Stale once and the post refuses it until the op is
//! generated again. #6264 adds the rapid model: a cache saved before its
//! rapid turns were lifted by the tool's reach reads Stale too. No other
//! kind's stamp moves. Provenance: our own
//! staleness design (`stamp`), the #5681 / #5766 scoped-salt pattern.

use super::*;

/// The salt of each swarf law so far, oldest first. The last one is the
/// one a stamp carries; a cache saved under an older one reads Stale.
const SALTS: [&[u8]; 3] = [
    b"swarf-ruled-flank-6021",
    b"swarf-ruled-flank-6021+between-ends-6232",
    b"swarf-ruled-flank-6021+between-ends-6232+rapid-reach-6264",
];

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved when only the first `ERA`
    /// salts existed (0: before any).
    static ERA: std::cell::Cell<usize> = const { std::cell::Cell::new(SALTS.len()) };
}

#[cfg(test)]
fn era() -> usize {
    ERA.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn era() -> usize {
    SALTS.len()
}

/// The salt `params` carries, if any: the swarf kinds only. #6264: a
/// swarf cache saved before its rapid turns were lifted by the tool's
/// reach reads Stale too.
pub(super) fn salt(params: &OpParams) -> Option<&'static [u8]> {
    if !matches!(params, OpParams::Swarf { .. } | OpParams::AdvancedSwarf { .. }) {
        return None;
    }
    era().checked_sub(1).and_then(|i| SALTS.get(i).copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::Height;
    use crate::path_picks::PathPicks;
    use crate::stock::StockShape;
    use crate::tools::catalog;

    #[test]
    fn the_6021_6232_and_6264_salts_move_a_swarf_stamp_only() {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 35.0 }, Default::default()).expect("stock"));
        let t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, "EM", t).expect("tool"));
        let (clearance_z, top_z, bottom_z) = (Height::fixed(60.0), Height::fixed(30.0), Height::fixed(10.0));
        let swarf = OpParams::Swarf {
            tolerance: 0.05, chord_tolerance: None, stepover: None, clearance_z, retract_z: None, top_z, bottom_z,
            feed: 1200.0, plunge_feed: 300.0, climb: true, lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 90.0,
            picks: PathPicks::default(),
        };
        let advanced = OpParams::AdvancedSwarf {
            tolerance: 0.05, chord_tolerance: None, stepover: None, clearance_z, retract_z: None, top_z, bottom_z,
            feed: 1200.0, plunge_feed: 300.0, climb: true, lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 90.0,
            passes: 2, picks: PathPicks::default(),
        };
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 4.0,
            clearance_z, cut_z: Height::fixed(32.0), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        let stamp = |p: &OpParams, era: usize| {
            ERA.with(|c| c.set(era));
            let s = current_stamp(&world, "EM", &SrcRef::Stock, p, "Op", None);
            ERA.with(|c| c.set(SALTS.len()));
            s.expect("digest")
        };
        // Era 0: before #6021. Era 1: #6021's salt alone. Era 2: #6232.
        // Era 3: today (#6264).
        for (kind, p) in [("Swarf", &swarf), ("Advanced Swarf", &advanced)] {
            assert_ne!(stamp(p, 3), stamp(p, 2), "a {kind} cache saved under #6232's salt reads Stale (#6264)");
            assert_ne!(stamp(p, 2), stamp(p, 0), "a {kind} cache saved before #6021 reads Stale");
            assert_ne!(stamp(p, 2), stamp(p, 1), "a {kind} cache saved under #6021's salt reads Stale (#6232)");
            assert_ne!(stamp(p, 1), stamp(p, 0), "#6021's salt moved a {kind} stamp");
        }
        for era in [0, 1, 2] {
            assert_eq!(stamp(&face, 3), stamp(&face, era), "a Face keeps its stamp");
        }
    }
}
