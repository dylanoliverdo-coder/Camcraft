//! The setup-frame inputs of the operation stamp (#326, #320, #62, WCS yaw,
//! #2772), moved out of `stamp_full` with their byte order unchanged (#3164,
//! 400-line files). Provenance: our own staleness design (`stamp`).

use super::*;

/// Writes the setup-frame inputs of `params` into `h`, in the order that
/// `stamp_full` wrote them before the move: no stamp moves.
pub(super) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let w = |h: &mut std::hash::DefaultHasher, v: f64| h.write(&v.to_bits().to_le_bytes());
    // #326: the setup's part alignment is a moved input for every op of
    // the setup (the parts it machines, verifies against or measures
    // heights from). Written only when one is set, so no stamp of an
    // as-modelled setup changes.
    if let Some(a) = crate::setup_align::alignment(world, setup) {
        h.write(b"part-alignment");
        for v in [a.pos.x, a.pos.y, a.pos.z, a.rot[0], a.rot[1], a.rot[2], a.rot[3]] {
            w(h, v);
        }
    }
    // #320: a picked stock source is a moved input for every op of the
    // setup (the material it machines). Written only once picked, so no
    // stamp of an untouched setup changes.
    if let Some(src) = crate::setup::effective(world, setup).and_then(|s| crate::setup_stock::stored(world, &s)) {
        h.write(b"stock-source");
        h.write(src.word().as_bytes());
    }
    // Issue #62: a kind that turns about the spindle measures every
    // diameter from its work offset's origin, so moving that origin is
    // a moved input - the op goes Stale. Written only off the world
    // origin, so no digest of an op on an untouched offset changes.
    if super::super::spindle_law::turns(world, setup, params) {
        let (_, o) = crate::posting::wcs_context(world, setup);
        if o != [0.0; 3] {
            h.write(b"spindle-origin");
            for v in o {
                w(h, v);
            }
        }
    }
    if super::super::wcs_yaw::op_applies(crate::machine::kind_of_setup(world, setup), params)
        && let Some(deg) = crate::posting::wcs_yaw(world, setup)
    {
        let (_, o) = crate::posting::wcs_context(world, setup);
        h.write(b"wcs-yaw");
        w(h, deg);
        w(h, o[0]);
        w(h, o[1]);
    }
    // #2772 parts 1-2: a stated rotation axis is a moved input of the
    // rotary kinds. The machine's stated lines (and the work offset's
    // origin each is anchored through) move the axis the path turns
    // about, so a change stales the cache. Written only when a line
    // is stated: no stamp of an op on a machine that states none (or
    // with no machine at all) moves. A garbled or leaning stated line
    // rides as its own refusal text - the digest of a refused op is
    // the refusal, never a silent axis.
    if matches!(
        params,
        OpParams::RotaryContour { .. } | OpParams::RotaryParallel { .. } | OpParams::RotaryOffset { .. }
            | OpParams::RotaryFlow { .. }
            | OpParams::RotaryGuided { .. }
    ) {
        match crate::rotary_stated::axis_lines(world, setup, params) {
            Some(Ok(lines)) => {
                h.write(b"rotary-stated-axis");
                for (_, l) in &lines {
                    for v in [l.origin.x, l.origin.y, l.origin.z, l.dir.x, l.dir.y, l.dir.z] {
                        w(h, v);
                    }
                }
                // The anchor itself: a moved work offset moves every
                // stated line with it.
                let (_, o) = crate::posting::wcs_context(world, setup);
                for v in o {
                    w(h, v);
                }
            }
            Some(Err(e)) => {
                h.write(b"rotary-stated-axis");
                h.write(e.to_string().as_bytes());
            }
            None => {}
        }
    }
}
