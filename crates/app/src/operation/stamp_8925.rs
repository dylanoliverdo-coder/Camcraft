//! The scoped salt of #8925 and #9037: a 2D Contour whose lead-in or
//! lead-out in a later depth band met more than one stepdown of stock - the
//! ridge of a vertical lead-in, or a place that the bands above did not cut.
//! A cache made before reads Stale once; a contour without leads keeps its
//! stamp. The bands come from the whole plan, so the parameters cannot say
//! which contour has two.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use super::OpParams;
use camcraft_motion::machining2d::Lead;

/// Has this 2D Contour a lead-in or a lead-out that can meet such stock?
fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { links, lead, .. } = params else {
        return false;
    };
    let a = &links.approach;
    *lead != Lead::None || a.lead_out.is_some_and(|l| l != Lead::None) || a.ext_in > 0.0 || a.ext_out > 0.0
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) {
        h.write(b"contour-band-start-stock-8925-9037");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn only_a_contour_with_a_lead_takes_the_8925_salt() {
        let salted = |p: &OpParams| {
            let mut h = std::hash::DefaultHasher::new();
            write(p, &mut h);
            h.finish() != std::hash::DefaultHasher::new().finish()
        };
        let with = |lead_in: Lead, out: Option<Lead>| {
            let mut p = seed_params(OpType::Contour.ordinal());
            if let OpParams::Contour { links, lead, .. } = &mut p {
                (*lead, links.approach.lead_out) = (lead_in, out);
                (links.approach.ext_in, links.approach.ext_out) = (0.0, 0.0);
            }
            p
        };
        let line = Lead::Linear { length: 6.0 };
        assert!(salted(&with(line, None)), "an old path with a deep lead-in reads stale");
        assert!(salted(&with(Lead::None, Some(line))), "a lead-out alone can be as deep");
        assert!(!salted(&with(Lead::None, None)), "no leads keep the stamp");
        assert!(!salted(&seed_params(OpType::Pocket.ordinal())), "another kind keeps its stamp");
    }

    #[test]
    fn the_stamp_writes_the_8925_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_8925::write(params, &mut h)"), "stamp_full must call the scoped salt");
    }
}
