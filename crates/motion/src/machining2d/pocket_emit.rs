//! Planar pocket pass emission shared by [`super::pocket`] and [`super::rest2d`] (#1816).
//!
//! Provenance: extracted from `pocket.rs` (`pocket_over`) - arc fitting
//! (`fit_arcs` / `fit_proved`), corner filleting (`fillet_corners`), level
//! ladder (`run_level_walks`), crossing-free arc enforcement
//! (`post_crossing_free`), and approach refusal checks. Clean-room, no vendor material consulted.

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::machining3d::LevelSeam;

use super::adaptive::Return;
use super::arc_cross::post_crossing_free;
use super::blend_cross::{Bans, Blend, post_blended_crossing_free, round_walks};
use super::arc_proof::{ProofTally, fit_proved};
use super::arc_side::ring_fit;
use super::arcs::{ARC_FIT_TOL, Seg};
use super::corner_relief::ResolvedRelief;
use super::corner_relief_spur::inject_relief_spurs;
use super::face::GenError;
use super::fillet::Legal;
use super::fillet_tally::corner_arc_radius;
use super::equal_steps::cut_levels_for;
use super::{level_walks::level_walks, levels::{Cert, Motion}};
use super::pocket::{PocketParams, PocketStrategy};
use super::pocket_hsm::EntryRoom;
use super::predrilled::PreHole;

/// Pre-planned XY cutter-center passes and entry/link certification areas.
pub(super) struct PocketWalks<'a> {
    pub(super) center: &'a Region,
    /// Wider entry certificate (#2032); `None` keeps the dive on `center`.
    pub(super) entry_area: Option<&'a Region>,
    pub(super) links_center: &'a Region,
    pub(super) strategy: PocketStrategy,
    pub(super) passes: Vec<Vec<Point2>>,
    pub(super) room: Option<EntryRoom>,
    pub(super) joins: Vec<Option<Return>>,
    pub(super) feed_scales: Vec<f64>,
    pub(super) hold_crossings: bool,
    pub(super) holes: &'a [PreHole],
    pub(super) corner_reliefs: &'a [ResolvedRelief],
    /// #3316: the start-side plan - its keep-down pass links must run
    /// through cut material, and no pre-drilled hole re-seats its order.
    pub(super) cleared_links: bool,
    /// #3747: the ring law of an area round a part.
    pub(super) ring_links: Option<super::ring_links::RingLinks>,
    /// #3746: the start side's air round the stock box (the Arc entry's
    /// plunge in air and its lead onto the first ring); `None` otherwise.
    pub(super) air: Option<super::air_entry::AirRoom>,
    /// #3325: the 2D Offset's and the 2D Pocket's picks; empty for every
    /// other pocket.
    pub(super) seam: LevelSeam,
    /// #6482: known stock footprint in XY (`None`: all XY is solid).
    pub(super) stock_footprint: Option<Region>,
    /// #9219: pocket material, set only when blend turns can leave rest.
    pub(super) blend_stock: Option<&'a Region>,
}

/// Fit, optionally fillet, descend, link, and post `walks` across all Z levels.
pub(super) fn emit_pocket_passes(
    mut b: PathBuilder,
    p: &PocketParams,
    walks: PocketWalks<'_>,
) -> Result<Toolpath, GenError> {
    let PocketWalks {
        center,
        entry_area,
        links_center,
        strategy,
        passes,
        room,
        joins,
        feed_scales,
        hold_crossings,
        holes,
        corner_reliefs,
        cleared_links,
        ring_links,
        air,
        seam,
        stock_footprint,
        blend_stock,
    } = walks;
    // The horizontal arc entry (M11.3) lands on the first pass: a closed
    // first ring starts mid its longest edge, where an arc has room.
    let passes = if p.links.approach.arc_xy && room.is_none() {
        super::descent_xy::reseat_first(passes)
    } else {
        passes
    };
    // #1449: a proved hole re-seats the plan on itself (not the HSM plan's own bore).
    let mut passes = super::predrilled::reseat(
        passes,
        holes,
        center,
        p.links.approach.predrilled && room.is_none() && !cleared_links,
    );
    let zs = cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)?;
    // #3325: the picks seat the rings last, so no re-seat above moves them.
    // Under a zigzag plan the open first row seats at its nearer end.
    let zigzag = matches!(strategy, PocketStrategy::Zigzag | PocketStrategy::Auto);
    super::offset_picks::seat(&seam, &mut passes, zs.first().copied().unwrap_or(p.bottom_z), p.tool_diameter, zigzag)?;
    let fit = match strategy {
        PocketStrategy::Zigzag | PocketStrategy::Auto => None,
        PocketStrategy::Waterline | PocketStrategy::OffsetRings => Some(ARC_FIT_TOL),
        PocketStrategy::Adaptive => Some(ARC_FIT_TOL * 0.25),
    };
    let mut proof = ProofTally::default();
    let mut fit_pass = |pass: &[Point2], tol: f64| -> Vec<Seg> {
        if strategy == PocketStrategy::Adaptive {
            fit_proved(pass, tol, center, &mut proof)
        } else {
            let segs = ring_fit(pass, tol, center);
            proof.arcs += segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
            segs
        }
    };
    let helix_r = room.as_ref().map_or(p.helix_radius, |e| e.helix_r);
    let motion = Motion::new(p.clearance_z, p.retract_z, super::ring_feed::ring_feed(&mut b, p, strategy), p.plunge_feed)
        .with_entry(p.entry, helix_r)
        .with_arc_radius(p.tool_diameter)
        .with_pocket_links(p.links, helix_r)
        .with_top(p.links.approach.entry_top(p.top_z))
        .with_xy_arc(p.links.approach.arc_xy)
        .with_microlift(joins)
        .with_feed_scales(feed_scales)
        .with_holes(holes)
        .with_solid_restart()
        .with_cleared_links(cleared_links)
        .with_ring_links(ring_links)
        .with_air(air)
        .with_stock_footprint(stock_footprint)
        .with_blend_rest(blend_stock.cloned(), p.stepdown);
    // #2032: the cleared approach stays a line, so the ring's arc fit cannot bow across the ring.
    let fitted: Option<Vec<Vec<Seg>>> = fit.map(|tol| passes.iter().map(|pass| {
        if entry_area.is_some() && pass.len() > 2 {
            let mut segs = fit_pass(&pass[1..], tol);
            segs.insert(0, Seg::Line(vec![pass[1]]));
            segs
        } else {
            fit_pass(pass, tol)
        }
    }).collect());
    // #1733: the corner arcs asked for. They round the walks as fitted (a pass with no fit: its own chords).
    let blend = if p.blend_turns {
        let legal = Legal { region: center, inside: true, air_left: None };
        let rho = corner_arc_radius(p.blend_radius, p.tool_diameter).map_err(GenError::Invalid)?;
        Some(Blend { rho, legal })
    } else {
        None
    };
    let cert = match &room {
        Some(e) => Cert::Stadium { a: e.seed, b: e.seed, h: e.clear, tess: &e.tess },
        None => Cert::Region(entry_area.unwrap_or(center)),
    };
    // #3249: a relief that gets no spur is named in a note, not dropped
    // silently. The closure may run again on a crossing-free retry, so the
    // misses go through a RefCell and are de-duplicated by corner.
    let relief_misses = std::cell::RefCell::new(Vec::<Point2>::new());
    // #6956: a cancel at a level is kept here; the path is dropped below, never posted in part.
    let cancelled = std::cell::Cell::new(None::<GenError>);
    let post = |b: &mut PathBuilder, runs: Option<&[Vec<Seg>]>| {
        let links_cert = Cert::Region(links_center);
        let walked = if corner_reliefs.is_empty() {
            level_walks(b, &passes, &zs, &motion, runs, Some(&cert), Some(&links_cert))
        } else {
            let mut passes_r = passes.clone();
            let mut runs_r = runs.map(<[Vec<Seg>]>::to_vec);
            inject_relief_spurs(&mut passes_r, &mut runs_r, center, corner_reliefs, &mut relief_misses.borrow_mut());
            level_walks(b, &passes_r, &zs, &motion, runs_r.as_deref(), Some(&cert), Some(&links_cert))
        };
        match walked {
            Ok(last_mat_top) => crate::fed_retract::lift_approach(b, p.clearance_z, last_mat_top, motion.hop_z, &p.links.approach),
            Err(e) => cancelled.set(Some(e)),
        }
    };
    // #2240: enforce the crossing law on every arc-fitted pocket pass,
    // including Offset rings (used directly or as Adaptive's fallback) and
    // Waterline, so arcs across micron-quantized vertices never cross.
    let hold_fitted = hold_crossings
        || matches!(
            strategy,
            PocketStrategy::Adaptive | PocketStrategy::OffsetRings | PocketStrategy::Waterline
        );
    let mut seed_bans = Bans::default();
    if blend.is_some() && !corner_reliefs.is_empty() {
        for (pi, pass) in passes.iter().enumerate() {
            for r in corner_reliefs {
                for &pt in pass {
                    if (pt.x - r.start.x).hypot(pt.y - r.start.y) <= 1e-4 {
                        seed_bans.ban(pi, pt);
                    }
                }
            }
        }
    }
    let mut path = match (blend, fitted) {
        (Some(blend), fitted) => {
            let base = fitted
                .unwrap_or_else(|| passes.iter().map(|pass| vec![Seg::Line(pass.get(1..).unwrap_or(&[]).to_vec())]).collect());
            if hold_fitted {
                // #2317: the law on the rounded walks, one corner arc
                // at a time - a crossing never costs a pass its arcs.
                post_blended_crossing_free(b, &passes, base, &blend, &seed_bans, &mut proof, post)
            } else {
                let rounded = round_walks(&passes, &base, &blend, &seed_bans);
                for n in rounded.notes() {
                    b.note(n);
                }
                post(&mut b, Some(rounded.runs.as_slice()));
                b.finish()
            }
        }
        (None, Some(runs)) if hold_fitted => post_crossing_free(b, &passes, runs, &mut proof, post),
        (None, runs) => {
            post(&mut b, runs.as_deref());
            b.finish()
        }
    };
    if let Some(e) = cancelled.take() {
        return Err(e);
    }
    let mut seen_misses = Vec::<Point2>::new();
    for m in relief_misses.into_inner() {
        if seen_misses.contains(&m) {
            continue;
        }
        seen_misses.push(m);
        path.notes.push(format!(
            "corner relief at ({:.3}, {:.3}) is not cut: no pass vertex reaches the relief spur",
            m.x, m.y
        ));
    }
    if let Some(n) = proof.note() {
        path.notes.push(n);
    }
    if let Some(why) = crate::approach::refusal(&path) {
        return Err(GenError::Invalid(why).with_ghost(&path));
    }
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    let meets = motion.air.as_ref().map(super::air_entry::AirRoom::meets).unwrap_or_default();
    super::offset_picks::held(&path, p, &seam, &meets).map_err(|e| e.with_ghost(&path))?;
    Ok(path)
}

#[cfg(test)]
#[path = "pocket_emit_tests.rs"]
mod tests;
