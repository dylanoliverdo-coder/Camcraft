//! Bore on the path kernel (#4889): each hole from the clearance plane to the
//! clearance plane, the holes in the order that is given. Rings is the path of
//! the V2 Circular for each hole: one unbroken path of arcs for each level.
//! Helical is one unbroken helix on the wall, full circles at the bottom and an
//! arc off the wall (`bore_v2_helix`). The final moves are the judge
//! (`bore_v2_check`, `circular_v2_check`). A setting, a tool or a hole that is
//! not planned is refused by name; the old planner is never called.
//! Provenance: our own design record `docs/decisions/4889-v2-bore.md`; boring by
//! circular and by helical interpolation as in public machine-tool handbooks.

use std::ops::Range;

use super::path::{self, Start};
use super::{V2_CIRCULAR, reach};
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Links;
use crate::machining2d::bore_core::bore_step;
use crate::machining2d::face::GenError;
use crate::machining2d::v2_shared::refused;
use crate::machining2d::{Band, BoreHole, BoreParams, BoreStrategy, CircularParams, Obstacle, PassStart, helical_entry_refusal, helical_pass_start_refusal};

#[path = "bore_v2_check.rs"]
mod check;
#[path = "bore_v2_helix.rs"]
mod helix;
#[path = "bore_v2_rings.rs"]
mod rings;
#[path = "bore_v2_way.rs"]
mod way;
#[cfg(test)]
#[path = "bore_v2_check_tests.rs"]
mod check_tests;
#[cfg(test)]
#[path = "bore_v2_edge_tests.rs"]
mod edge_tests;
#[cfg(test)]
#[path = "bore_v2_tests.rs"]
mod tests;

/// The text that leads each refusal that names a feature.
pub const V2_BORE: &str = "V2 bore";
/// The most turns of all holes: the work bound of one plan.
const MAX_WORK: f64 = 20_000.0;

/// What stands at one hole of [`BoreParams::holes`], in the same order.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleFacts {
    /// The highest that the stock can stand over the hole, and the same for the reach of each band of [`BoreV2Job::bands`].
    pub stands: f64,
    pub beside: Vec<f64>,
    /// The radius about the axis that a hole ahead surely opened, down to the lowest stock that this hole cuts: 0 for none.
    pub open: f64,
}

/// The tool, the stock and the steel of one V2 Bore, beyond [`BoreParams`].
#[derive(Clone, Debug)]
pub struct BoreV2Job<'a> {
    /// The top of the stock ANYWHERE, and its bottom.
    pub raw_top: f64,
    pub stock_bottom: f64,
    /// The flute (its length is the usable edge) and the other bands above it. A job with no flute is refused.
    pub flute: Option<Band>,
    pub bands: &'a [Band],
    /// The steepest descent (degrees) that the maker of the tool allows, where it is stated.
    pub max_ramp: Option<f64>,
    pub holes: &'a [HoleFacts],
    /// The fixtures, each as its box. The part is judged by the shared laws, as in the V2 Circular.
    pub obstacles: &'a [Obstacle],
    /// Closed meshes paired with `obstacles` by name, as on [`super::CircularV2Job`].
    pub meshes: &'a [(&'a str, &'a camcraft_sim::fixture_mesh::FixtureMesh)],
}

impl PartialEq for BoreV2Job<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.raw_top == other.raw_top
            && self.stock_bottom == other.stock_bottom
            && self.flute == other.flute
            && self.bands == other.bands
            && self.max_ramp == other.max_ramp
            && self.holes == other.holes
            && self.obstacles == other.obstacles
    }
}

fn refuse(what: &str) -> GenError {
    refused(V2_BORE, what)
}

/// A coordinate as a refusal prints it: never -0.000.
fn tidy(v: f64) -> f64 {
    if v.abs() < 5e-4 { 0.0 } else { v }
}

/// The refusal of one hole: it names the hole and points at its mouth.
fn at_hole(h: &BoreHole, what: &str) -> GenError {
    let text = format!(", the hole at ({:.3}, {:.3}): {what} (turn DEBUGGING V2 PATHS off for the old planner)", tidy(h.xy.x), tidy(h.xy.y));
    GenError::invalid_at(format!("{V2_BORE}{text}"), Point3::new(h.xy.x, h.xy.y, h.top_z))
}

/// A refusal of the level path as one of this hole. The page of Bore has no helix radius and no stepover.
fn in_hole(h: &BoreHole, e: GenError) -> GenError {
    let GenError::Invalid(text) = &e else { return e };
    let what = text.strip_prefix(V2_CIRCULAR).unwrap_or(text).trim_start();
    let what = what.strip_suffix(" (turn DEBUGGING V2 PATHS off for the old planner)").unwrap_or(what);
    let what = what.replace("a larger helix radius or helix angle", "a larger helix angle").replace("a larger stepover or stepdown", "a larger stepdown or a larger tool");
    at_hole(h, &what)
}

/// The numbers of one hole as a round pocket: the levels of Rings.
fn as_circular(p: &BoreParams, pass_start: PassStart, h: &BoreHole) -> CircularParams {
    CircularParams {
        center: h.xy,
        radius: h.radius,
        bottom_z: if h.through { h.floor_z - p.through_allowance } else { h.floor_z },
        top_z: h.top_z,
        tool_diameter: p.tool_diameter,
        stock_to_leave: p.stock_to_leave,
        stepover: bore_step(p.tool_diameter, 0.0, None),
        stepdown: p.stepdown,
        clearance_z: p.clearance_z,
        retract_z: None, // checked by `BoreParams::validate`; no hop exists
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        climb: p.climb,
        vault: false,
        pass_start,
        entry: p.entry,
        helix_radius: 1.0,
        links: p.links,
    }
}

/// Each setting of `p` that V2 does not plan, refused by name. Each field is named, so a new field does not compile until
/// its author decides.
fn supported(p: &BoreParams, pass_start: PassStart) -> Result<(), GenError> {
    let BoreParams {
        holes: _,
        tool_diameter: _,
        corner_radius,
        stock_to_leave: _,
        stepdown: _,
        through_allowance: _,
        clearance_z: _,
        retract_z: _, // checked, and named on the path (`idle`)
        feed: _,
        plunge_feed: _,
        climb: _,
        tolerance: _, // the arcs are exact (`idle`)
        entry,
        helix_radius: _, // the page has none: the recipe chooses it
        strategy,
        links: _,
    } = p;
    if *corner_radius > 0.0 {
        return Err(refuse("needs an end mill with a flat bottom"));
    }
    if let Some(why) = helical_pass_start_refusal(*strategy, pass_start).or_else(|| helical_entry_refusal(*strategy, *entry)) {
        return Err(GenError::Invalid(why));
    }
    // The levels, the order and the links are those of the V2 Circular.
    let any = BoreHole { xy: Point2::new(0.0, 0.0), radius: 1.0, top_z: 1.0, floor_z: 0.0, through: false, stepped: false };
    super::supported(&as_circular(p, pass_start, &any)).map(|_| ()).map_err(|e| match e {
        GenError::Invalid(text) => GenError::Invalid(text.replace(V2_CIRCULAR, V2_BORE)),
        other => other,
    })
}

/// True when V2 refuses no setting of `p` by itself. The tool, the holes and the heights do not count.
#[must_use]
pub fn bore_v2_settings(p: &BoreParams, pass_start: PassStart) -> bool {
    supported(&BoreParams { corner_radius: 0.0, ..p.clone() }, pass_start).is_ok()
}

/// The settings of the page that are not at their defaults and do nothing here, for one note on the path.
fn idle(p: &BoreParams) -> Vec<&'static str> {
    let d = Links::PLANAR;
    let helical = p.strategy != BoreStrategy::Rings;
    [
        (p.retract_z.is_some(), "Retract Z"),
        (p.links.pass != d.pass, "the link between passes"),
        (p.links.max_stay_down != d.max_stay_down, "the longest stay-down link"),
        ((p.tolerance - 0.01).abs() > 1e-9, "the tolerance (the arcs are exact)"),
        (helical && p.links.approach.equal_steps, "equal depth steps"),
        (p.links.ramp_angle != d.ramp_angle, "the ramp angle of the level links"),
    ]
    .into_iter()
    .filter_map(|(set, name)| set.then_some(name))
    .collect()
}

/// One hole that has passed its refusals, with the turns that its path has.
struct Planned<'a> {
    h: &'a BoreHole,
    facts: &'a HoleFacts,
    tip: f64,
    /// The highest that the material can stand over the hole.
    top: f64,
    rc: f64,
    work: f64,
}

/// The heights, the room, the reach of the tool and the work of one hole. Nothing is allocated for its path.
fn prepare<'a>(p: &BoreParams, job: &BoreV2Job<'_>, flute: &Band, h: &'a BoreHole, facts: &'a HoleFacts) -> Result<Planned<'a>, GenError> {
    let r = 0.5 * p.tool_diameter;
    let run = if h.through { p.through_allowance } else { 0.0 };
    let tip = h.floor_z - run;
    let top = h.top_z.max(if facts.stands.is_finite() { facts.stands } else { job.raw_top });
    if p.clearance_z <= top {
        return Err(at_hole(h, &format!("the clearance plane must be above the top of the stock (Z{top:.3})")));
    }
    if tip < job.stock_bottom - run - 1e-6 || job.stock_bottom.is_nan() {
        return Err(at_hole(h, &format!("its floor (Z{:.3}) is under the bottom of the stock (Z{:.3}): give the hole its true floor, and use Break-through to go under the stock", tidy(h.floor_z), tidy(job.stock_bottom))));
    }
    if top - tip.max(job.stock_bottom) <= 1e-6 {
        return Err(at_hole(h, "it has no depth to cut in the stock"));
    }
    let rc = h.radius - p.stock_to_leave - r;
    if rc < path::MIN_ROOM - 1e-9 {
        let what = format!("it has no room for a tool of {:.3} mm in {:.3} mm. Use Drill, or a smaller tool", p.tool_diameter, 2.0 * (h.radius - p.stock_to_leave));
        return Err(at_hole(h, &what));
    }
    if let Some((b, o)) = reach::standing(flute, job.bands, job.obstacles, job.meshes, (h.xy, tip, rc), (h.radius, p.clearance_z - tip)) {
        let (reach, high) = (format!("the {} (Ø{:.1}) would meet the {}", b.name, 2.0 * b.r, o.who), tidy(o.bx[5]));
        let what = if o.bx[5] <= h.floor_z + 1e-6 {
            format!("{reach}, which stands under the hole up to Z{high:.3}: lift the part, or set a smaller Break-through")
        } else {
            format!("{reach}, which is read as one box up to Z{high:.3}: move it, or lift the part over it")
        };
        return Err(at_hole(h, &what));
    }
    let work = match p.strategy {
        BoreStrategy::Rings => {
            let step = bore_step(p.tool_diameter, 0.0, None);
            let turns = path::sizes(V2_BORE, rc, r, step, Start::Plunge)?.turns;
            (turns + 1.0) * ((top - tip) / p.stepdown).ceil()
        }
        BoreStrategy::Helical { .. } => (top - tip) / p.stepdown + 2.0,
    };
    Ok(Planned { h, facts, tip, top, rc, work })
}

/// The helix of one hole, proved on its final moves.
fn helical(p: &BoreParams, job: &BoreV2Job<'_>, flute: &Band, one: &Planned<'_>, spring_pass: bool) -> Result<Toolpath, GenError> {
    let (h, r) = (one.h, 0.5 * p.tool_diameter);
    let circles = if spring_pass { 2 } else { 1 };
    let wall = helix::Wall { rc: one.rc, r, pitch: p.stepdown, stands: one.top, tip: one.tip, clearance: p.clearance_z, circles, feed: p.feed };
    if let Some(why) = helix::refusal(&wall, flute.hi, super::angle::steepest(job.max_ramp), p.links.approach.center_cutting, one.facts.open) {
        return Err(at_hole(h, &format!("it {why}")));
    }
    // The stock beside the hole does not change while it is cut, so the lowest tip is the worst height of each band.
    let reached = || job.bands.iter().enumerate().map(|(i, b)| (b, one.facts.beside.get(i).copied().filter(|z| z.is_finite()).unwrap_or(job.raw_top)));
    if let Some((b, stock)) = reach::too_wide(reached(), one.tip, r) {
        let from = one.tip + b.lo;
        let what = format!("the {} (Ø{:.1}) is {:.3} mm too wide for it, from Z{from:.3} up with the tip at Z{:.3}, and the stock beside the hole stands up to Z{stock:.3}. Use a tool with a longer flute or a neck{}", b.name, 2.0 * b.r, b.r - r, one.tip, if h.through { ", or a smaller Break-through" } else { "" });
        return Err(at_hole(h, &what));
    }
    let mut out = path::placed(&helix::path(&wall).map_err(|why| at_hole(h, &format!("it {why}")))?, h.xy, !p.climb);
    let bands: Vec<(&Band, f64)> = std::iter::once((flute, job.raw_top)).chain(reached()).collect();
    let facts = check::Facts {
        at: h.xy,
        rc: one.rc,
        r,
        stands: one.top,
        tip: one.tip,
        clearance: p.clearance_z,
        pitch: p.stepdown,
        steepest: super::angle::steepest(job.max_ramp).0,
        circles,
        feed: p.feed,
        climb: p.climb,
        open: one.facts.open,
        centre: p.links.approach.center_cutting,
        bands: &bands,
    };
    check::judge(&out, &facts).map_err(|why| at_hole(h, &format!("it {why}")))?;
    let pitch = helix::turns(&wall).pitch;
    out.notes.push(format!("{V2_BORE}: the helix cuts the full width of the hole, {pitch:.3} mm deep a turn"));
    if pitch < p.stepdown - 1e-6 {
        out.notes.push(format!("{V2_BORE}: the helix takes {pitch:.3} mm a turn and not {:.3} mm, so that it starts under the clearance plane", p.stepdown));
    }
    if spring_pass && one.top - one.tip > flute.hi + 1e-6 {
        out.notes.push(format!("{V2_BORE}: the spring pass runs at the bottom: it follows only the lowest {:.3} mm of the wall, the length of the flute", flute.hi));
    }
    Ok(out)
}

/// The V2 path of a Bore: each hole from the clearance plane to the clearance plane, in the order of `p.holes`. Refused,
/// never cut in part, when anything cannot be proved.
pub fn bore_v2(p: &BoreParams, pass_start: PassStart, job: &BoreV2Job<'_>) -> Result<Toolpath, GenError> {
    crate::machining2d::v2_shared::camcraft_only(V2_BORE)?;
    supported(p, pass_start)?;
    // The shared doors of the numbers. A helix has its own ones, which read the hole that was drilled first.
    BoreParams { strategy: BoreStrategy::Rings, entry: Entry3D::Plunge, ..p.clone() }.validate()?;
    let Some(flute) = &job.flute else { return Err(refuse("needs the flute of the tool: its length is the usable edge, and none is known")) };
    if job.holes.len() != p.holes.len() {
        return Err(refuse("does not know the stock at each hole"));
    }
    if job.raw_top.is_nan() || p.clearance_z <= job.raw_top {
        return Err(refuse(&format!("needs the clearance plane above the top of the stock (Z{:.3})", job.raw_top)));
    }
    let planned = p.holes.iter().zip(job.holes).map(|(h, f)| prepare(p, job, flute, h, f)).collect::<Result<Vec<_>, _>>()?;
    let work: f64 = planned.iter().map(|one| one.work).sum();
    if work.is_nan() || work > MAX_WORK {
        return Err(refuse(&format!("needs too much work ({work:.0} turns in all holes): use a larger stepdown, a larger tool or fewer holes")));
    }
    let mut out = Toolpath::new(Vec::new());
    let mut spans: Vec<(Point2, f64, Range<usize>)> = Vec::with_capacity(planned.len());
    for one in &planned {
        crate::cancel::check_inner()?;
        let path = match p.strategy {
            BoreStrategy::Rings => rings::path(p, pass_start, job, one)?,
            BoreStrategy::Helical { spring_pass } => helical(p, job, flute, one, spring_pass)?,
        };
        if let (Some(end), Some(start)) = (out.end(), path.start()) {
            way::traverse(p, job, flute, end, start, one.h)?;
            let mut b = PathBuilder::new(end);
            b.push(MoveKind::Rapid, start, None);
            out.moves.extend(b.finish().moves);
        }
        let first = out.moves.len();
        out.moves.extend(path.moves);
        spans.push((one.h.xy, one.rc, first..out.moves.len()));
        for n in path.notes {
            if !out.notes.contains(&n) {
                out.notes.push(n);
            }
        }
    }
    check::joined(&out, &spans, p.clearance_z).map_err(|why| refuse(&why))?;
    let idle = idle(p);
    if !idle.is_empty() {
        out.notes.push(format!("{V2_BORE}: {} set and not used", idle.join(", ")));
    }
    Ok(out)
}
