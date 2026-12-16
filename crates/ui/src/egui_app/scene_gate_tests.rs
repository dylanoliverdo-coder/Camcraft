//! #5933 pins of the upload gate: an orbit or still frame walks no vertex
//! of the scene and uploads nothing; each input that changes the drawn
//! paths (a new path, hide and show, the selection, show all, the
//! colour-vision palette, the theme) is one walk and, when the content
//! changed, one upload, and the next frame is still again. On every frame
//! the gate's answer equals the content digest's.
//! #6582: a model part's source faces are held and counted.
//! Gate map: ui::egui_app::scene_gate, ui::overlay_parts, ui::egui_app::world.
//! Provenance: our own frame-cost tests over our own scene gate.

use camcraft_app::commands::color_vision::color_vision_set;
use camcraft_app::model;
use camcraft_app::schema::{ColorVision, Toolpath};

use super::SceneGate;
use crate::egui_app::theme::{Tokens, set_current};
use crate::egui_app::world;
use crate::state::{CommandKind, State};

const OP: &str = "Contour1";

/// A gate and the content digest of the last frame, to check it against.
#[derive(Default)]
struct Frames {
    gate: SceneGate,
    digest: Option<u64>,
}

impl Frames {
    /// One frame: collect, gate. True when the frame uploads.
    fn frame(&mut self, state: &State) -> bool {
        let scene = world::collect(state);
        let d = scene.digest();
        let changed = self.gate.changed(&scene);
        assert_eq!(changed, self.digest != Some(d), "the gate agrees with the content digest");
        self.digest = Some(d);
        changed
    }
}

/// The seed document: its Contour generated, all paths shown.
fn seeded() -> State {
    let mut state = State::new();
    world::seed(&mut state);
    state.show_all_paths = true;
    let e = model::find_by_name(&state.world, OP).expect("seed op");
    assert!(model::toolpath_of(&state.world, &e).is_some_and(|tp| !tp.path.moves.is_empty()), "the seed path generates");
    assert!(!world::collect(&state).overlay.is_empty(), "the path draws");
    state
}

fn select(state: &mut State, name: Option<&str>) {
    state.pending.push_back(CommandKind::Select(name.map(str::to_owned)));
    state.drain_actions();
}

#[test]
fn two_collects_of_a_still_document_have_one_identity() {
    let state = seeded();
    let a = super::identity(&world::collect(&state));
    let b = super::identity(&world::collect(&state));
    assert!(a.same(&b), "they differ in: {}", a.diff(&b));
}

#[test]
fn orbit_frames_walk_no_vertex_and_upload_nothing() {
    let mut state = seeded();
    let mut f = Frames::default();
    assert!(f.frame(&state), "the first frame uploads");
    let walks = f.gate.walks();
    for _ in 0..6 {
        state.cam.orbit(5.0, 2.0);
        assert!(!f.frame(&state), "an orbit frame uploads nothing");
    }
    assert!(!f.frame(&state), "a still frame uploads nothing");
    assert_eq!(f.gate.walks(), walks, "no orbit or still frame walks the scene's vertices");
}

#[test]
fn each_changed_input_uploads_once() {
    let mut state = seeded();
    let mut f = Frames::default();
    assert!(f.frame(&state));
    let mut walks = f.gate.walks();
    // `uploads`: None when only the content digest decides (checked in
    // `Frames::frame` on every frame).
    let mut step = |state: &mut State, what: &str, change: &dyn Fn(&mut State), uploads: Option<bool>| {
        change(state);
        let changed = f.frame(state);
        if let Some(u) = uploads {
            assert_eq!(changed, u, "{what}: the changed frame");
        }
        assert_eq!(f.gate.walks(), walks + 1, "{what}: one walk at the change");
        state.cam.orbit(3.0, 1.0);
        assert!(!f.frame(state), "{what}: the next frame is still");
        assert_eq!(f.gate.walks(), walks + 1, "{what}: no walk after it");
        walks += 1;
    };
    step(&mut state, "a new path", &|st: &mut State| {
        let e = model::find_by_name(&st.world, OP).expect("op");
        let tp = model::toolpath_of(&st.world, &e).expect("path");
        let mut path = tp.path.clone();
        path.moves.truncate(path.moves.len() / 2);
        e.entity_view(&st.world).set(Toolpath::new(path, tp.warnings.clone()));
    }, Some(true));
    step(&mut state, "hidden", &|st: &mut State| st.hidden_paths.push(OP.to_owned()), Some(true));
    step(&mut state, "shown again", &|st: &mut State| st.hidden_paths.clear(), Some(true));
    // The seed opens with its Contour selected.
    step(&mut state, "selection cleared", &|st: &mut State| select(st, None), Some(true));
    step(&mut state, "selected", &|st: &mut State| select(st, Some(OP)), Some(true));
    step(&mut state, "selection cleared again", &|st: &mut State| select(st, None), Some(true));
    step(&mut state, "show all off", &|st: &mut State| st.show_all_paths = false, Some(true));
    step(&mut state, "show all on", &|st: &mut State| st.show_all_paths = true, Some(true));
    step(&mut state, "palette", &|st: &mut State| {
        color_vision_set(&mut st.session_prefs, ColorVision::Tritan);
    }, Some(true));
    // The theme's ground is a key of the path lines: they are built
    // again, and the gate checks them by their content.
    step(&mut state, "theme", &|_: &mut State| set_current(&Tokens::LIGHT), None);
    set_current(&Tokens::DARK);
}

#[test]
fn a_fresh_copy_of_the_same_scene_uploads_nothing() {
    let state = seeded();
    let mut gate = SceneGate::default();
    assert!(gate.changed(&world::collect(&state)));
    let mut copy = world::collect(&state);
    copy.sources.clear();
    assert!(!gate.changed(&copy), "the same content, held by no cache, uploads nothing");
    assert_eq!(gate.walks(), 2, "a new identity is walked once");
    assert!(!gate.changed(&world::collect(&state)), "and back to the cached lists");
    assert_eq!(gate.walks(), 3);
}

/// The gate holds what it saw: the scene's shared lists stay alive, so
/// their addresses cannot come back with other content.
#[test]
fn the_gate_holds_the_lists_it_saw() {
    let state = seeded();
    let mut gate = SceneGate::default();
    let scene = world::collect(&state);
    let (at, src) = scene.sources.first().cloned().expect("the seed's block has a cached vertex list");
    assert_eq!(scene.parts.get(at).map(|p| p.verts.len()), Some(src.len()));
    let before = std::sync::Arc::strong_count(&src);
    assert!(gate.changed(&scene));
    drop(scene);
    assert!(std::sync::Arc::strong_count(&src) >= before, "the gate keeps the list alive");
}

/// The gate holds a part by its source when the first, the last and the
/// length match. That is sound only while `collect_parts` pushes a plain
/// clone of the source: every held part equals its source in full.
#[test]
fn each_held_part_equals_its_source_in_full() {
    let mut state = seeded();
    for name in [None, Some(OP)] {
        select(&mut state, name);
        let scene = world::collect(&state);
        assert!(!scene.sources.is_empty(), "the seed has cached vertex lists");
        for (at, src) in &scene.sources {
            let part = scene.parts.get(*at).expect("a source names a part");
            assert_eq!(part.verts.as_slice(), src.as_slice(), "part {at} is a full copy of its source");
        }
    }
}

/// A part that is not held (its source dropped) is fed by its floats, so
/// an edit of a middle vertex changes the identity and uploads.
#[test]
fn a_mid_vertex_edit_of_an_unheld_part_uploads() {
    let state = seeded();
    let mut gate = SceneGate::default();
    let mut scene = world::collect(&state);
    scene.sources.clear();
    assert!(gate.changed(&scene));
    let (part, mid) = scene
        .parts
        .iter_mut()
        .find(|p| p.verts.len() >= 3)
        .map(|p| { let m = p.verts.len() / 2; (p, m) })
        .expect("a part with a middle vertex");
    part.verts[mid][0] += 1.0;
    assert!(gate.changed(&scene), "the middle vertex is seen");
}

/// #6582: a model part's source faces are held, not walked: two collects of
/// a still STEP document keep one identity, another record allocation is
/// another identity of the same content, and a scene whose part lost its
/// source faces is another scene.
#[test]
fn a_part_s_source_faces_are_held_and_counted() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    let mut state = State::new();
    let cmd = camcraft_app::commands::ImportModel::new(&path).expect("imports");
    state.history.execute(&state.world, cmd);
    let a = super::identity(&world::collect(&state));
    let b = super::identity(&world::collect(&state));
    assert!(a.same(&b), "they differ in: {}", a.diff(&b));
    let mut bare = world::collect(&state);
    assert!(bare.parts.iter().any(|p| p.source.is_some()), "the model part carries its source faces");
    let with = bare.digest();
    let mut copied = world::collect(&state);
    for p in &mut copied.parts {
        p.source = p.source.as_ref().map(|s| camcraft_app::pick::SourcePartition::of_ranges(s.ranges()));
    }
    assert!(!a.same(&super::identity(&copied)), "another record allocation is another identity");
    assert_eq!(copied.digest(), with, "with the same content");
    bare.parts.iter_mut().for_each(|p| p.source = None);
    assert!(!a.same(&super::identity(&bare)), "a part without its source faces is another scene");
    assert_ne!(bare.digest(), with, "and another content");
}
