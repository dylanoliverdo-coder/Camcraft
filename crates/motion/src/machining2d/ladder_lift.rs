//! A lower level's descent after a lift (#6138, #9269): the start over the
//! floor above, and the floor plan that stands in where the lifted one does not
//! pass. Split out of `ladder_links.rs` at the 400-line seam.
//!
//! Provenance: our own plan law (`descent.rs`) and the crossing law of
//! `verify::crossing`. No vendor material consulted.

use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geo2d::Point2;

use super::super::blend_rest;
use super::super::descent::{Cuts, Descent, Lvl, plan, push, start};
use super::super::descent_dive::moves_clear;
use super::super::levels::{Cert, Motion};
use super::super::start_plane::{feed_to_floor, lifted_from, lifted_ramp_top, rapids_under};
use super::LevelWalk;

#[path = "vault_helix.rs"]
mod vault_helix;
pub(super) use vault_helix::over_a_high_floor;
use vault_helix::{first_on_orbit, one_turn_more, over_a_steeper_turn, ring_descent_clear};

/// [`post_lifted`], and the note of each straight feed that is new (#9219).
/// The descent is posted a second time, on a copy, with no blend rest read:
/// a deep straight feed through the rest that this copy has too was always
/// there and stays unnamed. The vault-ring law (#9269) is the descent
/// itself. This wrapper only names feeds. It does not replace that law.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_lifted(b: &mut PathBuilder, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Cuts {
    let n0 = b.moves_len();
    let before = m.blend_rest.is_some().then(|| b.clone());
    let cuts = post_lifted(b, arm, zig, l, leg, lv, tz, m);
    let deep = blend_rest::deep_feeds(b.moves(), n0, lv.prev_z, m);
    if let Some(mut blind) = before.filter(|_| !deep.is_empty()) {
        post_lifted(&mut blind, arm, zig, l, leg, lv, tz, &m.clone().with_blend_rest(None, f64::NAN));
        let had = blend_rest::deep_feeds(blind.moves(), n0, lv.prev_z, m);
        for f in deep.iter().filter(|f| !had.iter().any(|h| h.covers(f))) {
            blend_rest::name_feed(b, f);
        }
    }
    cuts
}

/// Plan and post a lower level's descent from [`lifted_from`] after a lift
/// to `tz` (#6138). The band between the floor above and the plunge height
/// over it is cut air, but an arm that runs through it can cross an earlier
/// entry of a different shape there (the verifier's Crossing law), or no
/// longer fit where the arm from the floor did. Then the arm starts on the
/// floor above as before, and the band over its start is fed straight down
/// at the plunge feed, named: never a rapid to the floor.
///
/// A vault ring reads its crossings by the law its descents are filed by, and
/// never flies the floor plan over stock that stands more than one step over
/// that floor (#9269): the lifted plan stands there, from over the stock on an
/// orbit no level above flew, and a crossing it makes refuses the op. Over a
/// steeper last turn it drops one stepdown a turn (`over_a_steeper_turn`).
/// That block is unchanged. A pocket ladder (no vault ring) also starts over
/// blend rest that stands above the previous floor (#9219).
#[allow(clippy::too_many_arguments)]
fn post_lifted(b: &mut PathBuilder, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Cuts {
    let mut from = lifted_from(lv.prev_z, tz, m.links.approach.plunge_height);
    let mut d = plan(arm, zig, l, leg, lv.z, from, m);
    // A vault ring, by its stepdown. This law stays whole (#9269).
    let vault = if let Cert::RingDisk { stepdown, .. } = l.cen { Some(*stepdown) } else { None };
    if let Some(stepdown) = vault {
        if first_on_orbit(b.moves(), &d, lv.z) {
            // `from` moves too: with plunge height 0 this start is the only
            // lift, and the crossings below are read for a lifted plan.
            let a = &m.links.approach;
            let top = a.stock_top.map_or(m.top_z, |s| s.max(m.top_z));
            from = lifted_ramp_top(top, a.plunge_height, lv.prev_z, tz);
            d = plan(arm, zig, l, leg, lv.z, from, m);
        }
        d = over_a_steeper_turn(b.moves(), d, lv.z, stepdown, lv.prev_z >= m.clearance_z);
    }
    if from <= lv.prev_z {
        return push(b, &d, l, lv.z, tz, m);
    }
    // #9219: blend rest at the start stands over the previous floor, so a
    // pocket descent starts from over that rest. A vault ring does not take
    // this replan. Its law above is the descent.
    let mut over_rest: Option<Lvl> = None;
    if vault.is_none()
        && let Some((raised, top)) = blend_rest::plan_over(b, &d, arm, zig, l, leg, lv, tz, m)
    {
        d = raised;
        over_rest = Some(Lvl {
            cen: l.cen,
            passes: l.passes,
            pass: l.pass,
            walk: l.walk,
            mat_top: top,
            lift_mat_top: l.lift_mat_top,
        });
    }
    let lifted = over_rest.as_ref().unwrap_or(l);
    let clears = |b: &PathBuilder, d: &Descent, level: &Lvl| {
        if vault.is_some() { ring_descent_clear(b, d, level, lv.z, tz, m) } else { moves_clear(b, d, level, lv.z, tz, m) }
    };
    let clear = clears(b, &d, lifted);
    if clear && stand_down(&d) == StandDown::None {
        return push(b, &d, lifted, lv.z, tz, m);
    }
    // Only where the lift made the crossing or a worse stand-in (a ramp to
    // depth, say, starts over the top on both plans): the floor plan where
    // it is clear, and where the lifted one crosses or the floor one stands
    // down less. A short ramp along the first cut that fits from the
    // floor but not from the plunge height over it stays a ramp: the lift
    // never turns it into an axial dive into the uncut stock of the level.
    // The floor plan keeps the level's own material top. The raised top is
    // only the lifted plan's.
    let d0 = plan(arm, zig, l, leg, lv.z, lv.prev_z, m);
    let high = vault.is_some() && over_a_high_floor(b.moves(), &d0, lv.prev_z, lv.z);
    if high || (clear && stand_down(&d0) >= stand_down(&d)) || !clears(b, &d0, l) {
        // #9269: one try with one turn more before a crossing refuses the op.
        // Where that one crosses too, the plan as it was names the crossing.
        if let (false, Some(stepdown)) = (clear, vault) {
            d = one_turn_more(d, lv.z, stepdown, |d| clears(b, d, lifted));
        }
        return push(b, &d, lifted, lv.z, tz, m);
    }
    let n0 = b.moves_len();
    let mut fed = b.clone();
    let at = start(&d0, l, leg, m);
    // #9219: the rapid stops over the rest, and the feed goes through it, so
    // the centre-cutting law reads the rest too. `from` stays the planned
    // stop: a later rapid under it is still refused. A vault ring keeps
    // `from` (the law above).
    let stop = if vault.is_none() && m.blend_rest.is_some() {
        let stand = blend_rest::rapid_top(b, at, lv.prev_z, m);
        if let Some(refused) = blend_rest::not_center_cutting(b, at, stand, lifted, leg, lv, tz, m) {
            return push(b, &refused, lifted, lv.z, tz, m);
        }
        lifted_from(stand, tz, m.links.approach.plunge_height)
    } else {
        from
    };
    feed_to_floor(&mut fed, at, tz, stop, lv.prev_z, m.links.approach.plunge(m.plunge_feed));
    let cuts = push(&mut fed, &d0, l, lv.z, lv.prev_z, m);
    if rapids_under(&fed, n0, from) {
        // The floor plan re-routed (a helix that crosses, say) and would
        // rapid down to the floor again: the lifted plan stands, and the
        // verifier names any crossing it makes.
        return push(b, &d, lifted, lv.z, tz, m);
    }
    *b = fed;
    cuts
}

/// How far the asked arm stood down, least first: not at all, to a named
/// fallback arm, to an axial dive into the stock (a substituted dive, or a
/// named plunge into material), or to a refusal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum StandDown {
    None,
    Fallback,
    Dive,
    Refused,
}

/// The [`StandDown`] of a planned descent.
fn stand_down(d: &Descent) -> StandDown {
    match d {
        Descent::Refused(_) => StandDown::Refused,
        Descent::Sub(_) => StandDown::Dive,
        Descent::Named(inner, _) => match **inner {
            Descent::Plunge(_) => StandDown::Dive,
            _ => stand_down(inner).max(StandDown::Fallback),
        },
        Descent::XyArc(inner, _) => stand_down(inner),
        _ => StandDown::None,
    }
}
