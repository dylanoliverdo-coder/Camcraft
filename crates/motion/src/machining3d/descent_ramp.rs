//! The 3-D ladder's Ramp arm (split out of `descent.rs` by #10184): the
//! zig-zag along the first cut at its angle, and the one chord from where
//! the tool stands. A Ramp with no angle of its own takes 2D Pocket's law
//! (#5612): the chord stands only where it is no steeper than the default
//! ramp angle, else the ramp zig-zags along the first cut at that angle.
//! Behind it stand a helix by name and the refusal by name (`descent`'s
//! `fallback`), never a feed straight down into stock ([`dives`]).
//!
//! Provenance: standard CNC linear and zig-zag ramps per public G-code
//! manuals and machining handbooks; the laws are this crate's own
//! (`links::gentle_ramp`, `plunge_law`). No vendor material.

use super::descent::{Ask, from};
use super::descent_place::plunge_at;
use super::descent_retry::{commit_clear, rapid_to_descent, try_push_diag_ramp};
use super::held_refusal::chord_law;
use super::level_ctx::{LevelCtx, dive_link, feed_leg, traverse};
use super::params::Entry3D;
use super::rest_standing::standing;

use crate::approach::{CENTER_CUT_REFUSAL, NO_RAMP_NO_HELIX};
use crate::cl::{Move, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{gentle_ramp, plan_zig_capped};
use crate::machining2d::{PocketStrategy, chord_clears};
use crate::plunge_law;

/// Height slack: stock on a plane does not stand over it.
const Z_EPS: f64 = 1e-6;

/// A planned zig-zag: the stretch, the out-and-back count, its top plane.
pub(super) type Zig = (Vec<Point2>, usize, f64);

/// Is `a` an entry Ramp with no angle of its own (#10184)? A level
/// transition has the level link's angle, the rotary wrap states one for
/// each level (`developed_entry`), and a rest pass keeps its own dive
/// through at most one stepdown, whatever the entry (#8610). Never in the
/// run that asks what the steep chord did (`held_refusal`).
pub(super) fn no_angle(lvl: &LevelCtx, a: &Ask) -> bool {
    a.arm == Entry3D::Ramp && !a.transition && !a.rest && !lvl.p.links.approach.ramp_zigs() && !chord_law()
}

/// The angle of the zig along the first pass: the entry's own, the default
/// ramp angle for a Ramp that sets none, else the level link's.
pub(super) fn zig_angle(lvl: &LevelCtx, a: &Ask) -> f64 {
    let ap = &lvl.p.links.approach;
    if ap.ramp_zigs() || no_angle(lvl, a) { ap.ramp_angle_or_default() } else { lvl.p.links.ramp_angle }
}

/// The ramp's zig-zag along the first pass, where the plain ladder can
/// hold it (a lifted shell has no proof for it): the transition's angle
/// for a transition, the entry's own otherwise.
pub(super) fn zig(lvl: &LevelCtx, a: &Ask, angle: f64, zf: f64) -> Result<(Vec<Point2>, usize), &'static str> {
    if lvl.field.is_some() {
        return Err("the zig-zag ramp is not proved onto a lifted shell");
    }
    plan_zig_capped(a.first_pass, zf - lvl.z, angle, lvl.p.links.approach.ramp_max_len)
        .ok_or("the first cut is too short to ramp at the angle")
}

/// The zig of a Ramp arm: a transition's from the plane above at the level
/// link's angle, or the entry's at its own (M11.3 B).
pub(super) fn ramp_zig(lvl: &LevelCtx, a: &Ask) -> Result<Zig, &'static str> {
    if a.transition {
        zig(lvl, a, lvl.p.links.ramp_angle, a.prev_z).map(|(p, n)| (p, n, a.prev_z))
    } else {
        zig_fallback(lvl, a)
    }
}

/// The fallback zig (M11.3), and the ramp of a Ramp entry: along the first
/// pass at [`zig_angle`].
pub(super) fn zig_fallback(lvl: &LevelCtx, a: &Ask) -> Result<Zig, &'static str> {
    let zf = from(lvl, a, true);
    zig(lvl, a, zig_angle(lvl, a), zf).map(|(p, n)| (p, n, zf))
}

/// Where the one chord of a Ramp with no angle starts, the tool standing
/// over `leg`: only where the chord is inside THIS level's center (islands
/// only grow downward, so the destination's room is a subset of every
/// corridor above it - one test covers the whole interpolated move, M8.1)
/// and no steeper than the default ramp angle. The leg limit takes the
/// chord's last stretch. Never on a lifted shell: the pass start there can
/// stand up to one stepdown under the level's plane, and that last drop
/// went down at up to 27 degrees or straight.
pub(super) fn chord_start(lvl: &LevelCtx, a: &Ask, leg: Point2) -> Option<Point2> {
    if lvl.field.is_some() || !no_angle(lvl, a) || !chord_clears(lvl.cen, leg, a.entry) {
        return None;
    }
    let s = lvl.p.links.approach.ramp_start(leg, a.entry);
    let s = if chord_clears(lvl.cen, s, a.entry) { s } else { leg };
    gentle_ramp((s.x - a.entry.x).hypot(s.y - a.entry.y), from(lvl, a, true) - lvl.z).then_some(s)
}

/// Is the whole tool disc at `xy` clear of stock down to `z`: by the first
/// `posted` moves of `b`, or by the stock that stands there now, where the
/// run knows it?
pub(super) fn open_column(b: &PathBuilder, lvl: &LevelCtx, posted: usize, xy: Point2, z: f64) -> bool {
    let known = lvl.rest.is_some() && lvl.now.is_some();
    plunge_law::disc_cleared(b.moves().get(..posted).unwrap_or(&[]), xy, z, lvl.p.tool_diameter * 0.5)
        || (known && standing(b, lvl, &[xy], 0.0, z) <= z + Z_EPS)
}

/// Does a feed straight down among the moves of `b` since `n0` take stock
/// that stands under `top`?
pub(super) fn dives(b: &PathBuilder, lvl: &LevelCtx, n0: usize, top: f64) -> bool {
    b.moves().iter().enumerate().skip(n0).any(|(i, m)| {
        m.kind == MoveKind::Plunge && m.to.z < top - Z_EPS && !open_column(b, lvl, i, Point2::new(m.to.x, m.to.y), m.to.z)
    })
}

/// The steepest feed into stock between the bottom of a helix (the first
/// `landed` moves of `b`) and the first tool diameter of the cut behind it,
/// where that is steeper than the default ramp angle. The helix lands on the
/// tip of a disc wider than the tool's, so on a lifted shell it can end up
/// to one stepdown over the pass start (#10184), and the link or the first
/// cut takes that drop. The plain ladder has one plane, and no drop.
pub(super) fn last_drop(b: &PathBuilder, lvl: &LevelCtx, a: &Ask, landed: usize) -> Option<Move> {
    lvl.field?;
    let (far, n1) = (lvl.p.tool_diameter, b.moves().len());
    let len = |m: &Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
    // The cut itself, walked as the ladder walks it, on a copy.
    let (settle, mut t) = (lvl.settle.get(), b.clone());
    for q in a.first_pass.iter().skip(1) {
        if t.moves().iter().skip(n1).map(len).sum::<f64>() >= far {
            break;
        }
        feed_leg(&mut t, lvl, *q, 0.0);
    }
    lvl.settle.set(settle);
    let (mut cut, mut worst) = (0.0, None::<(f64, Move)>);
    for (i, m) in t.moves().iter().enumerate().skip(landed) {
        if cut >= far {
            break;
        }
        let (run, drop) = (len(m), m.from.z - m.to.z);
        if i >= n1 {
            cut += run;
        }
        if m.kind != MoveKind::Feed || drop <= Z_EPS || gentle_ramp(run, drop) {
            continue;
        }
        let steep = drop.atan2(run);
        if worst.as_ref().is_none_or(|(w, _)| steep > *w) && !open_column(&t, lvl, i, Point2::new(m.to.x, m.to.y), m.to.z) {
            worst = Some((steep, *m));
        }
    }
    worst.map(|(_, m)| m)
}

/// Did the one chord from where the tool stands feed it down to this level
/// before #10184? Asked for a tool that is not centre-cutting, on a lifted
/// shell with no ramp angle. The steps between the rings of a shell are steep
/// too (#10235): such a tool gets no new way onto them. Where the chord fed
/// it down, or was itself refused ([`chord_refused`]), the operation is
/// refused; where a helix did, the helix stays.
pub(super) fn chord_fed(b: &PathBuilder, lvl: &LevelCtx, a: &Ask) -> bool {
    let leg = Point2::new(b.at().x, b.at().y);
    let run = (leg.x - a.entry.x).hypot(leg.y - a.entry.y);
    if a.restart || run <= Z_EPS || !chord_clears(lvl.cen, leg, a.entry) {
        return false;
    }
    let s = lvl.p.links.approach.ramp_start(leg, a.entry);
    let s = if chord_clears(lvl.cen, s, a.entry) { s } else { leg };
    try_push_diag_ramp(&mut b.clone(), lvl, a, leg, s, from(lvl, a, true)) || chord_refused(b, lvl, a, leg, s)
}

/// Was that chord refused, as a plunge of a tool that is not centre-cutting?
/// Its last part, one tool radius long, went down onto the tip of the shell:
/// by a feed, or by a hop and a plunge where the feed was not proved. A helix
/// there let go what the refusal held. Walked on a copy; nothing is posted.
fn chord_refused(b: &PathBuilder, lvl: &LevelCtx, a: &Ask, leg: Point2, s: Point2) -> bool {
    let (p, z0, e) = (lvl.p, from(lvl, a, true), a.entry);
    if standing(b, lvl, &[s, e], 0.0, z0) > z0 {
        return false;
    }
    let (n0, settle, mut t) = (b.notes().len(), lvl.settle.get(), b.clone());
    let posted = commit_clear(&mut t, |t| {
        let hopped = (s.x != leg.x || s.y != leg.y) && traverse(t, lvl, s);
        rapid_to_descent(t, lvl, s, z0, a.restart, hopped);
        let f = 1.0 - p.tool_diameter * 0.5 / (e.x - s.x).hypot(e.y - s.y);
        if f > 0.0 {
            let q = Point2::new(s.x + (e.x - s.x) * f, s.y + (e.y - s.y) * f);
            t.push(MoveKind::Feed, Point3::new(q.x, q.y, lvl.z), Some(p.links.approach.descent_feed(p.feed)));
            dive_link(t, lvl, q, e);
        } else {
            feed_leg(t, lvl, e, 0.0);
        }
        true
    });
    lvl.settle.set(settle);
    posted && t.notes().iter().skip(n0).any(|n| n.starts_with(CENTER_CUT_REFUSAL))
}

/// Where a keep-down link takes a tool that is not centre-cutting on a lifted
/// shell, for a Ramp with no angle: where that chord began (`None`: no such
/// chord). [`chord_fed`] and the helix are then asked from the same place as
/// before #10184, so what was refused there stays refused.
pub(super) fn chord_from(lvl: &LevelCtx, a: &Ask, leg: Point2) -> Option<Point2> {
    let ap = &lvl.p.links.approach;
    let was = !ap.center_cutting && lvl.field.is_some() && no_angle(lvl, a);
    was.then(|| if chord_clears(lvl.cen, leg, a.entry) { ap.ramp_start(leg, a.entry) } else { plunge_at(lvl, a).unwrap_or(a.entry) })
}

/// Said once where a level of the operation's own rest passes goes straight
/// down although the entry is a Ramp with no angle (#8610, #10184).
const REST_DIVE: &str = "entry: the rest passes go straight down, not on the ramp, where the stock is not proved clear";

/// Name that dive, where the column is not proved clear.
pub(super) fn name_rest_dive(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask) {
    let ramp = no_angle(lvl, &Ask { rest: false, ..*a });
    if ramp && !a.air && !open_column(b, lvl, b.moves().len(), a.entry, lvl.tip(a.entry, 0.0)) {
        b.note_once(REST_DIVE);
    }
}

/// What stays where the user leaves the Ramp with no angle: said in each
/// refusal of it, because most of those jobs then dive or feed steeply.
pub(super) const LOOK_FIRST: &str = "With another entry or a set ramp angle the tool can go straight down or steeply into the stock there, and the last levels of Rest roughing go straight down: look at the path first";

/// Refuse the operation: a Ramp with no angle finds no ramp and no helix at
/// `what`. The way out keeps this same Ramp, so it posts no dive of its own;
/// another entry does, and the text says so.
pub(super) fn refuse(b: &mut PathBuilder, lvl: &LevelCtx, what: &str) {
    let way = if lvl.field.is_some() {
        "turn Offset shells off"
    } else if lvl.p.strategy == PocketStrategy::Waterline {
        "try a smaller helix radius"
    } else {
        "try the Waterline strategy or a smaller helix radius"
    };
    b.note_once(&format!("{NO_RAMP_NO_HELIX} - {what}, onto Z {:.3}; {way}. {LOOK_FIRST}", lvl.z));
}

#[cfg(test)]
#[path = "descent_ramp_tests.rs"]
mod tests;
