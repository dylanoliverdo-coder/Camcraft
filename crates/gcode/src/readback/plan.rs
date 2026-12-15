//! The expected plan of one operation: its CL toolpath in the work frame, with tool, heights, pass depths, holes and the travel envelope.
//! Provenance: clean-room, from circle geometry and CamCraft's own CL contract (`crates/cl`); RS-274/NGC arc sense (NISTIR 6556).

use camcraft_cl::cl::{ArcMove, ArcPlane, CycleKind, Move, MoveKind, Toolpath};
use camcraft_cl::geo2d::Point2;
use camcraft_cl::geometry::Point3;

use super::flatten::{arc_extremes, to_arr, CHORD_TOL_MM};

/// Tolerance of the level tests, the pass-depth merge and the retract/clearance compare, mm.
/// Chaining is exact (`!=`): a gap of any size is `Unchained`.
const EPS: f64 = 1e-6;

/// work = (world - origin) * sign; each sign is 1.0 or -1.0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanFrame {
    pub origin: [f64; 3],
    pub sign: [f64; 3],
}

impl PlanFrame {
    pub const IDENTITY: Self = Self { origin: [0.0; 3], sign: [1.0; 3] };
}

/// What the caller states about one posted operation. Heights are world Z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpFacts<'a> {
    pub name: &'a str,
    pub tool_number: u32,
    /// Floor of travel that leads into the operation.
    pub clearance_z: f64,
    /// Floor of off-plan travel inside the operation. At or below `clearance_z`.
    pub retract_z: f64,
    /// 1 = G54 .. 6 = G59; None = not compared. A slot above 6 is never stated here:
    /// the caller reports such a unit as not checked.
    pub work_offset: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlanKind {
    Rapid,
    Cut,
    /// A cutting move of hole `usize` (index into `OpPlan::cycles`).
    HoleCut(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanMove {
    pub to: [f64; 3],
    pub arc: Option<ArcMove>,
    pub kind: PlanKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanCycle {
    pub kind: CycleKind,
    pub xy: [f64; 2],
    pub r_z: f64,
    pub bottom_z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpPlan {
    pub name: String,
    pub tool_number: u32,
    pub work_offset: Option<u8>,
    pub clearance_z: f64,
    pub retract_z: f64,
    /// Z of each level cutting pass and each hole bottom, highest first, no value twice.
    /// Used to name the planned depth in a message.
    pub pass_depths: Vec<f64>,
    pub cycles: Vec<PlanCycle>,
    pub envelope: Envelope,
    pub start: [f64; 3],
    pub moves: Vec<PlanMove>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExpectedPlan {
    pub ops: Vec<OpPlan>,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PlanError {
    #[error("{op}: the toolpath has no moves")]
    Empty { op: String },
    #[error("{op}: move {at} is not finite")]
    NonFinite { op: String, at: usize },
    #[error("{op}: move {at} does not start where move {} ended", .at.saturating_sub(1))]
    Unchained { op: String, at: usize },
    #[error("{op}: a height or the frame is not finite")]
    BadFacts { op: String },
    #[error("{op}: the frame turns the tool axis over")]
    FlippedToolAxis { op: String },
    #[error("{op}: {what} is not read back")]
    Unsupported { op: String, what: &'static str },
}

/// The expected plan of one operation, in the work frame (millimetres).
///
/// # Errors
/// An empty or non-finite or unchained path, bad facts, a frame that turns Z over,
/// or a path with a feature that read-back does not cover, gives a named error.
pub fn plan_op(path: &Toolpath, facts: &OpFacts<'_>, frame: &PlanFrame) -> Result<OpPlan, PlanError> {
    let op = || facts.name.to_string();
    if path.moves.is_empty() {
        return Err(PlanError::Empty { op: op() });
    }
    check_facts(facts, frame).map_err(|()| PlanError::BadFacts { op: op() })?;
    if frame.sign[2] < 0.0 {
        return Err(PlanError::FlippedToolAxis { op: op() });
    }
    if let Some(at) = path.moves.iter().position(|m| !m.is_finite()) {
        return Err(PlanError::NonFinite { op: op(), at });
    }
    if let Some(c) = path.cycles.iter().find(|c| !cycle_finite(c)) {
        return Err(PlanError::NonFinite { op: op(), at: c.first_move });
    }
    if let Some(at) = (1..path.moves.len()).find(|&i| path.moves[i].from != path.moves[i - 1].to) {
        return Err(PlanError::Unchained { op: op(), at });
    }
    let unsupported = |what| Err(PlanError::Unsupported { op: op(), what });
    if !path.is_prismatic() {
        return unsupported("a tilted or rotary move");
    }
    if !path.comps.is_empty() {
        return unsupported("control cutter compensation");
    }
    if !path.threads.is_empty() {
        return unsupported("a threading cycle");
    }
    if !path.probes.is_empty() {
        return unsupported("a probing touch");
    }
    if path.plasma.is_some() {
        return unsupported("a plasma cut");
    }
    if !cycles_agree(path) {
        return unsupported("a cycle that does not fit its moves");
    }
    mapped_finite(path, facts, frame).map_err(|at| match at {
        Some(at) => PlanError::NonFinite { op: op(), at },
        None => PlanError::BadFacts { op: op() },
    })?;
    Ok(build(path, facts, frame))
}

/// The frame can overflow a finite input to inf: check every mapped value.
/// `Err(Some(i))` names the move or cycle start, `Err(None)` a height.
fn mapped_finite(path: &Toolpath, facts: &OpFacts<'_>, frame: &PlanFrame) -> Result<(), Option<usize>> {
    let ok3 = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    for (i, raw) in path.moves.iter().enumerate() {
        let m = map_move(raw, frame);
        let arc_ok = m.arc.is_none_or(|a| a.center.x.is_finite() && a.center.y.is_finite());
        if !(ok3(m.from) && ok3(m.to) && arc_ok) {
            return Err(Some(i));
        }
    }
    for c in &path.cycles {
        let lo = map_point(Point3::new(c.xy.x, c.xy.y, c.r_z), frame);
        let bottom = map_point(Point3::new(c.xy.x, c.xy.y, c.bottom_z), frame);
        if !(ok3(lo) && ok3(bottom)) {
            return Err(Some(c.first_move));
        }
    }
    let z = |v: f64| (v - frame.origin[2]) * frame.sign[2];
    if z(facts.clearance_z).is_finite() && z(facts.retract_z).is_finite() {
        Ok(())
    } else {
        Err(None)
    }
}

fn check_facts(facts: &OpFacts<'_>, f: &PlanFrame) -> Result<(), ()> {
    let finite = facts.clearance_z.is_finite()
        && facts.retract_z.is_finite()
        && f.origin.iter().all(|v| v.is_finite())
        && f.sign.iter().all(|s| *s == 1.0 || *s == -1.0);
    let offset_ok = facts.work_offset.is_none_or(|w| (1..=6).contains(&w));
    if finite && offset_ok && facts.retract_z <= facts.clearance_z + EPS {
        Ok(())
    } else {
        Err(())
    }
}

fn cycle_finite(c: &camcraft_cl::cl::Cycle) -> bool {
    [c.xy.x, c.xy.y, c.r_z, c.bottom_z].iter().all(|v| v.is_finite())
}

/// The cycles are in strict move order (one hole for each first move) and each starts inside the chain.
fn cycles_agree(path: &Toolpath) -> bool {
    let n = path.moves.len();
    path.cycles.iter().all(|c| c.first_move < n) && path.cycles.windows(2).all(|w| w[0].first_move < w[1].first_move)
}

/// One world point in the work frame.
fn map_point(p: Point3, f: &PlanFrame) -> Point3 {
    Point3::new(
        (p.x - f.origin[0]) * f.sign[0],
        (p.y - f.origin[1]) * f.sign[1],
        (p.z - f.origin[2]) * f.sign[2],
    )
}

/// One move in the work frame. An arc's centre maps with the two axes of its plane,
/// and its sense reverses when exactly one of them is negated (RS-274 view-from-+normal rule).
fn map_move(m: &Move, f: &PlanFrame) -> Move {
    let mut out = *m;
    out.from = map_point(m.from, f);
    out.to = map_point(m.to, f);
    if let Some(a) = m.arc {
        let (u, v) = match a.plane {
            ArcPlane::Xy => (0, 1),
            ArcPlane::Xz => (0, 2),
            ArcPlane::Yz => (1, 2),
        };
        out.arc = Some(ArcMove {
            center: Point2::new((a.center.x - f.origin[u]) * f.sign[u], (a.center.y - f.origin[v]) * f.sign[v]),
            ccw: if f.sign[u] * f.sign[v] < 0.0 { !a.ccw } else { a.ccw },
            plane: a.plane,
        });
    }
    out
}

fn build(path: &Toolpath, facts: &OpFacts<'_>, frame: &PlanFrame) -> OpPlan {
    let cycles: Vec<PlanCycle> = path
        .cycles
        .iter()
        .map(|c| {
            let lo = map_point(Point3::new(c.xy.x, c.xy.y, c.r_z), frame);
            let bottom = map_point(Point3::new(c.xy.x, c.xy.y, c.bottom_z), frame);
            PlanCycle { kind: c.kind, xy: [lo.x, lo.y], r_z: lo.z, bottom_z: bottom.z }
        })
        .collect();
    let start = path.moves.first().map_or([0.0; 3], |m| to_arr(map_point(m.from, frame)));
    let mut env = Envelope { min: start, max: start };
    let mut moves = Vec::with_capacity(path.moves.len());
    let mut depths: Vec<f64> = cycles.iter().map(|c| c.bottom_z).collect();
    let mut hole = None;
    for (i, raw) in path.moves.iter().enumerate() {
        while let Some(next) = path.cycles.get(hole.map_or(0, |k: usize| k + 1)) {
            if next.first_move > i {
                break;
            }
            hole = Some(hole.map_or(0, |k| k + 1));
        }
        let m = map_move(raw, frame);
        let kind = match (raw.kind, hole) {
            (MoveKind::Rapid, _) => PlanKind::Rapid,
            (_, Some(k)) => PlanKind::HoleCut(k),
            (_, None) => PlanKind::Cut,
        };
        // A vertical arc moves in Z whatever its end points say: only a flat move is a level pass.
        let flat_plane = m.arc.is_none_or(|a| a.plane == ArcPlane::Xy);
        let level = flat_plane && (m.to.z - m.from.z).abs() <= EPS;
        let travels = m.arc.is_some() || (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > EPS;
        if kind != PlanKind::Rapid && level && travels {
            depths.push(m.to.z);
        }
        grow(&mut env, to_arr(m.to));
        if m.arc.is_some() {
            for (_, b) in m.segments3(CHORD_TOL_MM) {
                grow(&mut env, to_arr(b));
            }
            for p in arc_extremes(&m) {
                grow(&mut env, p);
            }
        }
        moves.push(PlanMove { to: to_arr(m.to), arc: m.arc, kind });
    }
    depths.sort_by(|a, b| b.total_cmp(a));
    depths.dedup_by(|b, a| (*a - *b).abs() <= EPS);
    OpPlan {
        name: facts.name.to_string(),
        tool_number: facts.tool_number,
        work_offset: facts.work_offset,
        clearance_z: (facts.clearance_z - frame.origin[2]) * frame.sign[2],
        retract_z: (facts.retract_z - frame.origin[2]) * frame.sign[2],
        pass_depths: depths,
        cycles,
        envelope: env,
        start,
        moves,
    }
}

fn grow(env: &mut Envelope, p: [f64; 3]) {
    for (a, v) in p.iter().enumerate() {
        env.min[a] = env.min[a].min(*v);
        env.max[a] = env.max[a].max(*v);
    }
}
