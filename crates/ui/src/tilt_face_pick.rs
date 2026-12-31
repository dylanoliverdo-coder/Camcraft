//! The Tilted plane (3+2) group's "Pick a face" (#6918): while armed, a
//! viewport click on one flat face of a part writes Tool axis A and Tool
//! axis B into the page draft (`op_ui.params`), so the tool stands square
//! to the face (`camcraft_app::pick::tilt_from_face`, read in the
//! operation's setup frame). The Plane origin is not touched. The fields
//! stay editable, and Apply rides `EditOperationParams`: the pick and the
//! Apply are one undo step. A refused click names the reason and leaves
//! the draft as it was.
//!
//! The draft is view state for the operation that is open on the page. A
//! taken face is previewed in the viewport from the draft's own tilt (a
//! hand edit of the fields moves the preview): the plane as a square
//! about the Plane origin, the tool direction as an arrow from it, and a
//! second arrow from the picked face.
//!
//! Provenance: our own UI over plain 3+2 practice; the preview is plain
//! viewport projection. No vendor material consulted.

use camcraft_app::geometry::Point3;
use camcraft_app::operation::GeoSel;
use camcraft_app::pick::FaceTilt;
use camcraft_app::{model, setup_align};

use crate::interact::project_uv;
use crate::state::{GeoPick, State};

/// The preview's smallest half-size (mm), for a very small part.
const MIN_HALF: f64 = 5.0;

/// The face taken for the open operation.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    /// The face's plain name, e.g. "Face 3 of 'part'".
    pub label: String,
    pub tilt: FaceTilt,
}

/// The pick's view state. Never a command: the letters it writes are
/// draft edits until Apply.
#[derive(Clone, Debug, PartialEq)]
pub struct TiltFaceDraft {
    /// The operation (`op_ui.name`) the draft belongs to.
    pub op: String,
    /// Viewport clicks land here.
    pub picking: bool,
    /// The last face taken.
    pub taken: Option<Taken>,
    /// Why the last click was not taken; the draft's letters stay.
    pub refusal: Option<String>,
    /// The preview's half-size (mm), from the part's bounds.
    half: f64,
}

/// The draft, while its operation is the one open on the page.
#[must_use]
pub fn live(state: &State) -> Option<&TiltFaceDraft> {
    state.tilt_face.as_ref().filter(|d| d.op == state.op_ui.name)
}

/// Is the Tilted plane group collecting a face?
#[must_use]
pub fn collecting(state: &State) -> bool {
    live(state).is_some_and(|d| d.picking)
}

/// Start (or resume) collecting a face for the open operation: Face
/// mode, so a click anywhere on a face takes the face.
pub fn arm(state: &mut State) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::TiltFace);
    let op = state.op_ui.name.clone();
    match state.tilt_face.as_mut().filter(|d| d.op == op) {
        Some(d) => d.picking = true,
        None => state.tilt_face = Some(TiltFaceDraft { op, picking: true, taken: None, refusal: None, half: MIN_HALF }),
    }
    state.geo_pick = GeoPick::Face;
    *state.status = "Tilted plane: click one flat face - the tool will stand square to it".to_owned();
}

/// Stop collecting; the taken face and its preview stay.
pub fn stop(state: &mut State) {
    if let Some(d) = state.tilt_face.as_mut() {
        d.picking = false;
    }
}

/// Drop the draft and its preview (another collector starts).
pub fn disarm(state: &mut State) {
    state.tilt_face = None;
}

/// The declared setup of the open operation (`None`: the first setup).
fn op_setup(state: &State) -> Option<String> {
    model::find_by_name(&state.world, &state.op_ui.name)
        .and_then(|e| model::operation_of(&state.world, &e))
        .and_then(|o| o.setup)
}

/// One viewport pick into the draft. A flat face of a part writes A and
/// B into the draft's tilt and ends the collecting; anything else is
/// refused by name and the draft's letters stay as they were.
pub fn take(state: &mut State, pick: GeoSel) {
    if !collecting(state) {
        return;
    }
    let setup = op_setup(state);
    let what = camcraft_app::pick::geo_label(&state.world, &pick);
    let solved = if state.op_ui.params.tilt().is_none() {
        Err("the Tilted plane (3+2) is off - turn it on first".to_owned())
    } else {
        camcraft_app::pick::tilt_from_face(&state.world, setup.as_deref(), std::slice::from_ref(&pick))
            .map_err(|e| crate::pick_words::plain(&e))
    };
    let half = half_size(state, &pick.entity, setup.as_deref());
    let Some(draft) = state.tilt_face.as_mut() else { return };
    match solved {
        Ok(t) => {
            if let Some(Some(slot)) = state.op_ui.params.tilt_slot() {
                slot.a_deg = t.a_deg;
                slot.b_deg = t.b_deg;
            }
            draft.taken = Some(Taken { label: what.clone(), tilt: t });
            draft.refusal = None;
            draft.picking = false;
            draft.half = half;
            *state.status = format!(
                "Tilted plane: {what} - Tool axis A {:.4}\u{b0}, B {:.4}\u{b0}; Plane origin unchanged. Apply to keep it (one undo step)",
                t.a_deg, t.b_deg
            );
        }
        Err(why) => {
            draft.refusal = Some(why.clone());
            *state.status = format!("Tilted plane: {why}");
        }
    }
}

/// A third of the part's bounds diagonal, at least [`MIN_HALF`].
fn half_size(state: &State, entity: &str, setup: Option<&str>) -> f64 {
    let b = model::find_by_name(&state.world, entity).and_then(|e| setup_align::entity_aabb_in(&state.world, &e, setup));
    let d = b.map_or(0.0, |b| {
        let (x, y, z) = (b.max.x - b.min.x, b.max.y - b.min.y, b.max.z - b.min.z);
        (x * x + y * y + z * z).sqrt()
    });
    if d.is_finite() { (d / 3.0).max(MIN_HALF) } else { MIN_HALF }
}

/// The page's lines under the button: the face taken, its letters, the
/// face's height from the Plane origin, and the last refusal.
#[must_use]
pub fn report(state: &State) -> Vec<String> {
    let Some(d) = live(state) else { return Vec::new() };
    let mut out = Vec::new();
    if let Some(t) = &d.taken {
        out.push(format!(
            "Picked: {} \u{b7} A {:.4}\u{b0}, B {:.4}\u{b0}",
            crate::pick_words::plain(&t.label),
            t.tilt.a_deg,
            t.tilt.b_deg
        ));
        if let Some(origin) = state.op_ui.params.tilt().map(|t| t.origin) {
            let h = t.tilt.height_above(origin);
            if h.is_finite() {
                out.push(format!("The face is {h:.3} mm from the Plane origin along the tool axis. The pick does not move the origin."));
            }
        }
    }
    if let Some(why) = &d.refusal {
        out.push(format!("Not taken: {why}"));
    }
    out
}

/// Screen-space segments (viewport uv) of the preview: nothing until a
/// face is taken for the open operation. Drawn from the draft's tilt, so
/// the preview follows a hand edit of the fields.
pub(crate) fn segments(state: &State, aspect: f64) -> Vec<([f32; 2], [f32; 2])> {
    let mut out = Vec::new();
    let Some((d, taken)) = live(state).and_then(|d| d.taken.as_ref().map(|t| (d, t))) else { return out };
    let Some(f) = state.op_ui.params.tilt().and_then(|t| t.frame()) else { return out };
    let mvp = state.cam.mvp(aspect);
    let at = |o: [f64; 3], u: f64, v: f64, w: f64| {
        let p = Point3::new(
            o[0] + d.half * (u * f.u[0] + v * f.v[0] + w * f.axis[0]),
            o[1] + d.half * (u * f.u[1] + v * f.v[1] + w * f.axis[1]),
            o[2] + d.half * (u * f.u[2] + v * f.v[2] + w * f.axis[2]),
        );
        [p.x, p.y, p.z]
    };
    let origin = [f.origin.x, f.origin.y, f.origin.z];
    let mut seg = |a: [f64; 3], b: [f64; 3]| {
        if let (Some(a), Some(b)) = (project_uv(&mvp, a), project_uv(&mvp, b)) {
            out.push((a, b));
        }
    };
    // The plane: a square about the origin.
    let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for i in 0..4 {
        let (p, q) = (c[i], c[(i + 1) % 4]);
        seg(at(origin, p.0, p.1, 0.0), at(origin, q.0, q.1, 0.0));
    }
    // The tool direction: an arrow from the origin and one from the face.
    for o in [origin, taken.tilt.anchor] {
        let tip = at(o, 0.0, 0.0, 1.0);
        seg(o, tip);
        seg(tip, at(o, 0.15, 0.0, 0.8));
        seg(tip, at(o, -0.15, 0.0, 0.8));
    }
    out
}
