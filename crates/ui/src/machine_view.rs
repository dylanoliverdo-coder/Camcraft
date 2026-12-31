//! The Browser's "Show machine" box (#6868): the generated model of the
//! mounted 3-axis mill (`camcraft_app::machine::model_view`: a block for
//! the table and for each slide, a cylinder for the spindle), drawn as
//! outlines around the part. A guide for the set-up; it judges nothing.
//!
//! The placement is a stated rule, because the program does not know
//! the work offset in machine coordinates (#3127):
//! - the table top is at the viewport floor (`crate::floor`, #2172);
//! - with no playback the spindle nose stands over the setup work
//!   origin, at the top of the Z travel above the table top;
//! - while the transport is up the nose is on the playback marker's
//!   tool axis, at the top of the tool that is drawn there.
//!
//! The axis values that put the nose there pose the model
//! (`MachineModel::pose`): a part that moves the tool goes with the
//! value, a part that moves the table goes against it. The viewport is
//! fixed to the part, so the whole picture is then shifted to keep the
//! nose on the marker and the table top on the floor: the part that
//! carries the work stands still and the rest of the machine moves
//! about it. The picture stays upright, as the envelope box does.
//!
//! Display only: view state, never a command, never saved; no check
//! and no posted line reads it. The model and the lines are kept by
//! their inputs (the frame-cost rule, #2238): the mount, and the place.
//! Provenance: our own view-state design (issue #6868); no vendor
//! machine model consulted.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::machine::model_view::{self, Body, BodyKind, MillModel, Problem};
use camcraft_app::machine::{self, Machine};

use crate::interact::push_line;
use crate::state::State;

/// Outline colour: a steel grey that stays behind the toolpaths.
pub(crate) const MACHINE_RGB: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.machine;
/// The label of the checkbox.
pub(crate) const LABEL: &str = "Machine";
/// The tooltip with no machine mounted.
pub(crate) const TIP_NO_MACHINE: &str = "Mount a machine on the active setup to show the machine.";
/// The tooltip of the enabled box.
pub(crate) const TIP: &str = "Outline of a generated model of the mounted machine: a block for the table and for each slide, a cylinder for the spindle, sized from the travels and the spindle size that the machine file states. The sizes are loose, and the place against the part is not judged. The table top stands on the floor (the grid). The spindle nose stands over the setup work origin at the top of the Z travel, and follows the tool during playback; the part stands still and the machine moves about it. This display changes no check.";
/// Two facets whose normals differ by less than this (cosine) are one
/// round face: the edge between them is not a corner.
const CORNER_COS: f64 = 0.866;
/// Corner points closer than this (mm) are one point.
const WELD: f64 = 1e-6;

/// One line of an outline: its two ends, mm.
type Segment = [[f64; 3]; 2];

/// One body of the model as outline segments, at each joint zero.
struct Outline {
    part_id: String,
    kind: BodyKind,
    work_side: bool,
    segments: Vec<Segment>,
}

/// The model of one mount with its outlines.
struct Built {
    mill: MillModel,
    outlines: Vec<Outline>,
}

/// One drawn body: where its outline stands in the viewport.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
    pub part_id: String,
    pub kind: BodyKind,
    /// The body is on the work side (the table and the parts that move it).
    pub work_side: bool,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

type Mount = (String, Option<Machine>);
/// The bits of the spindle nose, the work origin (X, Y) and the floor.
type Place = [u64; 6];

#[derive(Default)]
struct Inner {
    mount: Option<Mount>,
    built: Option<Arc<Result<Built, Problem>>>,
    builds: u64,
    place: Option<Place>,
    drawn: Arc<(Vec<[f32; 6]>, Vec<Placed>)>,
    draws: u64,
}

/// The kept model and lines of the machine picture, held on `State`'s
/// frame cache. The key of the model is the mount (the path and the
/// machine value); the key of the lines is the model and the place.
#[derive(Default)]
pub(crate) struct ModelCache {
    inner: Mutex<Inner>,
}

impl ModelCache {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// How many times a model was generated, and how many times its
    /// lines were made.
    #[cfg(test)]
    pub(crate) fn counts(&self) -> (u64, u64) {
        let c = self.lock();
        (c.builds, c.draws)
    }

    fn built(&self, state: &State) -> Arc<Result<Built, Problem>> {
        let mount = machine::of(&state.world);
        let mut c = self.lock();
        if let (Some(kept), true) = (&c.built, c.mount.as_ref() == Some(&mount)) {
            return Arc::clone(kept);
        }
        let built = Arc::new(model_view::of_mount(&mount.0, mount.1.as_ref()).map(build));
        c.builds += 1;
        c.mount = Some(mount);
        c.place = None;
        c.built = Some(Arc::clone(&built));
        built
    }

    fn drawn(&self, state: &State) -> Arc<(Vec<[f32; 6]>, Vec<Placed>)> {
        let built = self.built(state);
        let Ok(b) = built.as_ref() else { return Arc::default() };
        let (nose, origin, floor) = place(state, &b.mill);
        let key = [nose[0], nose[1], nose[2], origin[0], origin[1], floor].map(f64::to_bits);
        let mut c = self.lock();
        if c.place != Some(key) {
            c.drawn = Arc::new(draw(b, nose, origin, floor).unwrap_or_default());
            c.place = Some(key);
            c.draws += 1;
        }
        Arc::clone(&c.drawn)
    }
}

/// Why the box cannot show a machine right now, `None` when it can.
#[must_use]
pub(crate) fn problem(state: &State) -> Option<Problem> {
    state.frame_cache.machine.built(state).as_ref().as_ref().err().cloned()
}

/// Is the box enabled, and its tooltip: [`TIP`], or the named reason.
#[must_use]
pub(crate) fn switch(state: &State) -> (bool, String) {
    match problem(state) {
        None => (true, TIP.to_owned()),
        Some(Problem::NoMachine) => (false, TIP_NO_MACHINE.to_owned()),
        Some(Problem::NotThreeAxisMill(what)) => (false, format!("Show machine draws {}: {what}.", model_view::ONLY_THREE_AXIS)),
        Some(Problem::Refused(why)) => (false, format!("The machine model cannot be built: {why}.")),
    }
}

/// The overlay segments of the machine picture; empty when the box is
/// off or the machine has no picture.
#[must_use]
pub(crate) fn overlay_lines(state: &State) -> Vec<[f32; 6]> {
    if !state.show_machine {
        return Vec::new();
    }
    state.frame_cache.machine.drawn(state).0.clone()
}

/// The drawn bodies and their places; empty like [`overlay_lines`].
#[cfg(test)]
#[must_use]
pub(crate) fn placed(state: &State) -> Vec<Placed> {
    if !state.show_machine {
        return Vec::new();
    }
    state.frame_cache.machine.drawn(state).1.clone()
}

/// The playback marker's tip and tool axis and the operation there,
/// while the transport is up on this document's timeline.
fn playhead(state: &State) -> Option<([f64; 3], [f64; 3], Option<String>)> {
    let sim = state.sim?;
    let (version, sc) = state.sim_script_cache.as_ref()?;
    if *version != state.doc_version || sc.is_empty() {
        return None;
    }
    let (tip, axis) = crate::egui_app::shell::sim_marker_pose(sc, sim.t)?;
    Some((tip, axis, sc.at(sim.t).op.and_then(|i| sc.ops.get(i)).cloned()))
}

/// The world place of the spindle nose, the work origin and the floor.
fn place(state: &State, mill: &MillModel) -> ([f64; 3], [f64; 3], f64) {
    let active = camcraft_app::setup::active(&state.world);
    let (_, origin) = camcraft_app::posting::wcs_context(&state.world, active.as_deref());
    let floor = crate::floor::floor_z(state);
    let nose = match playhead(state) {
        Some((tip, axis, op)) => {
            // The nose is at the top of the tool that the playback draws.
            let top = op
                .and_then(|op| camcraft_app::sim_tool_body::for_operation(&state.world, &op).ok().flatten())
                .map_or(0.0, |outline| outline.top());
            [tip[0] + top * axis[0], tip[1] + top * axis[1], tip[2] + top * axis[2]]
        }
        None => [origin[0], origin[1], floor + mill.z_span],
    };
    (nose, origin, floor)
}

/// The lines and the placed bodies with the nose at world `nose`.
fn draw(b: &Built, nose: [f64; 3], origin: [f64; 3], floor: f64) -> Option<(Vec<[f32; 6]>, Vec<Placed>)> {
    // The tool point from the table top: what the axes are posed by.
    let at = [nose[0] - origin[0], nose[1] - origin[1], nose[2] - floor];
    let posed = b.mill.pose(at).map_err(|why| tracing::warn!("machine picture: {why}")).ok()?;
    let corner = |body: &Body| body.triangles.first().map(|t| [t.a.x, t.a.y, t.a.z]);
    // Each joint is linear: a posed body is its zero body moved.
    let moved: Vec<[f64; 3]> = b
        .mill
        .model
        .bodies
        .iter()
        .zip(&posed)
        .map(|(zero, now)| match (corner(zero), corner(now)) {
            (Some(p), Some(q)) => [q[0] - p[0], q[1] - p[1], q[2] - p[2]],
            _ => [0.0; 3],
        })
        .collect();
    let of_body = |o: &Outline| b.mill.model.bodies.iter().position(|body| body.part_id == o.part_id && body.kind == o.kind);
    let shift_of = |o: &Outline| of_body(o).and_then(|i| moved.get(i).copied()).unwrap_or([0.0; 3]);
    let span = |o: &Outline, d: [f64; 3]| {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for p in o.segments.iter().flatten() {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k] + d[k]);
                hi[k] = hi[k].max(p[k] + d[k]);
            }
        }
        (lo, hi)
    };
    // The model's nose is the origin of the spindle body's frame.
    let spindle = b.outlines.iter().find(|o| o.kind == BodyKind::Spindle).map(shift_of)?;
    let table_top = b.outlines.iter().filter(|o| o.work_side).map(|o| span(o, shift_of(o)).1[2]).fold(f64::NEG_INFINITY, f64::max);
    if !table_top.is_finite() {
        return None;
    }
    let view = [nose[0] - spindle[0], nose[1] - spindle[1], floor - table_top];
    let mut lines = Vec::new();
    let mut placed = Vec::with_capacity(b.outlines.len());
    for o in &b.outlines {
        let s = shift_of(o);
        let d = [s[0] + view[0], s[1] + view[1], s[2] + view[2]];
        for [p, q] in &o.segments {
            let at = |p: &[f64; 3]| Point3::new(p[0] + d[0], p[1] + d[1], p[2] + d[2]);
            push_line(&mut lines, at(p), at(q), MACHINE_RGB);
        }
        let (min, max) = span(o, d);
        placed.push(Placed { part_id: o.part_id.clone(), kind: o.kind, work_side: o.work_side, min, max });
    }
    Some((lines, placed))
}

fn build(mill: MillModel) -> Built {
    // The tool envelope is the room of the largest tool, not steel: the
    // playback draws the tool that is there.
    let outlines = mill
        .model
        .bodies
        .iter()
        .filter(|b| b.kind != BodyKind::ToolEnvelope)
        .map(|b| Outline {
            part_id: b.part_id.clone(),
            kind: b.kind,
            work_side: !mill.head_side.get(b.part).copied().unwrap_or(false),
            segments: outline(&b.triangles, b.kind == BodyKind::Spindle),
        })
        .collect();
    Built { mill, outlines }
}

/// The outline of a closed body: each edge at a corner, one time. A
/// `round` body (a cylinder) also gets four lines along its round face.
fn outline(triangles: &[Triangle], round: bool) -> Vec<Segment> {
    type Key = [i64; 3];
    /// The two ends of an edge and the normal of each facet on it.
    type Edge = (Segment, Vec<[f64; 3]>);
    let key = |p: Point3| -> Key { [p.x, p.y, p.z].map(|v| (v / WELD).round() as i64) };
    let mut edges: BTreeMap<(Key, Key), Edge> = BTreeMap::new();
    for t in triangles {
        let (u, v) = ([t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z], [t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !(len.is_finite() && len > 0.0) {
            continue;
        }
        let n = n.map(|c| c / len);
        for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (a, b) = (key(p), key(q));
            let ends = if a <= b { (a, b) } else { (b, a) };
            edges.entry(ends).or_insert_with(|| ([[p.x, p.y, p.z], [q.x, q.y, q.z]], Vec::new())).1.push(n);
        }
    }
    let mut out = Vec::new();
    // The lines along a round face: its edges that are no corner.
    let mut soft: Vec<Segment> = Vec::new();
    for (ends, normals) in edges.values() {
        let cos = match normals.as_slice() {
            [m, n] => m[0] * n[0] + m[1] * n[1] + m[2] * n[2],
            _ => -1.0,
        };
        if cos < CORNER_COS {
            out.push(*ends);
        } else if round && cos < 1.0 - 1e-9 {
            soft.push(*ends);
        }
    }
    // The four of them farthest out along X and Y (the quarter lines).
    let mid = |s: &Segment, k: usize| s[0][k] + s[1][k];
    for (k, sign) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0)] {
        let far = soft.iter().copied().reduce(|best, s| if sign * mid(&s, k) > sign * mid(&best, k) { s } else { best });
        out.extend(far);
    }
    out
}
