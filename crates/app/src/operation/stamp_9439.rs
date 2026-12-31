//! The scoped salt of #9439: a 2D Contour whose radial finish passes are
//! spaced closer than 0.15 mm could shorten or omit the gap cutout in the
//! lead fence around another band's ring (`contour_whole_fence::own_gap`),
//! changing the generated leads (or refusing bare leads below 0.01 mm). A
//! cache made before reads Stale once; contours without finish passes or
//! with passes >= 0.15 mm apart keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;

/// Write the #9439 salt into `h` for a 2D Contour with close radial finish bands.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if matches!(
        params,
        OpParams::Contour { finish: Some(f), .. }
            if f.passes > 0 && f.allowance > 0.0 && f.allowance / f64::from(f.passes) < 0.15
    ) {
        h.write(b"contour-close-finish-bands-9439");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machining2d::ContourFinish;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn only_a_contour_with_close_finish_bands_takes_the_9439_salt() {
        let salted = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        let mut p = seed_params(OpType::Contour.ordinal());
        if let OpParams::Contour { finish, .. } = &mut p {
            *finish = None;
        }
        assert!(!salted(&p), "no finish keeps its stamp");
        if let OpParams::Contour { finish, .. } = &mut p {
            *finish = Some(ContourFinish { allowance: 0.3, passes: 2, spring_passes: 0 });
        }
        assert!(!salted(&p), "passes >= 0.15 mm apart keep their stamp");
        if let OpParams::Contour { finish, .. } = &mut p {
            *finish = Some(ContourFinish { allowance: 0.2, passes: 2, spring_passes: 0 });
        }
        assert!(salted(&p), "passes < 0.15 mm apart read stale");
        if let OpParams::Contour { finish, .. } = &mut p {
            *finish = Some(ContourFinish { allowance: 0.008, passes: 1, spring_passes: 0 });
        }
        assert!(salted(&p), "single close pass < 0.15 mm reads stale");
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_9439_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_9439::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
