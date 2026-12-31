//! Rings of the V2 Bore (#4889): how the tool gets into one hole, and the level
//! path of the V2 Circular for it. A tool that cuts at its centre plunges beside
//! the axis; one that does not goes down in a hole that was drilled first, or by
//! a helix that is wide enough.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; the entry
//! by a helix as wide as the tool allows, as in public machining handbooks.

use super::super::path::{self, Start, largest_helix};
use super::super::{CircularV2Job, V2_CIRCULAR, Way, circular_v2};
use super::helix::OVERLAP;
use super::{BoreV2Job, Planned, V2_BORE, as_circular, at_hole, in_hole};
use crate::cl::Toolpath;
use crate::entry::Entry3D;
use crate::machining2d::face::GenError;
use crate::machining2d::{BoreParams, PassStart};
use crate::plunge_law::CORE;

/// The widest helix, as a share of the tool radius: a little under it, so that a tool that is ground a little small leaves
/// no thread on the axis. Where the ring is wider than that, the helix keeps clear of it and a turn goes out to the ring.
const WIDEST: f64 = 0.98;
const BESIDE_RING: f64 = 0.9;
/// The radius of the entry helix in the room `rc`: on the ring, so that its closing circle is the ring, or as wide as the
/// tool allows.
fn helix_radius(rc: f64, r: f64, step: f64) -> f64 {
    // With no ring the helix is as wide as half the room: the half circle onto the wall starts there.
    let fits = if rc <= path::SHORT_ROOM { 0.5 * rc } else { largest_helix(rc, step) };
    if fits <= WIDEST * r { fits } else { BESIDE_RING * r }
}

/// The diameter that must be open so that the whole tool goes down with its centre `beside` the axis.
fn room(r: f64, beside: f64) -> f64 {
    ((2.0 * (r + beside + OVERLAP)) * 1000.0 - 1e-6).ceil() / 1000.0
}

/// The level path of one hole.
pub(super) fn path(p: &BoreParams, pass_start: PassStart, job: &BoreV2Job<'_>, one: &Planned<'_>) -> Result<Toolpath, GenError> {
    let (h, r) = (one.h, 0.5 * p.tool_diameter);
    let mut c = as_circular(p, pass_start, h);
    c.links.approach.stock_top = Some(one.top);
    let centre = p.links.approach.center_cutting;
    let drill = format!("Drill {:.3} mm or more on its axis through its whole depth first and enter by Plunge, use Helical, or use a tool that cuts at its centre", room(r, 0.0));
    let mut way = Way::Page;
    match p.entry {
        Entry3D::Helix => {
            c.helix_radius = helix_radius(one.rc, r, c.stepover);
            if !centre && c.helix_radius < CORE * r - 1e-9 {
                return Err(at_hole(h, &format!("it has no room to enter by a helix of {:.3} mm radius, and this tool does not cut at its centre. {drill}", CORE * r)));
            }
            way = Way::Helix(p.feed);
        }
        _ if !centre => {
            // The whole tool goes down in the open hole: nothing is under its centre.
            let beside = path::sizes(V2_BORE, one.rc, r, c.stepover, Start::Plunge)?.r0;
            if 2.0 * one.facts.open < room(r, beside) - 1e-9 {
                if 2.0 * one.facts.open < room(r, 0.0) - 1e-9 {
                    return Err(at_hole(h, &format!("this tool cannot plunge there: it does not cut at its centre. Set Entry to Helix. {drill}")));
                }
                way = Way::Axis;
            }
            c.links.approach.center_cutting = true;
        }
        _ => {}
    }
    let below = if h.through { p.through_allowance } else { 0.0 };
    let job = CircularV2Job {
        raw_top: job.raw_top,
        hole_top: one.top,
        beside: &one.facts.beside,
        stock_bottom: job.stock_bottom,
        below,
        way,
        max_ramp: job.max_ramp,
        flute: job.flute.clone(),
        bands: job.bands,
        obstacles: job.obstacles,
        meshes: job.meshes,
    };
    let mut path = circular_v2(&c, &job).map_err(|e| in_hole(h, e))?;
    path.notes.iter_mut().for_each(|n| *n = n.replace(V2_CIRCULAR, V2_BORE));
    if p.entry == Entry3D::Helix {
        path.notes.push(format!("{V2_BORE}: the helix of each level has a radius of {:.3} mm and runs at the cut feed", c.helix_radius));
    }
    Ok(path)
}
