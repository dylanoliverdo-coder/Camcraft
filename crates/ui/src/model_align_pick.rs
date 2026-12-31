//! The Model page's "Align to Z plane" draft (#4565): one flat face of
//! the model on the page, a face direction, the "place at Z = 0" choice,
//! and the solved pose shown as a viewport preview before Apply.
//! Ephemeral view state like the lay-on-a-plane draft (`crate::plane_pick`):
//! nothing here writes the world. Apply queues
//! `CommandKind::AlignModelToZ`, the undoable `AlignModelToZPlane`.
//!
//! The draft is live only while its model is on the Model page. While it
//! collects, a viewport Face click lands here and the model is drawn
//! where the document holds it, so the click hits what the eye sees. A
//! valid face ends the collecting and the preview takes over.
//!
//! Provenance: our own UI over plain datum-face practice; no vendor
//! material consulted.

use std::cell::{Cell, RefCell};

use camcraft_app::operation::GeoSel;
use camcraft_app::pick::{FaceDir, ModelLay, ModelZAlign};
use camcraft_app::schema::Location;
use camcraft_app::{model, setup, setup_align};

use crate::state::{GeoPick, State, UiTarget};

/// What a solve read: any change here makes the cached solve stale.
#[derive(Clone, PartialEq)]
struct SolveKey {
    pose: Location,
    setup: Option<String>,
    held: Option<Location>,
    facets: (usize, usize),
    picks: Vec<GeoSel>,
    lay: ModelLay,
}

/// The alignment being drafted for one model.
pub struct ModelAlignDraft {
    /// The model the draft will move.
    pub model: String,
    /// The picked face (none or one).
    pub picks: Vec<GeoSel>,
    /// Viewport clicks land here.
    pub picking: bool,
    pub dir: FaceDir,
    pub place: bool,
    /// Why the last click was not taken; the last valid face stays.
    pub refusal: Option<String>,
    solved: RefCell<Option<(SolveKey, Result<ModelZAlign, String>)>>,
    /// How many times the solve ran (the frame-cost counter, #2238).
    solves: Cell<u64>,
}

impl ModelAlignDraft {
    fn new(model: &str) -> Self {
        Self {
            model: model.to_owned(),
            picks: Vec::new(),
            picking: true,
            dir: FaceDir::Down,
            place: true,
            refusal: None,
            solved: RefCell::new(None),
            solves: Cell::new(0),
        }
    }

    /// How many times this draft solved: a still frame adds none.
    #[must_use]
    pub fn solve_count(&self) -> u64 {
        self.solves.get()
    }

    /// The draft's options as the solver takes them.
    #[must_use]
    pub fn lay(&self) -> ModelLay {
        ModelLay { dir: self.dir, place: self.place }
    }
}

/// The draft, while its model is the one on the Model page.
#[must_use]
pub fn live(state: &State) -> Option<&ModelAlignDraft> {
    let d = state.model_align.as_ref()?;
    matches!(state.pane_target(), UiTarget::Model(n) if n == d.model).then_some(d)
}

/// Start (or resume) the draft for `model` and collect a face: Face
/// mode, so a click anywhere on a face takes the face.
pub fn arm(state: &mut State, model: &str) {
    crate::pick_collectors::activate(state, crate::pick_collectors::Collector::ModelAlign);
    match state.model_align.as_mut().filter(|d| d.model == model) {
        Some(d) => d.picking = true,
        None => state.model_align = Some(ModelAlignDraft::new(model)),
    }
    state.geo_pick = GeoPick::Face;
    *state.status = format!("{model}: pick a flat face to align to the Z plane");
}

/// Stop collecting; the picked face and the preview stay.
pub fn stop(state: &mut State) {
    if let Some(d) = state.model_align.as_mut() {
        d.picking = false;
    }
}

/// Cancel or Escape: drop the draft and its preview. Nothing reaches
/// history. True when there was a draft.
pub fn cancel(state: &mut State) -> bool {
    let had = state.model_align.take().is_some();
    if had {
        *state.status = "alignment cancelled - the model did not move".to_owned();
    }
    had
}

/// Is the Model page collecting a face for the alignment?
#[must_use]
pub fn collecting(state: &State) -> bool {
    live(state).is_some_and(|d| d.picking)
}

/// One viewport pick into the draft. A flat face of the draft's model
/// replaces the pick and ends the collecting; anything else is refused
/// by name and the last valid face stays.
pub fn take(state: &mut State, pick: GeoSel) {
    let Some(name) = live(state).filter(|d| d.picking).map(|d| d.model.clone()) else { return };
    let checked = camcraft_app::pick::model_face_pick(&state.world, &name, std::slice::from_ref(&pick));
    let what = camcraft_app::pick::geo_label(&state.world, &pick);
    let Some(draft) = state.model_align.as_mut() else { return };
    match checked {
        Ok(()) => {
            draft.picks = vec![pick];
            draft.refusal = None;
            draft.picking = false;
            *state.status = format!("{name}: {what} picked - check the preview, then Apply alignment");
        }
        Err(why) => {
            let why = crate::pick_words::plain(&why);
            draft.refusal = Some(why.clone());
            *state.status = format!("{name}: {why}");
        }
    }
}

/// The live draft's solve: `None` with no draft, else the solved pose or
/// the plain reason Apply is off. Cached on everything the solve reads
/// (the model's pose and facets, the active setup and its alignment, the
/// pick and the options), so an idle frame solves nothing again.
#[must_use]
pub fn solved(state: &State) -> Option<Result<ModelZAlign, String>> {
    let d = live(state)?;
    let w = &state.world;
    let entity = model::find_by_name(w, &d.model);
    let active = setup::active(w);
    let key = SolveKey {
        pose: entity.as_ref().and_then(|e| model::transform_of(w, e)).unwrap_or_default(),
        held: active.as_deref().and_then(|s| setup_align::stored(w, s)),
        setup: active,
        facets: entity
            .as_ref()
            .and_then(|e| model::facets_of(w, e))
            .map_or((0, 0), |f| (f.as_ptr() as usize, f.len())),
        picks: d.picks.clone(),
        lay: d.lay(),
    };
    if let Some((k, r)) = d.solved.borrow().as_ref()
        && *k == key
    {
        return Some(r.clone());
    }
    let _span = crate::frame_cost::span("ui/model_align.solve");
    d.solves.set(d.solves.get().saturating_add(1));
    let r = camcraft_app::pick::align_model_to_z(w, &d.model, None, &d.picks, d.lay())
        .map_err(|e| crate::pick_words::plain(&e));
    *d.solved.borrow_mut() = Some((key, r.clone()));
    Some(r)
}

/// Where the viewport draws `name` instead of its document pose: the
/// solved setup pose, once a face is picked and the draft no longer
/// collects. A refused solve previews nothing.
#[must_use]
pub fn preview_pose(state: &State, name: &str) -> Option<Location> {
    live(state).filter(|d| d.model == name && !d.picking && !d.picks.is_empty())?;
    solved(state)?.ok().map(|s| s.setup_pose)
}

/// The draft's picked face, for the violet highlight.
#[must_use]
pub fn shown_picks(state: &State) -> Option<Vec<GeoSel>> {
    live(state).map(|d| d.picks.clone())
}
