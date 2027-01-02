//! The 3-D ladder's descents onto a level (moved out of `ladder.rs` by
//! M11.2 C; M11.3 gives them the approach parameters and the one-entry
//! law): ramp chord or zig-zag ramp, the vertical-plane arc, the helix
//! at its radius and pitch - placed to close ON the pass start where it
//! fits there - the axial plunge at the pass start off the wall or in
//! the floor's room, each starting just over the material and traversing
//! at the plane the user's level link chose. [`start`] answers where a
//! descent begins, so a keep-down link knows what to reach. Where an
//! entry lands (helix spot, plunge spot) is `descent_place`.
//!
//! Provenance: standard CNC entry motions (plunge, linear and zig-zag
//! ramp, helical interpolation, circular ramp) per public G-code manuals
//! and machining handbooks; the legality laws are M8.1's superset law and
//! the shell's tip law (`machining3d::shell`). No vendor material.

use super::descent_place::{Hel, find_clear_helix, helix, plunge_at, probe_helix};
use super::descent_ramp::{
    chord_fed, chord_from, chord_start, dives, last_drop, name_rest_dive, no_angle, open_column, ramp_zig, refuse, zig_angle, zig_fallback,
};
use super::descent_retry::{prior_plane, push_zig_at, rapid_to_descent, try_push_arc, try_push_diag_ramp, try_push_zig};
use super::held_refusal::steep_chord;
use super::level_ctx::{LevelCtx, dive_link, substituted_dive, traverse};
use super::params::Entry3D;
use super::rest_standing::{deep_bite, feed_axial, rest_top, standing};

use crate::approach::{CENTER_CUT_REFUSAL, NOT_CENTER_CUTTING};
use crate::cl::{MoveKind, PathBuilder};
use crate::entry::helix_about;
use crate::entry_arc::{arc_lead_swept, pts_dir};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{chord_clears, ARC_FIT_TOL};
use crate::plunge_law;

/// One level's descent: the motion and how it reads the level.
pub(super) struct Ask<'a> {
    pub arm: Entry3D,
    /// The angle-bounded zig-zag (a Ramp transition) and the pitched
    /// helix - a user's level transition, never the first entry.
    pub transition: bool,
    /// A rest pass: every arm stands down to the wall dive.
    pub rest: bool,
    pub entry: Point2,
    pub first_pass: &'a [Point2],
    pub prev_z: f64,
    /// The previous cut level's plane, `None` before any cut.
    pub prev_cut: Option<f64>,
    /// Issue #1950: `entry` is proved in the air outside the stock - a
    /// plain plunge there, for every arm (it bores into nothing).
    pub air: bool,
    /// Whether this ask is a pass restart inside a level (`reenter`) rather
    /// than an inter-level transition.
    pub restart: bool,
}

/// The plane a descent starts from (M11.3, #3671): on the first level the top
/// of the material (Top Z, or the carried stock over it, #4749) plus the plunge height (air above by the generator's
/// contract), on later levels the plane above plus the plunge height,
/// capped under the traverse plane - or, for a plain-ladder ramp to depth,
/// the top of the cut again plus the plunge height. Pass restarts inside
/// a level start at the cut plane above (`a.prev_z`).
pub(super) fn from(lvl: &LevelCtx, a: &Ask, ramp: bool) -> f64 {
    let p = lvl.p;
    let ap = &p.links.approach;
    if a.restart {
        if a.prev_cut.is_none() || (ramp && ap.ramp_to_depth && lvl.field.is_none()) {
            (p.material_top() + ap.plunge_height).min(a.prev_z)
        } else {
            a.prev_z
        }
    } else {
        let top = if ramp && ap.ramp_to_depth && lvl.field.is_none() {
            p.material_top()
        } else {
            mat_top(lvl, a)
        };
        (top + ap.plunge_height).min(lvl.tz)
    }
}

/// The material's top under a plunge at this level: the plane above on
/// the plain ladder; on a lifted shell (whose previous level may have cut
/// higher than its plane) and on the first level, the top of the
/// material - the carried stock's top where it stands over Top Z (#4749).
pub(super) fn mat_top(lvl: &LevelCtx, a: &Ask) -> f64 {
    match (lvl.field, a.prev_cut) {
        (None, Some(pz)) => pz,
        _ => lvl.p.material_top(),
    }
}

/// The axial feed onto `(xy, z_tip)`: a rapid to the plunge height over
/// the material first (held under the retract plane), then the feed. Stock
/// that stands higher there now lifts the rapid over it, and the feed takes
/// at most one stepdown of it at a time (#8610, [`feed_axial`]).
pub(super) fn feed_down(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, xy: Point2, z_tip: f64, feed: f64) {
    let h = lvl.p.links.approach.plunge_height;
    let top = mat_top(lvl, a);
    let hz = (top + h).min(lvl.hop_z.max(top));
    let stands = if a.air { hz } else { standing(b, lvl, &[xy], 0.0, hz) };
    let hz = if stands > hz { (stands + h).min(lvl.hop_z.max(stands)) } else { hz };
    if h > 0.0 && hz.is_finite() && hz < b.at().z && hz > z_tip {
        b.push(MoveKind::Rapid, Point3::new(xy.x, xy.y, hz), None);
    }
    let ap = &lvl.p.links.approach;
    // `a.air`: the disc is proved clear of the stock here (`hsm::air_at`), which the cleared columns cannot show.
    if a.air {
        b.push(MoveKind::Plunge, Point3::new(xy.x, xy.y, z_tip), Some(feed));
        return;
    }
    plunge_law::guard(b, ap.center_cutting, lvl.p.tool_diameter * 0.5, xy, z_tip, rest_top(lvl, xy, z_tip, top), "a plunge");
    feed_axial(b, lvl, xy, z_tip, feed);
}

pub(super) fn arc_from(lvl: &LevelCtx, a: &Ask, z0: f64) -> Result<crate::entry_arc::ArcLead, &'static str> {
    let ap = &lvl.p.links.approach;
    match lvl.field {
        Some(_) => Err("the arc entry is not proved onto a lifted shell"),
        None => pts_dir(a.entry, a.first_pass)
            .ok_or("the first cut has no direction to be tangent to")
            .and_then(|d| {
                let ok = |s, q| chord_clears(lvl.cen, s, q);
                let r = ap.arc_nominal(lvl.p.tool_diameter);
                arc_lead_swept(a.entry, d, z0, lvl.z, r, ap.arc_sweep_rad(), ARC_FIT_TOL, ok)
            }),
    }
}

fn arc(lvl: &LevelCtx, a: &Ask) -> Result<crate::entry_arc::ArcLead, &'static str> {
    arc_from(lvl, a, from(lvl, a, false))
}

/// Where the descent `a` begins in XY with the tool standing over `leg`.
pub(super) fn start(lvl: &LevelCtx, a: &Ask, leg: Point2) -> Point2 {
    let sub = || plunge_at(lvl, a).unwrap_or(a.entry);
    if a.rest || a.air {
        return a.entry;
    }
    let cc = lvl.p.links.approach.center_cutting;
    match a.arm {
        Entry3D::Ramp if steep_chord(lvl, a) => {
            if chord_clears(lvl.cen, leg, a.entry) { lvl.p.links.approach.ramp_start(leg, a.entry) } else { sub() }
        }
        Entry3D::Ramp => match (chord_start(lvl, a, leg).or_else(|| chord_from(lvl, a, leg)), ramp_zig(lvl, a)) {
            (Some(s), _) => s,
            (None, Ok(_)) => a.entry,
            // #10184: a helix stands in for a ramp with no angle.
            (None, Err(_)) if no_angle(lvl, a) => helix(lvl, a).map_or_else(|_| sub(), |h| h.start),
            (None, Err(_)) => sub(),
        },
        Entry3D::Arc => arc(lvl, a).map_or_else(|_| sub(), |l| l.start),
        Entry3D::Helix => helix(lvl, a).map_or_else(|_| if zig_fallback(lvl, a).is_ok() { a.entry } else { sub() }, |h| h.start),
        Entry3D::Plunge if !cc => helix(lvl, a).map_or(a.entry, |h| h.start),
        Entry3D::Plunge => sub(),
    }
}

/// Post a helix and its link (if it did not close on the pass start). On a
/// lifted shell the bottom of the helix can stand over the pass start: a
/// Ramp with no angle of its own then takes no helix ([`last_drop`],
/// #10184), and each other entry names the drop.
fn push_helix(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, h: &Hel) -> Option<Point2> {
    let settle = lvl.settle.get();
    let mut trial = b.clone();
    let (dove, landed) = fly_helix(&mut trial, lvl, a, h);
    if let Some(m) = landed.and_then(|n| last_drop(&trial, lvl, a, n)) {
        if no_angle(lvl, a) {
            lvl.settle.set(settle);
            return fallback(b, lvl, a, "the helix ends over the pass start", true);
        }
        let (drop, run) = (m.from.z - m.to.z, (m.to.x - m.from.x).hypot(m.to.y - m.from.y));
        trial.note(format!(
            "entry: the helix ends over the pass start - behind it a feed goes down {drop:.3} mm into stock at {:.0} degrees, onto ({:.3}, {:.3}) Z {:.3}",
            drop.atan2(run).to_degrees(),
            m.to.x,
            m.to.y,
            m.to.z
        ));
    }
    *b = trial;
    dove
}

/// [`push_helix`]'s motion: where it dove when not on the pass start, and
/// the count of moves up to the bottom of the helix (`None`: a stand-in
/// was posted, which answers for itself).
fn fly_helix(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, h: &Hel) -> (Option<Point2>, Option<usize>) {
    let p = lvl.p;
    let ap = &p.links.approach;
    let z0 = from(lvl, a, false);
    let pick = |z_top: f64| {
        probe_helix(b, lvl, a, h, z_top)
            .map(|flight| (Hel { start: h.start, center: h.center, turns: h.turns, r: h.r }, flight))
            .or_else(|| find_clear_helix(b, lvl, a, z_top))
    };
    let (chosen, z_hel, turns, z_start, add_margin) = if let Some((c, (zh, t, z))) = pick(z0) {
        (c, zh, t, z, a.restart || z > z0)
    } else if let Some(pz) = prior_plane(lvl, a, false, z0)
        && let Some((c, (zh, t, z))) = pick(pz)
    {
        (c, zh, t, z, true)
    } else {
        let why = if lvl.field.is_some() {
            "the shell lifts legs the bore would cross"
        } else {
            "the bore would cross an earlier cut"
        };
        return (fallback(b, lvl, a, why, true), None);
    };
    let hopped = traverse(b, lvl, chosen.start);
    if chosen.r < p.helix_radius {
        b.note_once(&format!(
            "entry: the helix fits only under its radius - flown at {:.3} mm, within the minimum radius",
            chosen.r
        ));
    }
    rapid_to_descent(b, lvl, chosen.start, z_start, add_margin, hopped);
    helix_about(b, chosen.start, chosen.center, z_start, z_hel, turns, ap.descent_feed(p.feed), !ap.helix_cw);
    let landed = Some(b.moves().len());
    if chosen.start.x == a.entry.x && chosen.start.y == a.entry.y {
        return (None, landed);
    }
    dive_link(b, lvl, chosen.start, a.entry);
    (Some(chosen.start), landed)
}

/// Post the zig, crossing-free where it can be; `false` where the stock
/// that stands along it leaves no room to ramp down from its top (#8610).
pub(super) fn push_zig3(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, pre: &[Point2], n: usize, zf: f64) -> bool {
    let angle = zig_angle(lvl, a);
    try_push_zig(b, lvl, a, pre, n, zf, angle) || push_zig_at(b, lvl, a, (pre, n, zf), angle, a.restart)
}

/// Said where a motion stands down for stock no level above cut (#8610).
pub(super) const STANDS: &str = "stock stands there that no level above cut";

/// Why a ramp from `z0` along `pts` stands down: the stock that
/// stands there now, else `cross`, an earlier cut in its way.
fn blocked(b: &PathBuilder, lvl: &LevelCtx, pts: &[Point2], z0: f64, cross: &'static str) -> &'static str {
    if standing(b, lvl, pts, 0.0, z0) > z0 { STANDS } else { cross }
}

/// The stand-in when the asked arm cannot be honored (M11.3's order): a
/// failed helix rides the zig along the first pass; a tool that is not
/// centre-cutting takes the helix, then the zig, or the op is refused by
/// name; otherwise M8.1's substituted dive. A dive through more than one
/// stepdown of standing stock takes the helix, then the zig, too (#8610).
/// A Ramp with no angle of its own never dives into stock (#10184,
/// [`fallback_no_angle`]).
pub(super) fn fallback(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, why: &str, tried_helix: bool) -> Option<Point2> {
    let ap = &lvl.p.links.approach;
    let cc = ap.center_cutting;
    if cc && no_angle(lvl, a) {
        return fallback_no_angle(b, lvl, a, why, tried_helix);
    }
    if !cc && no_angle(lvl, a) && lvl.field.is_some() && chord_fed(b, lvl, a) {
        b.note_once(&format!("{CENTER_CUT_REFUSAL} - {why}, onto Z {:.3}; turn Offset shells off", lvl.z));
        return None;
    }
    let spot = plunge_at(lvl, a);
    let dive = spot.unwrap_or(a.entry);
    let deep = deep_bite(b, lvl, dive, lvl.tip(dive, 0.0)).is_some();
    if (!cc || deep)
        && !tried_helix
        && let Ok(h) = helix(lvl, a)
    {
        let who = if cc { format!("entry: {why}") } else { format!("{NOT_CENTER_CUTTING} ({why})") };
        b.note_once(&format!("{who} - helix entry instead"));
        return push_helix(b, lvl, a, &h);
    }
    if (tried_helix || !cc || deep)
        && let Ok((pre, n, zf)) = zig_fallback(lvl, a)
        && try_push_zig(b, lvl, a, &pre, n, zf, zig_angle(lvl, a))
    {
        let note = if cc && !tried_helix {
            format!("entry: {why} - ramp along the first cut instead")
        } else if cc {
            format!("entry: {why} - the helix stands down to a ramp along the first cut")
        } else {
            format!("{NOT_CENTER_CUTTING} ({why}) - ramp along the first cut instead")
        };
        b.note_once(&note);
        return None;
    }
    if !cc {
        let way = if no_angle(lvl, a) && lvl.field.is_some() { "; turn Offset shells off" } else { "" };
        b.note_once(&format!("{CENTER_CUT_REFUSAL} - {why}, and no helix or ramp fits onto Z {:.3}{way}", lvl.z));
        return None;
    }
    substituted_dive(b, lvl, a.entry, spot, why)
}

/// [`fallback`] for a Ramp with no angle of its own whose ramp at the
/// default angle does not fit for `why` (#10184, the 2-D law of #5612): the
/// helix by name, else the operation is refused by name. The dive stands in
/// only down a column that is clear of stock.
fn fallback_no_angle(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, why: &str, tried_helix: bool) -> Option<Point2> {
    let (n0, top, settle) = (b.moves().len(), mat_top(lvl, a), lvl.settle.get());
    if !tried_helix && let Ok(h) = helix(lvl, a) {
        let mut trial = b.clone();
        trial.note_once(&format!("entry: {why} - helix entry instead"));
        let dove = push_helix(&mut trial, lvl, a, &h);
        // A helix that does not link to the pass start dives again there.
        if !dives(&trial, lvl, n0, top) {
            *b = trial;
            return dove;
        }
        lvl.settle.set(settle);
    }
    let spot = plunge_at(lvl, a);
    let dive = spot.unwrap_or(a.entry);
    if open_column(b, lvl, n0, dive, lvl.tip(dive, 0.0)) {
        let mut trial = b.clone();
        let dove = substituted_dive(&mut trial, lvl, a.entry, spot, why);
        if !dives(&trial, lvl, n0, top) && last_drop(&trial, lvl, a, n0).is_none() {
            *b = trial;
            return dove;
        }
    }
    refuse(b, lvl, why);
    None
}

/// Post the descent onto `a.entry` at the level, traversing at `lvl.tz`.
pub(super) fn descend(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask) -> Option<Point2> {
    let p = lvl.p;
    let ap = &p.links.approach;
    let entry = a.entry;
    let at = b.at();
    let leg = Point2::new(at.x, at.y);
    if a.rest || a.air {
        // The rest ladder's entry (and #1950's air entry, its tool disc
        // clear of the stock): it starts inside planes the coarse
        // run already swept, so it rides the vertical dive at the wall
        // entry the nesting law specced. Not through more than one stepdown
        // of stock that no level above cut (#8610).
        if !a.air && deep_bite(b, lvl, entry, lvl.tip(entry, 0.0)).is_some() {
            return fallback(b, lvl, a, STANDS, false);
        }
        name_rest_dive(b, lvl, a);
        traverse(b, lvl, entry);
        feed_down(b, lvl, a, entry, lvl.tip(entry, 0.0), p.plunge_feed);
        return None;
    }
    match a.arm {
        // Only asked, never posted (`held_refusal`): the one chord from
        // where the tool stands, as steep as it is.
        Entry3D::Ramp if steep_chord(lvl, a) => {
            if !ap.center_cutting && (leg.x - entry.x).hypot(leg.y - entry.y) <= 1e-6 {
                return fallback(b, lvl, a, "the ramp has no run - it is a plunge", false);
            }
            if !chord_clears(lvl.cen, leg, entry) {
                return fallback(b, lvl, a, "the ramp's chord is blocked", false);
            }
            let s = ap.ramp_start(leg, entry);
            let s = if chord_clears(lvl.cen, s, entry) { s } else { leg };
            let z0 = from(lvl, a, true);
            if !try_push_diag_ramp(b, lvl, a, leg, s, z0) {
                let why = blocked(b, lvl, &[s, entry], z0, "the ramp would cross an earlier cut");
                return fallback(b, lvl, a, why, false);
            }
            None
        }
        Entry3D::Ramp => {
            // No angle set: one chord, where that is no steeper than the
            // default angle (#10184). A chord that meets stock or an
            // earlier cut is the zig instead.
            if let Some(s) = chord_start(lvl, a, leg)
                && try_push_diag_ramp(b, lvl, a, leg, s, from(lvl, a, true))
            {
                return None;
            }
            match ramp_zig(lvl, a) {
                Ok((pre, n, zf)) => {
                    let angle = if a.transition { p.links.ramp_angle } else { zig_angle(lvl, a) };
                    if !try_push_zig(b, lvl, a, &pre, n, zf, angle) {
                        let why = blocked(b, lvl, &pre, zf, "the ramp would cross an earlier cut");
                        return fallback(b, lvl, a, why, false);
                    }
                    None
                }
                Err(why) => fallback(b, lvl, a, why, false),
            }
        }
        // The circular ramp (M11.1): the ramp's chord law on the lead
        // chord behind the entry, the fan posted by `entry_arc`.
        Entry3D::Arc => match arc(lvl, a) {
            // A sweep-capped arc under the material's top ends in an
            // axial drop: not for a tool that may not plunge.
            Ok(l) if !ap.center_cutting && l.top < from(lvl, a, false) - 1e-6 && l.top < mat_top(lvl, a) - 1e-6 => {
                fallback(b, lvl, a, "the arc's capped sweep ends in an axial drop", false)
            }
            Ok(l) => {
                if let Err(why) = try_push_arc(b, lvl, a, &l, leg, from(lvl, a, false)) {
                    return fallback(b, lvl, a, why, false);
                }
                None
            }
            Err(why) => fallback(b, lvl, a, why, false),
        },
        Entry3D::Helix => match helix(lvl, a) {
            Ok(h) => push_helix(b, lvl, a, &h),
            Err(why) => fallback(b, lvl, a, why, true),
        },
        Entry3D::Plunge if !ap.center_cutting => fallback(b, lvl, a, "the plunge arm", false),
        // The axial arm dives at the pass start off the wall, else where
        // the disc has room - never on a wall (M8.1).
        Entry3D::Plunge => match plunge_at(lvl, a) {
            Some(d) if deep_bite(b, lvl, d, lvl.tip(d, 0.0)).is_some() => fallback(b, lvl, a, STANDS, false),
            Some(d) => {
                traverse(b, lvl, d);
                feed_down(b, lvl, a, d, lvl.tip(d, 0.0), ap.plunge(p.plunge_feed));
                if d.x == entry.x && d.y == entry.y {
                    return None;
                }
                dive_link(b, lvl, d, entry);
                Some(d)
            }
            None => substituted_dive(b, lvl, entry, None, "the disc fits nowhere here"),
        },
    }
}
