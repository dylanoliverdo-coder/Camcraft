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

use flecs_ecs::prelude::World;

use camcraft_tools::thread_mill as form;
use camcraft_tools::thread_table::td1_6h;

use crate::drilling::CycleChoice;
use crate::geo2d::Point2;
use crate::model;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind};

/// How far a drilled hole's axis may stand from a thread's axis and
/// still be the same hole, mm. Recognised holes share one lattice point;
/// this only absorbs float noise in typed coordinates.
pub const PAIR_AXIS_TOL: f64 = 0.01;

/// One internal thread an operation cuts: its axis, nominal (major)
/// diameter and pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Thread {
    xy: Point2,
    major: f64,
    pitch: f64,
}

impl Thread {
    /// ISO 724 basic minor diameter D1.
    fn minor(self) -> f64 {
        self.major - 2.0 * crate::machining2d::THREAD_DEPTH_PER_PITCH * self.pitch
    }
}

/// What the threads on a Drill op's axes make of it.
#[derive(Clone, Debug, PartialEq)]
pub enum TapPair {
    /// Every hole is threaded and the drill lies in each band: the drill
    /// is judged at its diameter less `allow` on the diameter (the least
    /// TD1 over its threads).
    Band { allow: f64 },
    /// A hole is threaded and the drill is larger than its band: the
    /// full verdict stands, and this sentence names why.
    Over(String),
}

/// Whether `params` with `tool` taps (a Tap-kind tool in a tapping cycle).
fn taps(tool: &Tool, params: &OpParams) -> bool {
    tool.kind == ToolKind::Tap
        && matches!(params, OpParams::Drill { cross, cycle: CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::Auto, .. } if cross.is_empty())
}

/// The internal threads `params` with `tool` cuts. Empty for anything
/// that is not a tap or an internal thread mill, or whose pitch does not
/// resolve. A Thread op's hole is its modelled minor wall: its nominal is
/// that wall plus twice the thread depth.
fn threads_of(tool: &Tool, params: &OpParams) -> Vec<Thread> {
    if params.tilt().is_some() {
        return Vec::new();
    }
    match params {
        OpParams::Drill { holes, .. } if taps(tool, params) => {
            holes.iter().map(|h| Thread { xy: h.xy, major: tool.diameter, pitch: tool.pitch }).collect()
        }
        OpParams::Thread { holes, pitch, external: false, .. } if form::is_thread_mill(tool.kind) => match form::resolve_pitch(tool, *pitch) {
            Ok(p) => holes
                .iter()
                .map(|h| Thread { xy: h.xy, major: 2.0 * (h.radius + crate::machining2d::THREAD_DEPTH_PER_PITCH * p), pitch: p })
                .collect(),
            Err(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn setup_threads(world: &World, op_name: &str, setup: Option<&str>) -> Vec<Thread> {
    let here = crate::setup::effective(world, setup);
    crate::setup::operation_order(world)
        .into_iter()
        .filter(|(name, _)| name != op_name)
        .filter_map(|(_, e)| model::operation_of(world, &e))
        // A suppressed thread is not posted: it cuts no thread, so it
        // pairs nothing (and its suppression moves the drill's stamp).
        .filter(|op| !op.suppressed && crate::setup::effective(world, op.setup.as_deref()) == here)
        .flat_map(|op| match model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) {
            Some(t) => threads_of(&t, &op.params),
            None => Vec::new(),
        })
        .collect()
}

/// A stock verdict can only apply the basic-minor modelling convention to
/// a wall at D1. An explicitly sized pilot keeps its own diameter, even
/// when a larger drill would still meet the generic thread class.
pub(crate) fn basic_minor_walls(
    world: &World,
    name: &str,
    setup: Option<&str>,
    holes: &[crate::drilling::Hole],
    model: &[crate::drilling::Hole],
) -> bool {
    let threads = setup_threads(world, name, setup);
    holes.iter().all(|h| {
        let same = |p: Point2| (p.x - h.xy.x).hypot(p.y - h.xy.y) <= 1e-6;
        let mut walls = model.iter().filter(|m| same(m.xy));
        let Some(wall) = walls.next() else { return false };
        if walls.next().is_some() || wall.stepped || !wall.through && h.floor_z < wall.floor_z - 1e-6 {
            return false;
        }
        let mut on_axis = threads.iter().filter(|t| same(t.xy)).peekable();
        // D1 is tabulated to three places in mm.
        on_axis.peek().is_some() && on_axis.all(|t| (t.minor() - 2. * wall.radius).abs() <= 0.000501)
    })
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
    let threads = setup_threads(world, op_name, setup);
    let mut allow: Option<f64> = Some(f64::INFINITY);
    for h in holes {
        let on_axis: Vec<&Thread> = threads.iter().filter(|t| (t.xy.x - h.xy.x).hypot(t.xy.y - h.xy.y) <= PAIR_AXIS_TOL).collect();
        if on_axis.is_empty() {
            allow = None;
            continue;
        }
        for t in on_axis {
            // Under the thread's minor diameter the drill needs no grant
            // and gets none: its full verdict stands (a drill of another
            // size on the axis, or a pilot).
            if d < t.minor() - 1e-9 || !d.is_finite() {
                allow = None;
                continue;
            }
            let td1 = td1_6h(t.pitch).filter(|v| v.is_finite());
            let top = td1.map(|v| t.minor() + v);
            match (td1, top) {
                (Some(v), Some(top)) if d <= top + 1e-9 => allow = allow.map(|a| a.min(v)),
                _ => {
                    let nominal = (t.major * 100.0).round() / 100.0;
                    let band = top.map_or_else(|| "none in ISO 965-1 for this pitch".to_owned(), |top| format!("Ø{:.3} to Ø{top:.3}", t.minor()));
                    return Some(TapPair::Over(format!(
                        "the {d:.3} mm drill at ({:.3}, {:.3}) is larger than the tap drill band of M{nominal} x {} \
                         ({band}, ISO 965-1 6H): it leaves too little thread, and is judged at its full diameter",
                        h.xy.x + 0.0,
                        h.xy.y + 0.0,
                        t.pitch
                    )));
                }
            }
        }
    }
    allow.filter(|a| a.is_finite() && *a > 0.0 && *a < d).map(|allow| TapPair::Band { allow })
}

/// The diameter allowance [`pair_of`] grants, or `None` (full verdict).
#[must_use]
pub fn paired_allowance(world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) -> Option<f64> {
    allowance(pair_of(world, op_name, tool_name, params, setup).as_ref())
}

/// The diameter allowance a pair grants, or `None` (full verdict).
#[must_use]
pub fn allowance(pair: Option<&TapPair>) -> Option<f64> {
    match pair {
        Some(TapPair::Band { allow }) => Some(*allow),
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
pub(super) fn stamp_into(h: &mut impl std::hash::Hasher, world: &World, op_name: &str, tool_name: &str, params: &OpParams, setup: Option<&str>) {
    match pair_of(world, op_name, tool_name, params, setup) {
        Some(TapPair::Band { allow }) => {
            h.write_u8(b'P');
            h.write_u64(allow.to_bits());
        }
        Some(TapPair::Over(why)) => {
            h.write_u8(b'O');
            h.write(why.as_bytes());
        }
        None => {}
    }
}

/// The allowance and `path` [`super::tap_core::acquit`] re-reads a paired
/// drill with, or `None` (full verdict).
#[must_use]
pub(super) fn on_path<'a>(pair: Option<&TapPair>, path: &'a crate::cl::Toolpath) -> Option<(f64, &'a crate::cl::Toolpath)> {
    allowance(pair).map(|a| (a, path))
}
