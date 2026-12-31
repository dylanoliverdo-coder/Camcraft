//! Standalone boring: circular interpolation to a finished hole wall
//! (M2.4 C).
//!
//! Provenance: back-boring and single-diameter boring by helical/
//! circular interpolation - a cutter smaller than the finished hole
//! riding a circle whose rim is the wall - is standard milling practice
//! described in machine-tool handbooks (it is what a machining center
//! does when the bore is wider than any bar it carries). Written
//! clean-room from that surface definition; the slide cycle M1.6 kept
//! in `drilling` is a different strategy and stays what it was.
//!
//! The law in one line: the cutter center rides `rc = hole_radius -
//! tool_radius - leave`, so the disc's rim stands on the finished wall,
//! and concentric rings walk outward from the centre at each level.
//! Their floor bands overlap; the last ring finishes the wall. The
//! rings are the shared circle ring set (#3755/#3756): exact G2/G3
//! arcs, linked at depth by the ring law, a lift only with a reason.
//! The entry family certifies against the cutter-center disk exactly
//! where the material opens: a counterbore-shaped step (`stepped`)
//! would promise the fold's hidden ring to nobody, so it is declined
//! for this strategy by name - the word M1.6's bore cycle already
//! speaks. A through hole's last level drops the exit allowance under
//! the floor, the same parting gift the cycles pay.
//!
//! Prime Directive: the wall is a circle only the model's own recognition
//! draws (`holes` arrive as params data, like the drill's); a tool too
//! wide to enter the mouth, a hole with no floor under its entry, and
//! every non-finite number are refused before any move is built. A
//! floor band too small to resolve or an excessive radial ring count
//! is refused by name before the plan is allocated (#1566).

#[path = "bore_params.rs"]
mod bore_params;
pub use bore_params::{BoreHole, BoreParams};

use std::ops::Range;

use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arcs::Seg;
use super::bore_core::bore_ring_count;
use super::bore_helix::{self, BoreStrategy};
use super::circular::circular_flat::CircularDisk;
use super::circular::{ring_chords, ring_loop, ring_walk};
use super::face::GenError;
use super::levels::{Cert, Motion, run_level_walks};
use super::pass_start::{PassStart, StartSide};
use super::ring_links::RingLinks;

/// Circular-interpolation boring over a hole list (world coordinates,
/// the recognition's own frame). Returns `Ok(empty)` never: every hole
/// passed validation, so every hole earns moves.
pub fn bore(p: &BoreParams) -> Result<Toolpath, GenError> {
    bore_started(p, PassStart::Auto)
}

/// [`bore`] with the shared pass order (#3360): `Auto` is [`bore`] byte
/// for byte; `Outside` cuts each level's wall ring first and walks in;
/// `Inside` is the centre-out order (the disk has no inner wall).
pub fn bore_started(p: &BoreParams, pass_start: PassStart) -> Result<Toolpath, GenError> {
    bore_carried(p, pass_start, &[])
}

/// [`bore_started`] together with the move-index range of each hole in
/// `p.holes` (#9161). For a helical bore the range vector is empty.
pub fn bore_started_ranges(
    p: &BoreParams,
    pass_start: PassStart,
) -> Result<(Toolpath, Vec<Range<usize>>), GenError> {
    bore_carried_inner(p, pass_start, &[])
}

/// [`bore_started`] with the stock that stands over each hole (#9019, by
/// hole index). Over the mouth it is the top that a rings hole's first
/// entry starts above; the cut levels do not move. A helix ignores it.
pub fn bore_carried(p: &BoreParams, pass_start: PassStart, over: &[Option<f64>]) -> Result<Toolpath, GenError> {
    Ok(bore_carried_inner(p, pass_start, over)?.0)
}

fn bore_carried_inner(
    p: &BoreParams,
    pass_start: PassStart,
    over: &[Option<f64>],
) -> Result<(Toolpath, Vec<Range<usize>>), GenError> {
    p.validate()?;
    if let Some(why) = bore_helix::helical_pass_start_refusal(p.strategy, pass_start) {
        return Err(GenError::Invalid(why));
    }
    if let Some(why) = bore_helix::helical_entry_refusal(p.strategy, p.entry) {
        return Err(GenError::Invalid(why));
    }
    if let BoreStrategy::Helical { spring_pass } = p.strategy {
        return Ok((finished(bore_helix::ride(p, spring_pass)?)?, Vec::new()));
    }
    let r = p.tool_diameter * 0.5;
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    // #3360/#3402: Outside cuts each level's wall ring first, a full tool
    // width along the hole wall in uncut stock. The family warning law
    // names that cut in the path notes, never silently.
    if pass_start == PassStart::Outside
        && let Some(note) = StartSide::from(pass_start).wall_first_note()
    {
        b.note(note);
    }

    let mut ranges = Vec::with_capacity(p.holes.len());
    for (at, h) in p.holes.iter().enumerate() {
        let start_idx = b.moves().len();
        let rc = h.radius - (r + p.stock_to_leave);
        // Air below the floor for a through hole; the cycles' exit
        // allowance, in the ride's own words.
        let bottom = if h.through {
            h.floor_z - p.through_allowance
        } else {
            h.floor_z
        };
        // The cutter-center disk: every dive and link chord certifies
        // inside it, the pocket's law on the wall circle's inside. The
        // shared tessellation (#3756): every ring vertex is one of its
        // vertices, as in the Circular family.
        let disk = super::circular::disk(h.xy, rc);
        let cert = disk.as_ref().map(Cert::Region);
        // #871: a part-way refusal hands back the holes bored so far.
        let through = h.through.then_some(p.through_allowance);
        let count = bore_ring_count(h.radius, p.tool_diameter, p.corner_radius, p.stock_to_leave, through)
            .ok_or_else(|| GenError::Invalid("bore radial plan exceeds its floor reach or ring budget".into()))?;
        // #3756: the rings are the shared circle ring set (#3755): a
        // polygon of `tolerance`-budgeted chords - what the dives and the
        // links are placed on - whose cut rides the polygon's two exact
        // half-turn arcs (#1558), G3 for climb, G2 otherwise. Consecutive
        // rings start on opposite rays (#5872), so the ring law joins them
        // at depth. #3360 keeps the order and the entry sweep: ring `k`
        // (1 the innermost, `count` the wall ring) sits `count - k`
        // offsets in from the wall; Auto and Inside walk centre-out,
        // Outside cuts the wall ring first and walks in.
        let mut passes: Vec<Vec<Point2>> = Vec::with_capacity(count + 1);
        let mut runs: Vec<Vec<Seg>> = Vec::with_capacity(count + 1);
        let mut order: Vec<usize> = (1..=count).collect();
        if pass_start == PassStart::Outside {
            order.reverse();
        }
        for (i, &k) in order.iter().enumerate() {
            let rho = rc * (k as f64 / count as f64);
            let phase = if i.is_multiple_of(2) { 0 } else { ring_chords(rho, p.tolerance) / 2 };
            let ring = ring_loop(h.xy, rho, p.climb, phase, p.tolerance);
            if i == 0 {
                // #3360/#1556: the dive lands at the centre and the radial
                // sweep opens the innermost ring - the dive's disc and the
                // sweep cover the floor inside it, whatever the ratio.
                let Some(&s) = ring.first() else {
                    return Err(GenError::Invalid("bore ring has no start".into()));
                };
                passes.push(vec![h.xy, s]);
                runs.push(vec![Seg::Line(vec![h.xy, s])]);
            }
            runs.push(ring_walk(h.xy, &ring, p.climb));
            passes.push(ring);
        }
        // #3756: the ring law links the level's rings at depth; a lift
        // happens only where the link cannot be proved, and the tally
        // names the reason on the path.
        let mut ring_links =
            RingLinks::new(None, r, None).map_err(|e| e.with_ghost_moves(b.moves()))?;
        ring_links.circular = Some(CircularDisk {
            center: h.xy,
            radius: rc,
            climb: p.climb,
            stepover: rc / count as f64,
            inside_out: pass_start != PassStart::Outside,
            rings: count,
        });
        let zs = super::equal_steps::cut_levels_for(h.top_z, &p.links.approach, bottom, p.stepdown)
            .map_err(|e| e.with_ghost_moves(b.moves()))?;
        // Each hole's own ladder and entry surface (M11.3 B): a fresh
        // motion per hole, so no hole reads another's top of cut.
        let mut hole = Motion::new(p.clearance_z, p.retract_z, p.feed, p.plunge_feed);
        if p.entry != Entry3D::Plunge {
            hole = hole
                .with_entry(p.entry, p.helix_radius)
                .with_arc_radius(p.tool_diameter);
        }
        // #1665: the bore is a ring ladder. Its ramp entry rides the first
        // cut (the radial sweep) at the ramp angle, never the chord from
        // the last ring start to the centre, which is only one ring radius
        // long and so descends at up to 84 deg on a small hole.
        let mut hole = hole
            .with_arc_radius(p.tool_diameter)
            .with_links(p.links, p.helix_radius)
            .with_ring_zig();
        // The user chose a ramp or a helix: a small ring takes the many legs its
        // angle needs. A plunge bore keeps the 64-leg law, so a cutter that may
        // not plunge into solid is still refused by name (#1036), not ramped.
        if p.entry != Entry3D::Plunge {
            hole = hole.with_zig_legs(crate::links::MAX_BORE_ZIG_LEGS);
        }
        let over = over.get(at).copied().flatten().filter(|z| z.is_finite());
        let hole = hole.with_top(over.map_or(h.top_z, |z| z.max(h.top_z))).with_ring_links(Some(ring_links));

        // The cross between holes is `run_level_walks`' own first-entry
        // law: it lifts to clearance, positions over the dive point,
        // and only then opens the ladder - the same motion the pocket
        // posts between its islands, so no second hop is added here.
        run_level_walks(&mut b, &passes, &zs, &hole, Some(&runs), cert.as_ref(), cert.as_ref());
        // Close this hole at the clearance plane so the next hole's
        // hop (or the path's end) starts from a safe Z.
        let cur = b.at();
        b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);
        ranges.push(start_idx..b.moves().len());
    }

    Ok((finished(b.finish())?, ranges))
}

/// The doors every finished bore passes, either strategy: the approach
/// law and the finite horizon.
fn finished(path: Toolpath) -> Result<Toolpath, GenError> {
    if let Some(why) = crate::approach::refusal(&path) {
        // #261 part 3: the moves built so far ride the refusal, display-only.
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    debug_assert!(!path.moves.is_empty(), "a validated bore posts moves");
    Ok(path)
}
