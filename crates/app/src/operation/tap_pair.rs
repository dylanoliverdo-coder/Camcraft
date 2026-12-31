//! Issue #6125: a tap drill paired with its thread - a Drill operation whose every hole is threaded on the same axis by a Tap or Thread operation of its setup may cut its hole's wall inside the thread's internal minor-diameter band (the maintainer's rule, option A, as corrected); ISO 724 basic minor diameter, ISO 965-1 tolerance TD1 of the 6H class, our own reading of tapping practice, no vendor material consulted.
//!
//! CAD models a tapped hole at the thread's basic minor diameter D1, and
//! the tap drill (Ø6.8 for M8 x 1.25) is wider than that wall. A tapped
//! hole's minor diameter may lie anywhere from D1 to D1 + TD1 (ISO 965-1;
//! 6H for M8 x 1.25: Ø6.647 to Ø6.912), so a drill inside that band cuts
//! the hole the thread needs. A drill larger than the band leaves too
//! little thread: it keeps its full verdict (a gouge) and is named on its
//! path. Without a pair - a hole off every thread's axis, a hole no thread
//! op names, a tilted op - the drill keeps its full verdict too. The
//! thread's tolerance class is not recorded, so the 6H band is used.
//!
//! A Thread operation that declares a wire thread insert (STI,
//! `operation::ThreadInsert`) is cut round a model hole drawn at the
//! INSERT's nominal diameter, not at the thread's minor. Its tap drill may
//! then cut anywhere from that drawn wall up to the same top (D1 + TD1 of
//! the STI thread): the band's floor is the drawn wall, and the drill is
//! judged at its diameter less `D1 + TD1 - nominal`, so a drill at the
//! band's top just meets the drawn wall and one past it still gouges.
//!
//! #9909: the band is for a wall that is drawn at the thread's minor
//! diameter. A hole that the model draws wider (a pilot hole at its real
//! size) has no band: a drill wider than that wall cuts the part. The
//! stock simulation sweeps the drill at its true radius, and the verdict
//! credits the ring past the drawn wall ([`tap_bores`]). Each hole is judged
//! alone, against the walls of its own threads: the thread of one hole never
//! excuses the cut in a different hole. #10070: nor the thread of one feature
//! the cut in a second feature under it, on the same axis.

use flecs_ecs::prelude::World;

use camcraft_tools::thread_mill as form;
use camcraft_tools::thread_table::{STD_METRIC, STD_UN, StdName, ThreadHand, ThreadSpec, tap_drill, td1_6h};

use crate::drilling::CycleChoice;
use crate::geo2d::Point2;
use crate::model;
use crate::operation::{OpParams, STI_MINOR_RISE_PER_PITCH};
use crate::tools::{Tool, ToolKind};
use camcraft_sim::stock_sim::{DrillCut, TapBore, ThreadWall, WALL_FIT, other_wall, unthreaded_wall};

/// How far a drilled hole's axis may stand from a thread's axis and
/// still be the same hole, mm. Recognised holes share one lattice point;
/// this only absorbs float noise in typed coordinates.
pub const PAIR_AXIS_TOL: f64 = 0.01;

/// How far a pitch may stand from a table row's and still be it, mm.
const SAME_PITCH: f64 = 1e-3;
/// How far a hole may stand outside a table row's minor band and still be
/// read as that size, mm on the diameter (a wall rounded to 0.01).
const SAME_MINOR: f64 = 0.01;
/// The least a wall may stand off a thread's D1 and still be it, mm on the
/// radius: half of the 0.01 that a drawing rounds a diameter to.
const LEAST_FIT: f64 = 0.0025;

/// One internal thread an operation cuts: its axis, nominal (major)
/// diameter and pitch - and, for a declared wire thread insert, the
/// insert's nominal diameter the model draws the hole at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thread {
    xy: Point2,
    major: f64,
    pitch: f64,
    insert: Option<f64>,
    /// The minor diameter was read from the operation's hole (a thread
    /// mill), and not from the size of a tap.
    from_hole: bool,
    /// #10070: the lowest and the highest Z of the thread that is asked for
    /// (the run-out past a through hole is no thread of the next feature).
    z: [f64; 2],
}

impl Thread {
    /// ISO 724 basic minor diameter D1.
    fn minor(self) -> f64 {
        self.major - 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * self.pitch
    }

    /// The diameter the model draws the hole's wall at: the insert's
    /// nominal for a declared insert, else D1.
    fn wall(self) -> f64 {
        self.insert.unwrap_or_else(|| self.minor())
    }

    /// The table size of a thread mill's hole. A mill's minor is the wall
    /// that its hole has, so a hole inside the band of a table size is read
    /// as that size (#9909): its D1, and not the wider pilot hole. `None` for
    /// a tap (it states its size), an insert, and a size in no table.
    fn table(self) -> Option<StdName> {
        if !self.from_hole || self.insert.is_some() {
            return None;
        }
        let minor = self.minor();
        let mut rows = STD_METRIC.iter().map(StdName::Metric).chain(STD_UN.iter().map(StdName::Un));
        rows.find(|r| {
            (r.pitch_mm() - self.pitch).abs() <= SAME_PITCH
                && r.band().is_ok_and(|(lo, hi)| minor >= lo - SAME_MINOR && minor <= hi + SAME_MINOR)
        })
    }

    /// D1 of the thread that this hole gets: of a declared insert's STI
    /// thread (it states its size, so the hole's record is not asked), else
    /// the table size's, else its own.
    fn d1(self) -> f64 {
        if let Some(n) = self.insert {
            return n + 2.0 * STI_MINOR_RISE_PER_PITCH * self.pitch;
        }
        self.table().and_then(|r| r.band().ok()).map_or_else(|| self.minor(), |(lo, _)| lo)
    }

    /// The radii the model may draw the wall at for the band to apply
    /// (#9909): D1, and for a declared insert its nominal diameter too. A
    /// wall is D1 only when it stands nearer to it than to the pilot hole of
    /// the thread: for M1.6 to M3 that step is less than [`WALL_FIT`].
    fn walls(self) -> Vec<ThreadWall> {
        let d1 = self.d1();
        // An insert's thread has the major that goes with its own D1.
        let major = self.insert.map_or(self.major, |_| d1 + 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * self.pitch);
        let spec = self.table().map_or_else(
            || ThreadSpec::custom(major, self.pitch, ThreadHand::Right),
            |r| ThreadSpec::standard(r, ThreadHand::Right),
        );
        // Half of the step on the radius; an eighth of the band without a rule.
        let half_step = |to: f64, from: f64| (0.25 * (to - from)).clamp(LEAST_FIT, WALL_FIT);
        let fit = match tap_drill(&spec) {
            Ok(pilot) => half_step(pilot, d1),
            Err(_) => td1_6h(self.pitch).map_or(LEAST_FIT, |t| (0.125 * t).clamp(LEAST_FIT, WALL_FIT)),
        };
        let own = ThreadWall { r: 0.5 * d1, fit, pitch: self.pitch, thread: self.z, major: 0.5 * d1 + crate::machining2d::THREAD_DEPTH_PER_PITCH * self.pitch };
        let mut walls = vec![own];
        if let Some(n) = self.insert {
            walls.push(ThreadWall { r: 0.5 * n, fit: half_step(d1.max(n), d1.min(n)), ..own });
        }
        walls
    }
}

/// The band a drill of diameter `d` meets on `t`: `Ok(allowance)` when
/// it lies from the drawn wall ([`Thread::wall`]) up to D1 + TD1 (6H) -
/// the diameter allowance it is judged less, so the band's top just meets
/// the drawn wall - `Err(Some(top))` when it is larger than the band,
/// `Err(None)` when ISO 965-1 has no TD1 for the pitch, and `Ok(None)`
/// for a drill under the wall (no grant needed, none given).
fn band(t: Thread, d: f64) -> Result<Option<f64>, Option<f64>> {
    if d < t.wall() - 1e-9 || !d.is_finite() {
        return Ok(None);
    }
    let td1 = td1_6h(t.pitch).filter(|v| v.is_finite()).ok_or(None)?;
    // #9909: a pilot hole in the band of its thread has that thread's top. A
    // hole drawn under D1 keeps the top of its own size, as in #6125: the
    // band never gets wider than that.
    let top = t.d1().min(t.minor()) + td1;
    // TD1 itself without an insert, so no paired drill's stamp moves.
    let allow = t.insert.map_or(td1, |n| top - n);
    if d <= top + 1e-9 { Ok(Some(allow)) } else { Err(Some(top)) }
}

/// What the threads on a Drill op's axes make of it.
#[derive(Clone, Debug, PartialEq)]
pub enum TapPair {
    /// Every hole is threaded and the drill lies in each band: the drill
    /// is judged at its diameter less `allow` on the diameter (the least
    /// TD1 over its threads), where the model draws each hole at a wall of
    /// its own threads (#9909).
    Band {
        allow: f64,
        /// Each hole's axis and the walls of the threads on it.
        holes: Vec<(Point2, Vec<ThreadWall>)>,
        /// The shifts of the other copies of the operation's pattern folder.
        copies: Vec<[f64; 3]>,
    },
    /// A hole is threaded and the drill is larger than its band: the
    /// full verdict stands, and this sentence names why.
    Over(String),
}

/// Whether `params` with `tool` taps (a Tap-kind tool in a tapping cycle).
fn taps(tool: &Tool, params: &OpParams) -> bool {
    tool.kind == ToolKind::Tap
        && matches!(params, OpParams::Drill { cross, cycle: CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap | CycleChoice::Auto, .. } if cross.is_empty())
}

/// The internal threads `params` with `tool` cuts. Empty for anything
/// that is not a tap or an internal thread mill, or whose pitch does not
/// resolve. A Thread op's hole is its modelled minor wall: its nominal is
/// that wall plus twice the thread depth. `low` is the operation's own
/// bottom, which takes the place of the floor of each hole.
fn threads_of(tool: &Tool, params: &OpParams, low: Option<f64>) -> Vec<Thread> {
    if params.tilt().is_some() {
        return Vec::new();
    }
    match params {
        OpParams::Drill { holes, .. } if taps(tool, params) => {
            let z = |h: &crate::drilling::Hole| [low.unwrap_or(h.floor_z), f64::INFINITY];
            holes.iter().map(|h| Thread { xy: h.xy, major: tool.diameter, pitch: tool.pitch, insert: None, from_hole: false, z: z(h) }).collect()
        }
        OpParams::Thread { holes, pitch, external: false, insert, .. } if form::is_thread_mill(tool.kind) => match form::resolve_pitch(tool, *pitch) {
            // A declared insert the door refuses (`ThreadInsert::refusal`)
            // widens nothing: the thread pairs as if none were declared.
            Ok(p) => {
                let insert = insert
                    .filter(|i| i.refusal(p, tool.thread_form, false, holes).is_none())
                    .map(|i| i.nominal_diameter);
                holes
                    .iter()
                    .map(|h| Thread { xy: h.xy, major: 2.0 * (h.radius + crate::machining2d::THREAD_DEPTH_PER_PITCH * p), pitch: p, insert, from_hole: true, z: [low.unwrap_or(h.floor_z), h.entry_z] })
                    .collect()
            }
            Err(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// What the unsuppressed Tap and Thread operations of its setup make of a
/// plain Drill operation (`op_name`, mounting `tool_name`, with `params`,
/// in `setup`), or `None` - the full verdict, nothing said.
/// [`TapPair::Over`] when a hole stands within [`PAIR_AXIS_TOL`] of a
/// thread whose 6H band (D1 .. D1 + TD1) the drill is larger than; else
/// [`TapPair::Band`] when EVERY hole is so threaded and the drill lies
/// inside each band (D1 <= d <= D1 + TD1); else `None`.
#[must_use]
pub fn pair_of(world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) -> Option<TapPair> {
    let OpParams::Drill { holes, cross, .. } = params else { return None };
    if holes.is_empty() || !cross.is_empty() || params.tilt().is_some() {
        return None;
    }
    let tool = model::find_by_name(world, tool_name).and_then(|t| model::tool_of(world, &t))?;
    if taps(&tool, params) || form::is_thread_mill(tool.kind) {
        return None;
    }
    let d = tool.diameter;
    let here = crate::setup::effective(world, setup);
    let threads: Vec<Thread> = crate::setup::operation_order(world)
        .into_iter()
        .filter(|(name, _)| name != op_name)
        .filter_map(|(_, e)| model::operation_of(world, &e))
        // A suppressed thread is not posted: it cuts no thread, so it
        // pairs nothing (and its suppression moves the drill's stamp).
        .filter(|op| !op.suppressed && crate::setup::effective(world, op.setup.as_deref()) == here)
        .flat_map(|op| match model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) {
            Some(t) => {
                let low = super::kinds::bottom_of(&op.params).and_then(|h| super::resolve_height(world, op.setup.as_deref(), Some(&op.src), h));
                threads_of(&t, &op.params, low)
            }
            None => Vec::new(),
        })
        .collect();
    let mut allow: Option<f64> = Some(f64::INFINITY);
    let mut drawn: Vec<(Point2, Vec<ThreadWall>)> = Vec::with_capacity(holes.len());
    for h in holes {
        let mut walls: Vec<ThreadWall> = Vec::new();
        let on_axis: Vec<&Thread> = threads.iter().filter(|t| (t.xy.x - h.xy.x).hypot(t.xy.y - h.xy.y) <= PAIR_AXIS_TOL).collect();
        if on_axis.is_empty() {
            allow = None;
            continue;
        }
        for t in on_axis {
            // Under the drawn wall (the thread's minor diameter, or a
            // declared insert's nominal) the drill needs no grant and
            // gets none: its full verdict stands (a drill of another size
            // on the axis, or a pilot).
            match band(*t, d) {
                Ok(None) => allow = None,
                Ok(Some(v)) => {
                    allow = allow.map(|a| a.min(v));
                    walls.extend(t.walls());
                }
                Err(top) => {
                    let name = match t.insert {
                        Some(n) => format!("the STI hole of a {} x {} insert", (n * 100.0).round() / 100.0, t.pitch),
                        None => format!("M{} x {}", (t.major * 100.0).round() / 100.0, t.pitch),
                    };
                    let band = top.map_or_else(|| "none in ISO 965-1 for this pitch".to_owned(), |top| format!("Ø{:.3} to Ø{top:.3}", t.wall()));
                    return Some(TapPair::Over(format!(
                        "the {d:.3} mm drill at ({:.3}, {:.3}) is larger than the tap drill band of {name} \
                         ({band}, ISO 965-1 6H): it leaves too little thread, and is judged at its full diameter",
                        h.xy.x + 0.0,
                        h.xy.y + 0.0,
                    )));
                }
            }
        }
        drawn.push((h.xy, walls));
    }
    allow.filter(|a| a.is_finite() && *a > 0.0 && *a < d).map(|allow| TapPair::Band { allow, holes: drawn, copies: copies_of(world, op_name) })
}

/// Where the active pattern folder of `op_name` cuts it again: the shift of
/// each enabled copy that is not at the operation's own place.
fn copies_of(world: &World, op_name: &str) -> Vec<[f64; 3]> {
    crate::stock_sim::active_folder_of(world, op_name)
        .map(|(_, def)| crate::pattern_folder::enabled_offsets(&def).into_iter().map(|(_, s)| s).filter(|s| *s != [0.0; 3]).collect())
        .unwrap_or_default()
}

/// The lowest `moves` reach on the axis `xy`; `+inf` for none.
fn tip_on(moves: &[crate::cl::Move], xy: Point2) -> f64 {
    moves.iter().filter(|m| (m.to.x - xy.x).hypot(m.to.y - xy.y) <= PAIR_AXIS_TOL).map(|m| m.to.z).fold(f64::INFINITY, f64::min)
}

/// #9909: the bores the program verdict credits for a paired tap drill
/// `op` of radius `drill` and point slope `cot`: one for each hole and each
/// radius its thread's wall may be drawn at, down to the lowest tip that
/// `moves` reach on that axis. Empty for every other operation.
#[must_use]
pub(crate) fn tap_bores(world: &World, op_name: &str, op: &crate::schema::Operation, drill: f64, cot: f64, moves: &[crate::cl::Move]) -> Vec<TapBore> {
    let Some(TapPair::Band { allow, holes, .. }) = pair_of(world, op_name, &op.tool, &op.params, op.setup.as_deref()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (xy, walls) in holes {
        let tip = tip_on(moves, xy);
        out.extend(walls.iter().map(|&wall| TapBore { x: xy.x, y: xy.y, wall, drill, reach: drill - 0.5 * allow, cot, tip }));
    }
    out
}

/// The diameter allowance a pair grants, or `None` (full verdict).
#[must_use]
pub fn allowance(pair: Option<&TapPair>) -> Option<f64> {
    match pair {
        Some(TapPair::Band { allow, .. }) => Some(*allow),
        _ => None,
    }
}

/// `path` with the sentence of a [`TapPair::Over`] pair among its notes.
#[must_use]
pub(super) fn noted(mut path: crate::cl::Toolpath, pair: Option<&TapPair>) -> crate::cl::Toolpath {
    if let Some(TapPair::Over(why)) = pair
        && !path.notes.contains(why)
    {
        path.notes.push(why.clone());
    }
    path
}

/// #6125: the pair as an input of a Drill operation's stamp: `P` and the
/// allowance, or `O` and the sentence; nothing for a drill with no
/// thread on its axes, so its stamp does not move. Creating, editing,
/// suppressing or deleting the paired operation reads the drill Stale.
///
/// The salt (#9909, #10191): a program that the simulation cannot judge posts
/// on the saved verdict, so each one that an older, less strict rule gave is
/// asked again. Each value that [`on_path`] reads from the pair is here too:
/// the walls of each hole, and the copies of its pattern folder.
pub(super) fn stamp_into(h: &mut impl std::hash::Hasher, world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) {
    match pair_of(world, op_name, tool_name, params, setup) {
        Some(TapPair::Band { allow, holes, copies }) => {
            h.write_u8(b'P');
            h.write_u64(allow.to_bits());
            h.write(b"camcraft-tap-drill-leaning-wall-10191");
            for (xy, walls) in &holes {
                h.write_usize(walls.len());
                let values = [xy.x, xy.y].into_iter().chain(walls.iter().flat_map(|w| [w.r, w.fit, w.pitch, w.thread[0], w.thread[1], w.major]));
                values.for_each(|v| h.write_u64(v.to_bits()));
            }
            copies.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        }
        Some(TapPair::Over(why)) => {
            h.write_u8(b'O');
            h.write(why.as_bytes());
        }
        None => {}
    }
}

/// The allowance and `path` [`super::tap_core::acquit`] re-reads a paired
/// drill (`tool`, `params`) with, or `None` (full verdict). #9909: none
/// where one of `parts`, in the frame of `path`, draws a hole of the
/// operation at a wall that the drill cuts and that is not its thread's, or
/// (#10070) where the drill cuts a piece of metal that is not the own piece of
/// its thread, at the operation's own place or at a copy of its pattern
/// folder. `parts` is each body: a thread meets the metal of all of them.
#[must_use]
pub(super) fn on_path<'a>(
    pair: Option<&TapPair>,
    path: &'a crate::cl::Toolpath,
    (tool, params): (&Tool, &OpParams),
    parts: &[&[crate::geometry::Triangle]],
) -> Option<(f64, &'a crate::cl::Toolpath)> {
    let (Some(TapPair::Band { allow, holes, copies }), OpParams::Drill { .. }) = (pair, params) else { return None };
    let r = 0.5 * tool.diameter;
    // From the reduced drill, less what its own verdict lets pass.
    let ring = [r - 0.5 * allow, r].map(|r| r - crate::stock_sim::DEV_TOL);
    // The rise of the drill's point per mm of radius; 0 (a flat end) is stricter.
    let cot = crate::drilling::drill_point_length(tool).map_or(0.0, |l| l / r);
    let own = [[0.0; 3]];
    let other = holes.iter().any(|(xy, walls)| {
        let tip = tip_on(&path.moves, *xy);
        own.iter().chain(copies).any(|s| {
            let (at, tip) = ([xy.x + s[0], xy.y + s[1]], tip + s[2]);
            let walls: Vec<ThreadWall> = walls.iter().map(|w| w.raised(s[2])).collect();
            let drill = DrillCut { r, reach: ring[0], tip, cot, tol: crate::stock_sim::DEV_TOL };
            unthreaded_wall(parts, at, &walls, drill) || parts.iter().any(|f| other_wall(f, at, &walls, ring, tip))
        })
    });
    (!other).then_some((*allow, path))
}

#[cfg(test)]
#[path = "tap_pair_tests.rs"]
mod tests;
