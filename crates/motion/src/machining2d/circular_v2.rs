//! Circular on the path kernel (#4888): each level of a round pocket or bore
//! is one unbroken path of G2/G3 arcs - the entry near the centre, a spiral
//! outwards, a ring just inside the wall, a half circle onto the wall, one
//! full circle on it, a half circle away from it that rises, and one lift. The entry
//! stage, the load stage and the converter of the kernel are used; no shared
//! stage changes, and the old planner is never called. The final moves are
//! the judge (`circular_v2_check`). A setting, a tool or a job that is not
//! planned is refused by name.
//! Provenance: our own design record `docs/decisions/4888-v2-circular.md`;
//! constant-step spiral clearing after Held, On the Computational Geometry
//! of Pocket Machining (1991); helical entry and the depth of cut against
//! the flute as in public machining handbooks.

use camcraft_pathkernel::entry::{ArcChoice, EntryChoice, EntryKind, EntryPlanner, EntryStage, Heights, MaterialChoice};
use camcraft_pathkernel::fit::FIT_TOL;
use camcraft_pathkernel::guide::{Curve, Family};
use camcraft_pathkernel::plan::{Cut, Plan, Step};
use camcraft_pathkernel::{Bounds, KernelRegion, MaterialSide, PlanePoint, Selection, ToolShape, Verdict, WorkPlane, region};

use super::CircularParams;
use crate::approach::DEFAULT_PLUNGE_HEIGHT;
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::kernel_emit::{EmitFeeds, EmitHeights, LevelPlan, emit_levels};
use crate::links::DEFAULT_RAMP_ANGLE;
use crate::machining2d::equal_steps::cut_levels_for;
use crate::machining2d::face::GenError;
use crate::machining2d::v2_shared::{exit_at, named, refused};
use crate::machining2d::{Band, Obstacle};
use crate::verify::verify_crossed_pairs;

#[path = "circular_v2_angle.rs"]
mod angle;
#[path = "circular_v2_check.rs"]
mod check;
#[path = "circular_v2_load.rs"]
mod load;
#[path = "circular_v2_path.rs"]
mod path;
#[path = "circular_v2_reach.rs"]
mod reach;
#[path = "circular_v2_settings.rs"]
mod settings;
// #4889: Bore plans its levels with this recipe, so it reads its private parts.
#[path = "bore_v2.rs"]
pub(in crate::machining2d) mod bore_v2;
#[cfg(test)]
#[path = "circular_v2_angle_tests.rs"]
mod angle_tests;
#[cfg(test)]
#[path = "circular_v2_edge_tests.rs"]
mod edge_tests;
#[cfg(test)]
#[path = "circular_v2_tests.rs"]
mod tests;

use path::{Start, Track};
use reach::{assembly, centre_law, steel};
pub use settings::circular_v2_settings;
use settings::{idle, supported};

/// The text that leads each refusal that names a feature.
pub const V2_CIRCULAR: &str = "V2 circular";
/// The most turns of one level, and of all levels: the work bound of one plan.
const MAX_TURNS: f64 = 2000.0;
const MAX_WORK: f64 = 20_000.0;
/// The most turns of one helix (the limit of the entry stage).
const MAX_HELIX_TURNS: f64 = 1024.0;
/// The height (mm) above the material where a helix starts.
const HELIX_AIR: f64 = 0.5;
/// How many flatter helices are tried when one crosses an earlier move, and the most moves that are read for that.
const FLATTER: u32 = 12;
const CROSS_READ: usize = 1500;
/// The sides of the outline that the entry stage reads; it stands outside the exact circle.
const SIDES: usize = 64;

/// How a level is entered.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    /// As the page of Circular says: a plunge beside the centre, or a helix at the plunge feed.
    #[default]
    Page,
    /// #4889: a plunge on the centre itself, in a hole that is open for the whole tool.
    Axis,
    /// #4889: the helix at this feed. Where it is as wide as the ring, its closing circle is the ring.
    Helix(f64),
}

/// The tool and the stock of one V2 Circular, beyond [`CircularParams`]. The top of the stock over the hole is
/// `links.approach.stock_top`: the ladder starts there. That read may lower a feed only, so three more heights are given,
/// each an upper bound of what stands: `raw_top` is the top of the stock ANYWHERE, `hole_top` the one over the hole (the
/// first rapid down stops over it), and `beside` the one that each band of `bands` can reach (an earlier operation can
/// lower the stock over the hole and leave a rib beside it). A band with no height of its own is read against `raw_top`.
#[derive(Clone, Debug)]
pub struct CircularV2Job<'a> {
    pub raw_top: f64,
    pub hole_top: f64,
    pub beside: &'a [f64],
    pub stock_bottom: f64,
    /// How far the floor may be under the bottom of the stock: 0 for a Circular, the Break-through of a through hole. No
    /// level is cut there in the air: the last level in the stock goes on to the floor.
    pub below: f64,
    pub way: Way,
    /// The steepest descent (degrees) that the maker of the tool allows, where it is stated.
    pub max_ramp: Option<f64>,
    /// The flute (its length is the usable edge) and the other bands above it. A job with no flute is refused.
    pub flute: Option<Band>,
    pub bands: &'a [Band],
    /// The fixtures. The part is judged by the shared laws: a box of a facet of a round wall reaches into the hole.
    pub obstacles: &'a [Obstacle],
    /// Closed meshes that may prove a fixture box clear of one upright band about the hole (#9021).
    /// The name is the one in `who` (`fixture 'Vise 100 mm'`). No entry keeps the box.
    pub meshes: &'a [(&'a str, &'a camcraft_sim::fixture_mesh::FixtureMesh)],
}

impl PartialEq for CircularV2Job<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.raw_top == other.raw_top
            && self.hole_top == other.hole_top
            && self.beside == other.beside
            && self.stock_bottom == other.stock_bottom
            && self.below == other.below
            && self.way == other.way
            && self.max_ramp == other.max_ramp
            && self.flute == other.flute
            && self.bands == other.bands
            && self.obstacles == other.obstacles
    }
}

impl CircularV2Job<'_> {
    /// The highest stock that each band above the flute can reach.
    fn reached(&self) -> impl Iterator<Item = (&Band, f64)> {
        self.bands.iter().enumerate().map(|(i, b)| (b, self.beside.get(i).copied().filter(|z| z.is_finite()).unwrap_or(self.raw_top)))
    }
}

fn refuse(what: &str) -> GenError {
    refused(V2_CIRCULAR, what)
}

fn kernel<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, GenError> {
    named(V2_CIRCULAR, r)
}

/// What each level shares: the area and the tool for the entry stage, and the finish step.
struct Shared<'a> {
    p: &'a CircularParams,
    area: KernelRegion,
    tool: ToolShape,
    choice: EntryChoice,
    kind: EntryKind,
    track: Track,
    start: Start,
    helix_feed: f64,
}

impl<'a> Shared<'a> {
    fn new(p: &'a CircularParams, (start, way): (Start, Way), angle: f64, track: Track, top: f64, flute: f64) -> Result<Self, GenError> {
        let r = 0.5 * p.tool_diameter;
        // The outline stands round the exact circle, so the area of the tool centre holds the whole circle `rc`. The
        // proofs on the final moves hold the wall, not this outline.
        let out = (track.rc + r) / (std::f64::consts::PI / SIDES as f64).cos();
        let ring = (0..SIDES).map(|k| (k as f64 / SIDES as f64 * std::f64::consts::TAU).sin_cos()).map(|(s, c)| Point2::new(out * c, out * s)).collect();
        let selection = kernel(Selection::face(ring, vec![]))?;
        let bounds = kernel(Bounds::new(None, Region::empty(), top, p.bottom_z))?;
        let tool = kernel(ToolShape::disc(r, 0.0, p.links.approach.center_cutting, flute))?;
        let area = kernel(region(&selection, MaterialSide::Inside, &bounds, kernel(WorkPlane::setup_xy(p.bottom_z))?, tool, 0.0))?;
        let (kind, radius) = match start {
            Start::Plunge => (EntryKind::Plunge, None),
            Start::Helix(h) => (EntryKind::Helix, Some(h)),
        };
        let choice = kernel(EntryChoice::new(kind, 0.0, vec![]))?.with_material(kernel(MaterialChoice::new(angle, radius))?);
        let helix_feed = if let Way::Helix(feed) = way { feed } else { p.plunge_feed };
        Ok(Self { p, area, tool, choice, kind, track, start, helix_feed })
    }

    /// The path of the level at `z` under material up to `top`, about the origin. Nothing over the hole can stand higher
    /// than `stands`: the rapid down stops over it.
    fn level(&self, (z, top): (f64, f64), stands: f64, finish: &Step, tool: &[(&Band, f64)]) -> Result<Toolpath, GenError> {
        let p = self.p;
        let air = if self.start == Start::Plunge { DEFAULT_PLUNGE_HEIGHT } else { HELIX_AIR };
        // A tool with a dead centre is never fed straight down where stock can stand: its helix starts over all of it.
        let air = if p.links.approach.center_cutting { air } else { stands.max(top) - top + air }.min(p.clearance_z - top);
        let heights = kernel(Heights::new(top - z, air, p.clearance_z - z))?;
        let stage = kernel(EntryStage::new(heights, kernel(ArcChoice::new(self.tool.radius(), 90.0))?, FIT_TOL))?;
        let r0 = self.track.xs.first().copied().unwrap_or(0.0);
        // The first cut as the entry stage reads it: along +Y, so a helix that ends tangent to it is about the centre.
        let first = vec![kernel(PlanePoint::flat(Point2::new(r0, 0.0)))?, kernel(PlanePoint::flat(Point2::new(r0, if r0 > 0.0 { r0 } else { 1.0 })))?];
        let first = kernel(Cut::new(kernel(Curve::new(first, None, false, 0, Family::Row))?, None))?;
        let entry = match kernel(stage.entry(&first, &self.area, &Region::empty(), &self.choice))? {
            Verdict::Done { out, fallbacks, .. } if fallbacks.is_empty() && out.kind() == self.kind => out,
            Verdict::Done { out, .. } => return Err(refuse(&format!("cannot enter by a {}: the only entry that fits is a {}", self.kind.name(), out.kind().name()))),
            _ => return Err(refuse(&format!("cannot enter by a {}", self.kind.name()))),
        };
        if entry.arcs().iter().any(|a| a.centre().x.hypot(a.centre().y) > 1e-6) {
            return Err(refuse("cannot enter by a helix about the centre of the hole"));
        }
        let plan = kernel(Plan::new(vec![Step::Entry(entry), finish.clone(), Step::Exit(exit_at(V2_CIRCULAR, heights)?)]))?;
        let feeds = kernel(EmitFeeds::new(p.feed, p.plunge_feed, self.helix_feed))?;
        let emitted = kernel(emit_levels(&[LevelPlan { plan: &plan, plane: kernel(WorkPlane::setup_xy(z))? }], kernel(EmitHeights::new(p.clearance_z, top))?, feeds))?;
        Ok(self.fast_down(&emitted.path, stands.max(top) + DEFAULT_PLUNGE_HEIGHT, tool))
    }

    /// The first fed move straight down from the clearance plane as a rapid, down to `to` at most. Only where the whole
    /// tool stays in the hole that the levels above opened; else the move stays a feed.
    fn fast_down(&self, path: &Toolpath, to: f64, tool: &[(&Band, f64)]) -> Toolpath {
        let Some(from) = path.start() else { return Toolpath::new(Vec::new()) };
        let wall = self.track.rc + self.tool.radius();
        let mut b = PathBuilder::new(from);
        let mut todo = true;
        for m in &path.moves {
            let straight = m.kind == MoveKind::Plunge && m.arc.is_none() && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) <= 1e-9;
            if std::mem::take(&mut todo) && straight && m.from.z >= self.p.clearance_z - 1e-9 && m.from.z > to {
                // The converter reaches its own height by another sum: where the two are one height, its number is
                // used, so no move of a rounding step is left.
                let stop = if m.to.z > to - 1e-6 { m.to.z } else { to };
                if check::column_clear(tool, m.to.x.hypot(m.to.y), stop, wall).is_none() {
                    b.push(MoveKind::Rapid, Point3::new(m.to.x, m.to.y, stop), None);
                }
            }
            todo &= straight || m.kind == MoveKind::Rapid;
            match m.arc {
                Some(a) => b.push_arc(m.kind, m.to, m.feed, a.center, a.ccw),
                None => b.push(m.kind, m.to, m.feed),
            }
        }
        b.finish()
    }
}

/// The V2 path of a Circular: for each level one unbroken path from the entry near the centre to the wall and away from
/// it. Refused, never cut in part, when anything cannot be proved. The way off a level can cross the helix of the next one
/// at one height, over the floor that is cut, and the shared crossing law reports it. A helix that goes down a little
/// flatter, and a way off that rises a little less, pass that place at two heights.
pub fn circular_v2(p: &CircularParams, job: &CircularV2Job<'_>) -> Result<Toolpath, GenError> {
    crate::machining2d::v2_shared::camcraft_only(V2_CIRCULAR)?;
    let (angle, why) = if supported(p)? == Start::Plunge { (DEFAULT_RAMP_ANGLE, "") } else { angle::entry(p, job.way, job.max_ramp)? };
    let (mut path, runs) = planned(p, job, angle, 1.0)?;
    if p.entry == Entry3D::Helix {
        let how = if runs < angle - 1e-9 { format!("{runs:.2} degrees and not {angle:.2} ({why}): so it starts under the clearance plane") } else { format!("{angle:.1} degrees: {why}") };
        path.notes.push(format!("{V2_CIRCULAR}: the helix of each level goes down at {how}"));
    }
    let crosses = |path: &Toolpath| path.moves.len() <= CROSS_READ && !verify_crossed_pairs(path, 0.01).is_empty();
    if p.entry != Entry3D::Helix || !crosses(&path) {
        return Ok(path);
    }
    for k in 1..=FLATTER {
        let flatter = angle * (1.0 - 0.03 * f64::from(k));
        let Ok((mut other, runs)) = planned(p, job, flatter, 1.0 - 0.06 * f64::from(k)) else { break };
        if !crosses(&other) {
            other.notes.push(format!("{V2_CIRCULAR}: the helix of each level goes down at {runs:.2} degrees and not {angle:.2} ({why}): so it crosses no earlier move"));
            return Ok(other);
        }
    }
    Ok(path)
}

/// The path with a helix of `angle` degrees at most, and a way off the wall that rises `rise` of what it can; with the
/// angle that its helix has.
fn planned(p: &CircularParams, job: &CircularV2Job<'_>, mut angle: f64, rise: f64) -> Result<(Toolpath, f64), GenError> {
    let start = supported(p)?;
    let r = 0.5 * p.tool_diameter;
    if p.stepover > r {
        return Err(refuse(&format!("cannot use a stepover of {:.3} mm: it is over the tool radius ({r:.3} mm)", p.stepover)));
    }
    if p.stepover < load::MIN_STEP * r {
        return Err(refuse(&format!("cannot read the load of so small a stepover ({} mm) for this tool: use a stepover of at least {:.3} mm", p.stepover, load::MIN_STEP * r)));
    }
    centre_law(p, start)?;
    p.validate()?;
    let Some(stock_top) = p.links.approach.stock_top.filter(|z| z.is_finite() && job.raw_top.is_finite()) else { return Err(refuse("needs the top of the stock, and none is known")) };
    let (top, raw_top) = (p.top_z.max(stock_top), job.raw_top.max(stock_top));
    if !(p.clearance_z > raw_top && p.clearance_z > top) {
        return Err(refuse(&format!("needs the clearance plane above the top of the stock (Z{:.3})", raw_top.max(top))));
    }
    if p.bottom_z < job.stock_bottom - job.below - 1e-6 || job.stock_bottom.is_nan() || job.below.is_nan() {
        return Err(refuse(&format!("cannot cut Z{:.3}: it is under the bottom of the stock (Z{:.3})", p.bottom_z, job.stock_bottom)));
    }
    // Nothing is cut under the bottom of the stock.
    let solid = p.bottom_z.max(job.stock_bottom);
    if top - solid <= 1e-6 {
        return Err(refuse("has no depth to cut: the floor is at the top of the stock"));
    }
    let rc = p.radius - p.stock_to_leave - r;
    if rc < path::MIN_ROOM - 1e-9 {
        return Err(refuse(&format!("has no room: a tool of {:.3} mm in a hole of {:.3} mm. Use Drill or Bore", p.tool_diameter, 2.0 * (p.radius - p.stock_to_leave))));
    }
    let sizes = path::sizes(V2_CIRCULAR, rc, r, p.stepover, start)?.entered(job.way, rc, p.stepover);
    // The work bound, before anything is allocated.
    let count = ((top - p.bottom_z) / p.stepdown).ceil().max(1.0);
    if !(sizes.turns <= MAX_TURNS && (sizes.turns + 1.0) * count <= MAX_WORK) {
        return Err(refuse(&format!("needs too much work ({:.0} turns on {count:.0} levels): use a larger stepover or stepdown", sizes.turns)));
    }
    let mut ladder = p.links.approach;
    ladder.stock_top = None;
    let mut above = top;
    let mut levels: Vec<(f64, f64)> = cut_levels_for(top, &ladder, solid, p.stepdown)?.into_iter().map(|z| (z, std::mem::replace(&mut above, z))).collect();
    if let Some(last) = levels.last_mut() {
        last.0 = p.bottom_z;
    }
    let hole_top = if job.hole_top.is_finite() { job.hole_top.max(top) } else { raw_top };
    if let Start::Helix(h) = start {
        // Each floor with the height that its helix starts over.
        let over = levels.iter().enumerate().map(|(k, &(z, top))| (z, if k == 0 && !p.links.approach.center_cutting { hole_top } else { top }));
        let deepest = over.clone().map(|(z, top)| top - z).fold(0.0, f64::max) + HELIX_AIR;
        angle = angle::under_clearance(angle, h, over, p.clearance_z);
        let turns = deepest / (std::f64::consts::TAU * h * angle.to_radians().tan());
        if turns > MAX_HELIX_TURNS - 1.0 {
            return Err(refuse(&format!("needs {turns:.0} turns of the helix for one level: use a larger helix radius or helix angle, a smaller stepdown, or a higher clearance plane")));
        }
    }
    assembly(job, &levels, r)?;
    steel(p, job, rc)?;
    let flute = job.flute.as_ref().map_or(r, |b| b.hi);
    let mut track = path::track(sizes, rc, r, p.clearance_z - levels.first().map_or(top, |l| l.0));
    track.rise *= rise;
    let s = Shared::new(p, (start, job.way), angle, track, top, flute)?;
    let read = load::load(&s.track, &s.area, r, p.stepover, start)?;
    let finish = Step::Finish(s.track.step(V2_CIRCULAR)?);
    let tool: Vec<(&Band, f64)> = job.flute.iter().map(|b| (b, raw_top)).chain(job.reached()).collect();
    let mut out = Toolpath::new(Vec::new());
    for (k, &level) in levels.iter().enumerate() {
        crate::cancel::check_inner()?;
        // A top that was read lower may start the ladder, never end a rapid (`hole_top` is an upper bound).
        let one = s.level(level, if k == 0 { hole_top } else { level.1 }, &finish, &tool)?;
        // Each level starts and ends at the clearance plane.
        if let (Some(end), Some(start)) = (out.end(), one.start()) {
            let mut b = PathBuilder::new(end);
            b.push(MoveKind::Rapid, start, None);
            out.moves.extend(b.finish().moves);
        }
        out.moves.extend(one.moves);
    }
    let mut out = path::placed(&out, p.center, !p.climb);
    let facts = check::Facts {
        at: p.center,
        rc,
        r,
        levels: &levels,
        raw_top,
        hole_top,
        clearance: p.clearance_z,
        feed: p.feed,
        plunge_feed: p.plunge_feed,
        helix_feed: s.helix_feed,
        climb: p.climb,
        plunge: start == Start::Plunge && p.links.approach.center_cutting,
        centre: p.links.approach.center_cutting,
        angle,
        bands: &tool,
    };
    check::judge(&out, &facts).map_err(|why| refuse(&why))?;
    let widest = read.map_or(String::new(), |l| format!("; the widest cut reads {:.2} mm (up to {:.2} mm too high)", l.widest, l.within));
    let turns = if s.track.turns == 0 { "no turn between the entry and the ring".to_string() } else { format!("{} turns a level at a {:.3} mm step", s.track.turns, s.track.pitch) };
    out.notes.push(format!("{V2_CIRCULAR}: {turns}, then one circle on the wall{widest}"));
    let idle = idle(p);
    if !idle.is_empty() {
        out.notes.push(format!("{V2_CIRCULAR}: {} set and not used: each level is one path with no hop", idle.join(", ")));
    }
    Ok((out, angle))
}
