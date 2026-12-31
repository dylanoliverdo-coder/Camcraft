//! Tool library preview (#3894). Display only, built on changes to
//! the draft, tool, cutter, body or proposed holder. A still frame
//! reads these inputs without rebuilding steel or meshes (#2238).
//! The side view uses the collision bands. The 3D view keeps plain
//! and fluted meshes with and without holder for the view toggles.
//! The finer RING facets and flute cuts affect only display (#4452).
//! Our display model uses app::tool_body and the surface-of-revolution
//! approach of app::tool_body_view::revolve.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use camcraft_app::cutter_fit;
use camcraft_app::cutter_profile;
use camcraft_app::geometry::Triangle;
use camcraft_app::holder_library::{self, HolderRef};
use camcraft_app::model;
use camcraft_app::schema::ToolBody;
use camcraft_app::spun::SpunProfile;
use camcraft_app::tool_body;
use camcraft_app::tool_cutter;
use camcraft_app::tools::Tool;

use crate::egui_app::tool_model_view::Part;

use super::model_mesh::{parts_of, revolve};
use crate::state::{State, ToolRow, ToolSource, is_spun_kind};

/// Facets around the axis per revolved ring of the preview. #4452: as
/// many as the fluted steel (`flutes::SEGS`), so the round edges look
/// smooth; display only - `tool_body_view` and the laws keep theirs.
pub(crate) const RING: usize = super::flutes::SEGS;

/// The numbers the side view's dimension lines read, model units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dims {
    pub diameter: f64,
    pub flute_len: f64,
    pub shank_d: f64,
    pub shank_len: f64,
    /// The tip to the holder face.
    pub stick_out: f64,
    /// The tip to the holder top.
    pub gauge: f64,
    /// The holder's largest diameter and its length, when there is one.
    pub holder: Option<(f64, f64)>,
}

/// The preview's model of one tool.
pub(crate) struct ToolModel {
    /// The draft tool the model was built from.
    pub tool: Tool,
    /// The cutter and shank outline `(z, r)`, tip up, to the shank top.
    pub steel: Vec<(f64, f64)>,
    /// The holder bands `(above, len, r)` the collision check sweeps.
    pub bands: Vec<(f64, f64, f64)>,
    /// The whole tool for the 3D view, tool frame (tip at the origin, +Z up).
    pub mesh: Arc<[Triangle]>,
    /// The mesh's box with the origin (low and high corner), for the view.
    pub bounds: ([f64; 3], [f64; 3]),
    /// #3897: the cutter and the shank only (the Holder toggle off), and
    /// its box.
    pub bare: Arc<[Triangle]>,
    pub bare_bounds: ([f64; 3], [f64; 3]),
    /// #3908: the whole tool and the bare tool with helical flutes cut
    /// into the fluted length, when the tool shows flutes. Display only;
    /// inside the plain meshes' envelope, so the plain boxes fit them.
    pub fluted: Option<Arc<[Triangle]>>,
    pub fluted_bare: Option<Arc<[Triangle]>>,
    /// #4452: the part of each facet of `mesh` (and of `bare`, its steel
    /// prefix), and of `fluted` (and `fluted_bare`).
    pub parts: Arc<[Part]>,
    pub fluted_parts: Option<Arc<[Part]>>,
    /// The landed body's source, when the holder is a body.
    pub body: Option<String>,
    pub dims: Dims,
    /// Why the editor's Apply refuses the holder pick, by name: judged on
    /// the draft numbers, which the one Apply lands first (#8275).
    pub holder_err: Option<String>,
    /// #4336: the library holder the drawing shows (the draft pick or the
    /// landed reference), for its label.
    pub holder_name: Option<String>,
    /// #4336: the side view's flute lines `(z, x)` (`flutes::side_lines`);
    /// empty when the tool shows no flutes. Display only.
    pub flute_lines: Vec<Vec<(f64, f64)>>,
}

#[derive(PartialEq)]
enum Pick {
    Proposed(String),
    Selected(String, f64, f64),
}

/// What the model is built from. The body compares by its mesh identity
/// and its placement, never facet by facet.
struct Key {
    tool: Tool,
    doc: Option<Tool>,
    cutter: Option<SpunProfile>,
    body: Option<ToolBody>,
    /// #3895: the draft's holder pick (entry, gauge length, projection).
    holder: Option<Pick>,
}

impl Key {
    fn same(&self, o: &Self) -> bool {
        let body = match (&self.body, &o.body) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                Arc::ptr_eq(&a.facets, &b.facets)
                    && a.frame == b.frame
                    && a.library == b.library
                    && a.machine_default == b.machine_default
                    && a.source == b.source
            }
            _ => false,
        };
        body && self.tool == o.tool && self.doc == o.doc && self.cutter == o.cutter && self.holder == o.holder
    }
}

thread_local! {
    static MEMO: Memo = const { RefCell::new(None) };
    static BUILDS: Cell<u64> = const { Cell::new(0) };
}

/// The model builds made on this thread - the counter of the frame-cost
/// rule: a still frame adds none.
#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(Cell::get)
}

/// The last model built on this thread, for the tests.
#[cfg(test)]
pub(crate) fn last() -> Option<Rc<ToolModel>> {
    MEMO.with(|m| m.borrow().as_ref().map(|(_, v)| Rc::clone(v)))
}

/// The model of the tool in `state.tool_ui` (the window's draft while the
/// editor draws). It reads the document's landed cutter and body by the
/// draft's name, and never syncs Properties' shape drafts.
pub(crate) fn of(state: &State) -> Rc<ToolModel> {
    of_draft(state, &state.tool_ui, &state.tool_profile_ui)
}

/// The same for the drafts `t` and `d`, wherever they are kept: the editor's
/// Apply asks what its drawing asks.
pub(crate) fn of_draft(state: &State, t: &crate::state::ToolUi, d: &crate::state::ToolProfileUi) -> Rc<ToolModel> {
    let tool = t.to_tool();
    let exists = t.exists;
    let e = exists.then(|| model::find_by_name(&state.world, &t.name)).flatten();
    let holder = if !exists {
        camcraft_app::machine::of(&state.world).1.and_then(|m| m.default_holder).map(Pick::Proposed)
    } else if d.tool == t.name && is_spun_kind(tool.kind) {
        d.library.clone().map(|n| Pick::Selected(n, d.gauge, d.projection))
    } else {
        None
    };
    let key = Key {
        holder,
        doc: e.as_ref().and_then(|e| model::tool_of(&state.world, e)),
        cutter: e.as_ref().and_then(|e| tool_cutter::cutter_of(&state.world, e)),
        body: e.as_ref().and_then(|e| tool_body::body_of(&state.world, e)),
        tool,
    };
    kept(&MEMO, key)
}

/// The model as last built, with its input.
type Memo = RefCell<Option<(Key, Rc<ToolModel>)>>;

thread_local! {
    /// The detail card's model (flow v2 slice 34a): one entry of its own, so
    /// the card and the editor never drop each other's.
    static CARD: Memo = const { RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn last_card() -> Option<Rc<ToolModel>> {
    CARD.with(|m| m.borrow().as_ref().map(|(_, v)| Rc::clone(v)))
}

/// The card follows the selected source. A shipped cutter can have the
/// same name and dimensions as a saved or project tool with a different body.
pub(super) fn stored(state: &State, row: &ToolRow, source: ToolSource) -> Option<Rc<ToolModel>> {
    let (cutter, body) = match source {
        ToolSource::Document => {
            let e = model::find_by_name(&state.world, &row.name)?;
            (tool_cutter::cutter_of(&state.world, &e), tool_body::body_of(&state.world, &e))
        }
        ToolSource::Catalog if row.mine => {
            let saved = state.tool_list.mine.saved(&row.name)?;
            (saved.cutter.clone(), saved.body.clone())
        }
        _ => (None, None),
    };
    Some(kept(&CARD, Key { holder: None, doc: None, cutter, body, tool: row.tool.clone() }))
}

/// The model of `key`, built only when the entry in `memo` differs.
fn kept(memo: &'static std::thread::LocalKey<Memo>, key: Key) -> Rc<ToolModel> {
    memo.with(|m| {
        let mut m = m.borrow_mut();
        if let Some((k, v)) = m.as_ref()
            && k.same(&key)
        {
            return Rc::clone(v);
        }
        BUILDS.with(|b| b.set(b.get().saturating_add(1)));
        let v = Rc::new(build(&key));
        *m = Some((key, Rc::clone(&v)));
        v
    })
}

/// The body Apply holder would land for the pick `(entry, gauge length,
/// projection)` on `t`, or its refusal by name - the command's own checks
/// (`SetToolBody::library`): the entry, the shank, the lengths, the fit.
pub(crate) fn draft_body(t: &Tool, entry: &str, gauge: f64, projection: f64) -> Result<ToolBody, String> {
    let e = holder_library::resolve(entry, t.shank_d).map_err(|e| e.to_string())?;
    e.fits_shank(t.shank_d).map_err(|e| e.to_string())?;
    let body = tool_body::build_library(&HolderRef::to(&e, gauge, projection))?;
    tool_body::fits(t, &body)?;
    Ok(body)
}

/// A mesh's box: the low and the high corner.
pub(crate) type Bounds = ([f64; 3], [f64; 3]);

impl ToolModel {
    /// #3908: the mesh the 3D view paints for the Holder and the Flutes
    /// toggles, the part of each facet (#4452) and the box it is fitted
    /// by. The box is the plain mesh's box (the flutes only take radius
    /// away), so a toggle never jumps the view. A bare mesh is the steel
    /// prefix of its whole mesh, so it reads the same parts.
    pub(crate) fn shown(&self, holder: bool, flutes: bool) -> (&Arc<[Triangle]>, &Arc<[Part]>, Bounds) {
        let (plain, fluted, bounds) = if holder {
            (&self.mesh, &self.fluted, self.bounds)
        } else {
            (&self.bare, &self.fluted_bare, self.bare_bounds)
        };
        match (fluted.as_ref().filter(|_| flutes), &self.fluted_parts) {
            (Some(m), Some(p)) => (m, p, bounds),
            _ => (plain, &self.parts, bounds),
        }
    }
}

fn build(k: &Key) -> ToolModel {
    let t = &k.tool;
    let (body, holder_err) = match &k.holder {
        Some(Pick::Selected(n, g, p)) => match draft_body(t, n, *g, *p) {
            // A mirrored machine default still carries the collision floor.
            Ok(b) if k.body.as_ref().is_some_and(|kept| kept.machine_default && kept.library == b.library) => (k.body.clone(), None),
            // It keeps that floor when its stick-out follows the length.
            Ok(mut b) => {
                let l = t.flute_len + t.shank_len;
                b.machine_default = k.body.as_ref().filter(|kept| kept.machine_default).and_then(|kept| kept.library.as_ref()).is_some_and(|r| {
                    b.library.as_ref().is_some_and(|n| n.entry == r.entry && n.gauge_len == r.gauge_len && (n.projection - l).abs() <= 1e-6)
                });
                (Some(b), None)
            }
            Err(err) => (k.body.clone(), Some(err)),
        },
        Some(Pick::Proposed(n)) => {
            // Add skips a default that does not fit, leaving the tool bare.
            let body = camcraft_app::commands::tool_body::default_holder_body(t, "New tool", n);
            (body.ok(), None)
        }
        None => (k.body.clone(), None),
    };
    let zs = t.flute_len.max(0.0) + t.shank_len.max(0.0);
    let rs = t.shank_d.max(0.0) * 0.5;
    // The landed drawn cutter, carried onto the draft numbers the way the
    // editor's Apply carries it (`State::apply_tool_numbers`).
    let drawn = k.cutter.as_ref().and_then(|c| {
        let points = match &k.doc {
            Some(was) if !cutter_fit::same_shape(was, t) => cutter_fit::refit(was, t, c.points()),
            _ => c.points().to_vec(),
        };
        cutter_profile::check(t, points).ok().map(|s| s.outline())
    });
    let steel = drawn.unwrap_or_else(|| Tool { holder_len: 0.0, ..t.clone() }.profile());
    // #4451: a thread mill shows its teeth on the cutting length.
    let steel = super::thread_form::toothed(t, &steel).unwrap_or(steel);
    let profile = body.as_ref().and_then(|b| b.profile());
    let bands = match &body {
        Some(b) => tool_body::checked_bands(t, b).unwrap_or_default(),
        None => tool_body::stack(&t.geom(), None).bands.iter().map(|q| (q.above, q.len, q.r)).collect(),
    };
    // The shank runs up to the body's foot when the body stands clear of
    // it, as the fixture laws fill that gap (`tool_body_view::assembly`).
    let top = profile.map_or(zs, |p| zs.max(p.bottom()));
    let mut prof: Vec<(f64, f64)> =
        steel.iter().copied().filter(|&(z, r)| z.is_finite() && r.is_finite() && z < zs - 1e-9).collect();
    prof.extend([(zs, rs), (top, rs), (top, 0.0)]);
    let mut mesh = revolve(&prof);
    let bare_bounds = crate::egui_app::tool_model_view::bounds(&mesh);
    let bare: Arc<[Triangle]> = Arc::from(mesh.clone());
    let fluted_steel = super::flutes::fluted(t, &prof);
    let flute_lines = super::flutes::side_lines(t, &prof).unwrap_or_default();
    let mut holder_tris = Vec::new();
    let holder = match (&body, profile) {
        (Some(b), p) => {
            holder_tris.extend(b.facets.iter().copied());
            p.map(|p| (bands.iter().map(|q| q.2).fold(0.0, f64::max) * 2.0, (p.top() - p.bottom()).max(0.0)))
        }
        (None, _) => SpunProfile::holder_of(t).map(|h| {
            holder_tris.extend(revolve(&h.outline()));
            (t.holder_d, t.holder_len)
        }),
    };
    let parts = parts_of(&mesh, holder_tris.len(), t.flute_len);
    mesh.extend(holder_tris.iter().copied());
    let (fluted, fluted_bare, fluted_parts) = match fluted_steel {
        Some(f) => {
            let alone: Arc<[Triangle]> = Arc::from(f.clone());
            let p = parts_of(&f, holder_tris.len(), t.flute_len);
            let mut all = f;
            all.extend(holder_tris);
            (Some(Arc::from(all)), Some(alone), Some(p))
        }
        None => (None, None, None),
    };
    let gauge = match (profile, holder) {
        (Some(p), _) => p.top().max(top),
        (None, Some((_, len))) => zs + len,
        (None, None) => zs,
    };
    let dims = Dims {
        diameter: t.diameter,
        flute_len: t.flute_len,
        shank_d: t.shank_d,
        shank_len: t.shank_len,
        // A stack can bury part of the shank in the jaws. Its first
        // holder band, not the end of the shank, locates the nose.
        stick_out: match body.as_ref() {
            Some(b) if b.source == camcraft_app::tool_assembly::ASSEMBLY_SOURCE => profile.map_or(top, |p| p.bottom()),
            Some(b) => b.library.as_ref().map_or(top, |r| r.projection),
            None => top,
        },
        gauge,
        holder,
    };
    let bounds = crate::egui_app::tool_model_view::bounds(&mesh);
    ToolModel {
        tool: t.clone(),
        steel,
        bands,
        bounds,
        mesh: Arc::from(mesh),
        bare,
        bare_bounds,
        fluted,
        fluted_bare,
        parts,
        fluted_parts,
        body: body.as_ref().map(|b| b.source.clone()),
        dims,
        holder_err,
        holder_name: body.as_ref().and_then(|b| b.library.as_ref()).map(|r| r.entry.clone()),
        flute_lines,
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
