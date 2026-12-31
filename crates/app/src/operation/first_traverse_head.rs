//! #9727: the first rapids of a 3+2 plane on a machine whose head tilts. The
//! clearance height of the plane is measured along the tilted tool. The post
//! writes the same number as the Z of the upright tool, before the head turns:
//! `G00 Z<clearance>`, `G00 X Y`, then one `G00 X Y Z A B` to the tilted start.
//! Where the start is at or over the clearance height, it writes no `G00 X Y`
//! (`xyFirst` in `fanuc.cps` and `doosan-dnm.cps`): the tool goes up to the Z of the
//! start, and the last block crosses X and Y while the head turns.
//! The other first-traverse laws read the height along the tilted tool, or the
//! rotaries that turn the work. Three reads close the gap:
//!
//! 1. The upright tool comes from an unknown X/Y at that Z, so the Z has to be
//!    over the stock and the fixtures in the world.
//! 2. The rapid that turns the head is swept with the whole tool (flutes, shank,
//!    holder, spindle housing) against the start stock and the fixtures. A control
//!    can move all axes in proportion, or each axis at its own rapid rate, so the
//!    two ways are read. The rotaries go to the joints that the post writes
//!    ([`HeadTurn`]).
//! 3. Where the turn also crosses X and Y, the place of the tool is not known while
//!    it leans. The lowest point of the leaning tool on the way then has to be over
//!    the stock and the fixtures, at each X and Y.
//!
//! A finding of the reads 2 and 3 names a clearance height at which all are clear.
//! The start is the end of the first rapid: a post writes only the end of a move.
//!
//! It does not read a machine whose table tilts too, nor a post that turns the
//! rotaries first (`docs/decisions/9727-tilt-head-first-rapid.md`).
//!
//! Provenance: our own reading of the shop rule "never traverse through uncut
//! stock or steel" and of the move order of our own posts; no vendor material
//! consulted.

use flecs_ecs::prelude::World;

use crate::cl::tilt_chain::Chain;
use crate::cl::{Move, MoveKind, TiltedFrame, Toolpath};
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::{Point3, Triangle};
use crate::machine::AxisLimits;
use crate::machine::head_turn::{HeadTurn, Step, cut};
use crate::verify::{self, POSTED_ROUNDING, RoundBar, Warning, Workholding};

use super::material::Z_TOL;
use super::tilted_top::facet_bounds;
use super::{OpParams, Operation};

/// How far under the clearance a start can be and still be on it in the CL text, mm: half
/// of the 0.001 mm of a position, and the 0.000001 mm of the clearance.
const START_ROUNDING: f64 = 0.000_501;
/// How deep the turn can go in the stock and still be a touch, mm: a facing pass
/// starts with the flank on the edge of the stock.
const TOUCH: f64 = 0.05;
/// The step of the first read of a way, mm at the far end of the tool. The sweep turns
/// the tool in pose letters between two steps, so it can be the half of a step off the
/// posted way ([`HeadTurn::steps`]).
const STEP: f64 = 0.5;
/// The step of the read of the lowest point, mm at the far end of the tool: no point of
/// the tool is more than the half of it away from where a read pose has it.
const LEAN_STEP: f64 = 0.2;
/// A step that is not called clear is cut into these parts, one count after the other.
/// The sweep grows the tool by the half of a step. Its search can miss a proof where there
/// is one, and it can give a wrong one for a leaning tool in the metal: the two until #9941
/// is repaired. But for that, a true strike stays in one part of each cut.
const CUTS: [usize; 6] = [10, 2, 2, 2, 2, 2];
/// The most that the search for a clear height goes up, mm.
const MOST_RAISE: u32 = 1024;

/// The metal that stands when the operation starts, in the world.
pub(super) struct Metal<'a> {
    /// The mesh of the stock, or of what an earlier setup left of it.
    pub stock: Option<&'a [Triangle]>,
    pub stock_box: Option<(Point3, Point3)>,
    /// The source of the operation: the part, or the stock itself.
    pub part: &'a [Triangle],
    /// The true round of a stock that is declared as a cylinder (#9400).
    pub round: Option<RoundBar>,
    /// The highest points of the stock that stands round the setup's own (#9164).
    pub standing: &'a [Point3],
    /// The blocks past the first one, one list for each (#9377).
    pub blocks: &'a [Vec<Point3>],
}

/// Whether each rotary that can lean the tool is in the head.
pub(super) fn rides(rotaries: Option<&[AxisLimits]>) -> bool {
    rotaries.is_some_and(|r| super::first_traverse::tilting_all(r, false))
}

/// Whether this law can read the operation on the machine of its setup: the
/// order that the post declares then decides (`first_traverse_posed::post_order`).
pub(super) fn tilts_head(world: &World, setup: Option<&str>, params: &OpParams) -> bool {
    params.tilt().is_some() && crate::machine::of_setup(world, setup).1.is_some_and(|m| rides(Some(&m.axes)))
}

/// The clearance height that the post writes (`posting_streams`): the reference of the
/// height is read in the Z of the setup. `along`, the height along the tilted tool, is a
/// different number for each reference but a fixed one. The post refuses by name a height
/// that does not resolve.
pub(super) fn posted_clearance((world, op): (&World, &Operation), along: f64) -> f64 {
    super::resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params).map_or(along, |hs| hs.clearance)
}

/// Adds the finding of the first rapids of `path` (in the world) to `warns`.
/// `clearance` is the number that the post writes ([`posted_clearance`]).
pub(super) fn judge(
    (world, op): (&World, &Operation),
    path: &Toolpath,
    frame: &TiltedFrame,
    clearance: f64,
    metal: &Metal<'_>,
    fixtures: &[FixtureBox],
    warns: &mut Vec<Warning>,
) {
    let Some(first) = path.moves.first().filter(|m| [m.from, m.to].iter().all(|p| [p.x, p.y, p.z, clearance].iter().all(|v| v.is_finite()))) else { return };
    if frame.is_upright() {
        return;
    }
    if first.kind != MoveKind::Rapid {
        // The post then turns the head in a feed. Each kind that tilts opens with a rapid
        // (`PathBuilder::approached`), so this law does not read that turn: it holds it.
        warns.push(Warning::HeadTurnHit { at: 0, height_mm: clearance, fixture: false, clear_mm: None });
        return;
    }
    let start = first.to;
    let Some(tool) = Assembly::of(world, op) else { return };
    let setup = op.setup.as_deref();
    let known = crate::model_fidelity::stock_fidelity_known(world, setup);
    let Some(machine) = crate::machine::of_setup(world, setup).1 else { return };
    // The travel is in the program, and the heights are in the world.
    let origin_z = crate::posting::wcs_context(world, setup).1[2];
    let chain = crate::machine::tilt_chain::of_machine(&machine);
    let first = First {
        start,
        // A first rapid that goes down ends at a height of its own.
        rises: (frame.z_local(first.to) - frame.z_local(first.from)).abs() < 1e-6,
        axis: frame.axis,
        clearance,
        lowest: tool.lowest_on(&HeadTurn::new(&chain, start, start, frame.axis), &machine.axes),
        chain,
        axes: &machine.axes,
        reach: machine.axis(2).and_then(AxisLimits::program_travel).map_or(f64::INFINITY, |(lo, hi)| origin_z + lo.max(hi)),
        top: top_of(metal),
        solids: metal_solids(metal, known),
        boxes: metal_boxes(metal, known),
        fixtures,
        meshes: crate::fixture::meshes_for(world, setup),
        // A fixture is read as the fixture law reads it, with the way that the
        // control can leave the path.
        swell: crate::smoothing::deviation_of(world, op),
        tool,
    };
    warns.extend(first.crossing(clearance));
    let (stock, fixture) = first.turn_hits(clearance);
    if !stock && !fixture {
        return;
    }
    let (height_mm, clear_mm) = (clearance.max(start.z), first.clear_height());
    let found = [(stock, false), (fixture, true)].into_iter().filter(|(hit, _)| *hit);
    warns.extend(found.map(|(_, fixture)| Warning::HeadTurnHit { at: 0, height_mm, fixture, clear_mm }));
}

/// The first rapids of one operation and the metal round them.
struct First<'a> {
    /// The start at the posted clearance, and the tilted tool there.
    start: Point3,
    axis: [f64; 3],
    clearance: f64,
    /// Whether the start is on the clearance plane, so that it goes up with it.
    rises: bool,
    /// The lowest point of the tool on the ways of the turn, over the tip (0 or less).
    lowest: f64,
    chain: Chain,
    axes: &'a [AxisLimits],
    /// The highest Z in the world that the machine can reach, where it states one.
    reach: f64,
    top: f64,
    solids: Vec<MeshedFixture>,
    boxes: Vec<FixtureBox>,
    fixtures: &'a [FixtureBox],
    meshes: Vec<MeshedFixture>,
    swell: f64,
    tool: Assembly,
}

impl First<'_> {
    /// The finding of the upright tool that crosses at the clearance height `z`.
    fn crossing(&self, z: f64) -> Option<Warning> {
        // The posted number is rounded and can go under a top that it is on (#9272).
        let low = Toolpath::new(vec![rapid(Point3::new(self.start.x, self.start.y, z - POSTED_ROUNDING), self.start)]);
        match verify::first_traverse_low(&low, self.top, self.fixtures, |p| p.z, Z_TOL)? {
            Warning::FirstTraverseLow { at, top_mm, fixture, tilted, .. } => Some(Warning::FirstTraverseLow { at, height_mm: z, top_mm, fixture, tilted, lathe: false }),
            _ => None,
        }
    }

    /// Whether the turn from the clearance height `z` hits the stock, and a fixture.
    /// The start goes along the tilted tool with the height.
    fn turn_hits(&self, z: f64) -> (bool, bool) {
        let up = if self.rises { z - self.clearance } else { 0.0 };
        let start = Point3::new(self.start.x + up * self.axis[0], self.start.y + up * self.axis[1], self.start.z + up * self.axis[2]);
        // `traverseZ`: X and Y at the higher of the clearance and the start.
        let over = Point3::new(start.x, start.y, z.max(start.z));
        let mut hits = (false, false);
        // `xyFirst`: a start at or over the clearance gets no X/Y block of its own. The
        // post reads the start from the CL text, which rounds it to 0.001 mm, so a start
        // that is under the clearance by half of that can be on it for the post.
        if start.z >= z - START_ROUNDING {
            let low = start.z - POSTED_ROUNDING + self.lowest;
            hits = (low < self.top - TOUCH, self.fixtures.iter().any(|b| low < b.max.z + self.swell));
        }
        let turn = HeadTurn::new(&self.chain, over, start, self.axis);
        for way in turn.ways(self.axes) {
            let swept = Swept { tool: &self.tool, turn: &turn, steps: turn.steps(&way, STEP, self.tool.reach()) };
            hits.0 = hits.0 || self.solids.iter().any(|m| swept.meets(&[m.aabb], std::slice::from_ref(m), -TOUCH)) || swept.meets(&self.boxes, &[], -TOUCH);
            hits.1 = hits.1 || swept.meets(self.fixtures, &self.meshes, self.swell);
        }
        hits
    }

    /// A clearance height, in whole mm, at which the three reads are clear. It is read
    /// itself and not worked out; `None` where the search finds none that the machine
    /// can reach.
    fn clear_height(&self) -> Option<f64> {
        let base = self.clearance.floor();
        let clear = |up: u32| {
            let z = base + f64::from(up);
            self.crossing(z).is_none() && self.turn_hits(z) == (false, false)
        };
        let most = (self.reach - base).floor().clamp(0.0, f64::from(MOST_RAISE)) as u32;
        let (mut held, mut free) = (0, 1.min(most));
        while free == held || !clear(free) {
            if free == most {
                return None;
            }
            (held, free) = (free, (free * 2).min(most));
        }
        while free - held > 1 {
            let mid = held + (free - held) / 2;
            if clear(mid) {
                free = mid;
            } else {
                held = mid;
            }
        }
        Some(base + f64::from(free))
    }
}

fn rapid(from: Point3, to: Point3) -> Move {
    Move::new(MoveKind::Rapid, from, to, None)
}

/// One way of the turn, for the reads against the metal.
struct Swept<'a> {
    tool: &'a Assembly,
    turn: &'a HeadTurn,
    steps: Vec<Step>,
}

impl Swept<'_> {
    /// Whether the tool meets the metal that is grown by `swell` (smaller where it is
    /// negative). The first read is larger by the most that the sweep can be off the posted
    /// way ([`STEP`]). That is a reserve: no test and none of the random jobs of the
    /// reviews of #9905 has a strike that is lost without it. "Clear" is as good as the
    /// search of the sweep, which can be wrong for a leaning tool (#9941).
    fn meets(&self, boxes: &[FixtureBox], meshes: &[MeshedFixture], swell: f64) -> bool {
        let near = self.struck(&self.steps, &Grown::new(boxes, meshes, swell + 0.5 * STEP));
        let exact = Grown::new(boxes, meshes, swell);
        near.into_iter().any(|step| self.stays(step, &CUTS, &exact))
    }

    /// Whether a hit in `step` stays through each of `cuts`.
    fn stays(&self, step: Step, cuts: &[usize], metal: &Grown) -> bool {
        let Some((n, finer)) = cuts.split_first() else { return true };
        self.struck(&cut(step, *n), metal).into_iter().any(|part| self.stays(part, finer, metal))
    }

    /// The steps that the sweep does not call clear of `metal`.
    fn struck(&self, steps: &[Step], metal: &Grown) -> Vec<Step> {
        // The move 0 only holds the pose of the first step.
        let mut at: Vec<usize> = self.tool.hits(&self.turn.path(steps), metal).iter().map(|w| verify::kind_and_move(w).1).filter(|at| *at > 0).collect();
        at.sort_unstable();
        at.dedup();
        at.into_iter().filter_map(|at| steps.get(at - 1).copied()).collect()
    }
}

/// Boxes and their closed meshes, grown by one distance.
struct Grown {
    boxes: Vec<FixtureBox>,
    meshes: Vec<MeshedFixture>,
    by: f64,
}

impl Grown {
    fn new(boxes: &[FixtureBox], meshes: &[MeshedFixture], by: f64) -> Self {
        let grown = |b: &FixtureBox| crate::fixture_struck::grown(b, by);
        let meshes = meshes.iter().map(|m| MeshedFixture::new(m.name.clone(), grown(&m.aabb), m.triangles().into())).collect();
        Self { boxes: boxes.iter().map(grown).collect(), meshes, by }
    }
}

/// The highest Z of the metal in the world.
fn top_of(m: &Metal<'_>) -> f64 {
    let meshes = m.stock.unwrap_or(&[]).iter().chain(m.part).flat_map(|t| [t.a, t.b, t.c]);
    let points = m.standing.iter().chain(m.blocks.iter().flatten()).copied();
    meshes.chain(points).chain(m.stock_box.map(|(_, hi)| hi)).map(|p| p.z).chain(m.round.map(|r| r.top())).fold(f64::NEG_INFINITY, f64::max)
}

/// The metal that has a mesh to read. A mesh that is not closed is read as its box
/// (`fixture_mesh`). A stock whose mesh is coarser than promised is in
/// [`metal_boxes`] too.
fn metal_solids(m: &Metal<'_>, known: bool) -> Vec<MeshedFixture> {
    let round = m.round.map(|r| r.solid());
    [m.stock.filter(|_| known), Some(m.part), round.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(|facets| {
            let (min, max) = facet_bounds(facets)?;
            Some(MeshedFixture::new(String::from("stock"), FixtureBox { min, max }, facets.to_vec().into()))
        })
        .collect()
}

/// The metal that has no mesh to read, each as the box round it.
fn metal_boxes(m: &Metal<'_>, known: bool) -> Vec<FixtureBox> {
    let round = |points: &[Point3]| {
        let mut points = points.iter();
        let first = *points.next()?;
        Some(points.fold(FixtureBox { min: first, max: first }, |b, p| FixtureBox {
            min: Point3::new(b.min.x.min(p.x), b.min.y.min(p.y), b.min.z.min(p.z)),
            max: Point3::new(b.max.x.max(p.x), b.max.y.max(p.y), b.max.z.max(p.z)),
        }))
    };
    let stock = m.stock_box.filter(|_| !known || m.stock.is_none_or(<[_]>::is_empty) && m.part.is_empty());
    let stock = stock.map(|(min, max)| FixtureBox { min, max });
    stock.into_iter().chain(round(m.standing)).chain(m.blocks.iter().filter_map(|b| round(b))).collect()
}

/// The tool of an operation as the fixture laws of the post read it
/// (`fixture_struck::op_hits_at`).
struct Assembly {
    geom: crate::tools::ToolGeom,
    stack: camcraft_tools::holder_profile::HolderStack,
    spindle: Option<(f64, f64)>,
}

impl Assembly {
    /// `None` for a tool that is gone or whose body does not fit it: the post
    /// refuses each of them by name.
    fn of(world: &World, op: &Operation) -> Option<Self> {
        let entity = crate::model::find_by_name(world, &op.tool)?;
        let tool = crate::model::tool_of(world, &entity)?;
        let stored = tool.geom();
        let neck = crate::tool_cutter::neck_of(world, &entity, &tool);
        let (tool, body) = crate::tool_body::judged(world, &entity, tool).ok()?;
        let tool = super::planned_tool(tool, &op.params);
        let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
        Some(Self {
            geom: crate::undercut::fixture_geom(&tool),
            stack: crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck),
            spindle: crate::fixture_struck::housing_of(crate::machine::of_setup(world, op.setup.as_deref()).1.as_ref()),
        })
    }

    /// The lowest point of the tool over its tip on each way of `turn`, mm: the lower rim
    /// of a part of the tool, less the half of a step. The Z of the tip stands still.
    fn lowest_on(&self, turn: &HeadTurn, axes: &[AxisLimits]) -> f64 {
        let stack = verify::steel_stack(&self.geom, &self.stack, self.spindle);
        let low = |u: [f64; 3]| stack.iter().map(|b| (b.lo * u[2]).min(b.hi * u[2]) - b.r * u[0].hypot(u[1])).fold(0.0, f64::min);
        let ways = turn.ways(axes);
        let poses = ways.iter().flat_map(|way| turn.path(&turn.steps(way, LEAN_STEP, self.reach())).moves);
        poses.filter_map(|m| m.axis).map(low).fold(0.0, f64::min) - 0.5 * LEAN_STEP
    }

    /// The farthest point of the tool from its tip, mm.
    fn reach(&self) -> f64 {
        verify::steel_stack(&self.geom, &self.stack, self.spindle).iter().map(|b| b.hi.hypot(b.r)).fold(0.0, f64::max)
    }

    /// The hits of the tool on `path`. A box that has its closed mesh is read as that mesh.
    fn hits(&self, path: &Toolpath, metal: &Grown) -> Vec<Warning> {
        if metal.boxes.is_empty() {
            return Vec::new();
        }
        let steel = Workholding { turning: &metal.boxes, fixed: &[], axis: None, a_turn_short: false, chain: None };
        crate::fixture_struck::padded_hits(path, (&self.geom, &self.stack), &steel, self.spindle, &metal.meshes, (super::GOUGE_TOL, metal.by))
    }
}

#[cfg(test)]
#[path = "first_traverse_head_tests.rs"]
mod tests;
