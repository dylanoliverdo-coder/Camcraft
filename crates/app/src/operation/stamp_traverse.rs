//! The scoped stamp salts of the traverse laws (#2965, #5766, #6021, #3077,
//! #3081, #3083, #3096, #3084, #3100) and the 3D Finish link salt that
//! follows them (#5837), moved out of `stamp_full` with their byte order
//! unchanged (#6021, 400-line files). Provenance: our own
//! staleness design (`stamp`), the scoped-salt pattern.

use super::*;

/// Writes the traverse salts of `params` into `h`, in the order that
/// `stamp_full` wrote them before the move: no stamp moves.
pub(super) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    // #2965: the multi-axis, rotary and cross-drill kinds answer to the
    // first-traverse law now. Only their caches read Stale once; the
    // salt above stays, so no other kind's stamp moves.
    if super::super::first_traverse::newly_judged(params) {
        h.write(b"first-traverse-2965");
    }
    // #5766: an upright drill's hole-to-hole rapid at its R plane is
    // re-read against the program ahead now; only drill caches read Stale.
    // Not `reread_under_plane`: #5837 adds 3D Finish there, with its own salt.
    if matches!(params, OpParams::Drill { cross, .. } if cross.is_empty()) && !super::skip_r_plane_salt() {
        h.write(b"drill-r-plane-prior-5766");
    }
    // #6021: a swarf ruled pose is stated only with its flank proved.
    if let Some(salt) = super::swarf::salt(params) {
        h.write(salt);
    }
    // #3077: the cross drill's first rapid from the turret's index
    // position is judged now; only its caches read Stale once.
    if matches!(params, OpParams::Drill { cross, .. } if !cross.is_empty()) {
        h.write(b"live-traverse-3077");
    }
    // #3081: a 3+2 plane whose tool axis points down toward the table
    // now gets a verdict (it had a note). Only tilted caches read Stale
    // once; the salt above stays, so no other kind's stamp moves.
    if params.tilt().is_some() {
        h.write(b"first-traverse-table-3081");
    }
    // #3083: a mill kind on a mill-turn setup answers to the first-
    // traverse laws now. Only those caches read Stale once; the salt
    // above stays, so no mill's stamp moves.
    if super::super::first_traverse::newly_judged_on(crate::machine::kind_of_setup(world, setup), params) {
        h.write(b"first-traverse-mill-turn-3083");
    }
    // #9950: the first rapid of a drill that a turning post writes goes
    // straight to `R` and is judged against the fixtures. A cache from before
    // holds no verdict for it, so the axial drills of a lathe and a mill-turn
    // read Stale once.
    if super::super::first_traverse_turning::may_answer(crate::machine::kind_of_setup(world, setup), params) {
        h.write(b"first-traverse-lathe-drill-9950");
    }
    // #3096: a rotary kind on a lathe or a mill-turn setup, likewise.
    if super::super::rotary_traverse::newly_judged_on(crate::machine::kind_of_setup(world, setup), params) {
        h.write(b"live-traverse-rotary-3096");
    }
    // #3084: a multi-axis or rotary kind read through every pose of its
    // machine's work-turning rotaries; only those caches read Stale once.
    if super::super::first_traverse_posed::newly_judged(world, setup, params) {
        h.write(b"first-traverse-posed-3084");
    }
    // #3100: a user's own post script that declares its rotary order is
    // taken at its word with a note on the path; a cache made under
    // another post has no note, so it must read Stale once.
    if super::super::first_traverse_posed::post_order(world, setup, params).custom {
        h.write(b"first-traverse-declared-3100");
    }
    // #5837: the 3D Finish links read the prior stock; only 3D Finish
    // caches read Stale once. Last, where `stamp_full` wrote it.
    super::super::finish_links::write(params, h);
}
