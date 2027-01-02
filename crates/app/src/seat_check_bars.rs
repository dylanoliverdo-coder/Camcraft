//! Where the two bars of a pair of parallels stand, and does the part lie over them
//! (#9536, `seat_check`).
//!
//! - **The bars where they stand**: the place of the pair across the jaws, its own distance
//!   and its own turn. Not the faces of the jaws: a stock can be narrower over the pair than
//!   it is in the jaws, and a pair can be narrower than the jaws stand apart.
//! - **A pair with no stock over its bars is spare**: it says nothing of the height at which
//!   the part lies. Its place in the vise and its floor are read all the same.
//! - **A pair that the seat moves is read where it goes too** ([`bring`]): jaws that do not
//!   touch the stock close on it, and the pair stands under it then.
//! - **In doubt it carries**: a tilted pair, and a cut stock within one cell of a bar.
//!
//! Provenance: our own geometry over `vise_grip`; a pair beside the part is plain shop
//! practice.

use super::shims::{Kind, Shim};
use super::{Scene, Steel};
use crate::held_stock::{Foot, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// The two bars of the pair `steel`, in its own frame; `None` when it is tilted.
pub(super) fn where_they_stand(steel: &Steel, rails: Rails, spacing: f64) -> Option<[(Plan, Foot); 2]> {
    let own = Plan::of(&steel.at)?;
    let bars = Rails { along: 0.0, ..rails }.feet(around(0.0, spacing + 2.0 * rails.thickness));
    Some(bars.map(|foot| (own, foot)))
}

/// Does stock stand over one of the bars of the pair `steel`, where it stands?
pub(super) fn carry(s: &Scene, steel: &Steel, rails: Rails, spacing: f64) -> bool {
    where_they_stand(steel, rails, spacing).is_none_or(|bars| bars.iter().any(|(plan, foot)| s.held.stands_over(plan, *foot)))
}

/// The two bars when the jaws of a vise that is now open `opening` close on the faces `on`:
/// against the jaws, where they stand so now or do not fit between them, else in the middle.
/// `seat_check_vise::steps` moves the pair there.
pub(super) fn where_they_go(rails: Rails, spacing: f64, opening: f64, on: Range) -> [Foot; 2] {
    let wide = spacing + 2.0 * rails.thickness;
    let against = wide > on.1 - on.0 + TOL || (wide - opening).abs() <= TOL;
    rails.feet(if against { on } else { around(0.5 * (on.0 + on.1), wide) })
}

/// Mark each pair of `all` that the seat of the vise `p` on `plan` moves, and let it carry
/// where it goes too. The seat moves each pair when the jaws do not touch the stock at the
/// heights `z`, and one that stands in a jaw always. Both have a finding for sure, so this
/// decides the seat that is offered, never if there is a word.
pub(super) fn bring(all: &mut [Shim], s: &Scene, p: &ViseParams, plan: &Plan, z: Range) {
    if !all.iter().any(|t| matches!(t.kind, Kind::Bars { .. })) {
        return;
    }
    let (jaws, wide) = (vise_grip::jaws(p), around(0.0, p.jaw_width));
    let faces = |z: Range| s.held.faces(plan, z, wide).ok().flatten();
    let now = faces(z);
    let open = now.is_none_or(|on| !super::vise_seat::touches(super::vise_seat::gaps(jaws, on), s.held.tol));
    let on: Vec<Range> = now.into_iter().chain(if open { faces((s.all.min.z, s.all.max.z)) } else { None }).collect();
    for t in all.iter_mut() {
        let Kind::Bars { rails, spacing, along: true } = t.kind else { continue };
        if !open && t.jaw <= TOL {
            continue;
        }
        t.goes = Some(p.opening);
        t.carries |= on.iter().flat_map(|on| where_they_go(rails, spacing, p.opening, *on)).any(|foot| s.held.stands_over(plan, foot));
    }
}
