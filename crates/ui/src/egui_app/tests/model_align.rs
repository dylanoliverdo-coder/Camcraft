//! #4565's frame tests: the Model page's "Align to Z plane" section. The
//! seed's block is tilted 30 degrees about X; a real viewport click picks
//! its most camera-facing tilted face; the solved pose previews in the
//! viewport with no history step; Apply adds one command and the page's
//! fields show the landed pose; Cancel and Escape drop the preview; a
//! wrong pick is refused by name and the last valid face stays; and every
//! control stays inside a narrow Properties pane.
//! Provenance: our own pick law test over our own shell; no vendor
//! material consulted.

use camcraft_app::geometry::{Point3, feature, quat_rotate_point, transform_point};
use camcraft_app::operation::GeoSel;
use camcraft_app::pick::FaceDir;
use camcraft_app::schema::Location;
use egui_kittest::kittest::NodeT;

use crate::model_align_pick;

use super::*;

mod collectors;
mod reasons_6300;

type H = Harness<'static, ShellUi>;

/// The seed block's (60 x 60 x 30) faces that a roll about X tilts, in
/// its own (local) frame: centre and outward normal.
const TILTED: [([f64; 3], [f64; 3]); 4] = [
    ([30.0, 30.0, 30.0], [0.0, 0.0, 1.0]),
    ([30.0, 30.0, 0.0], [0.0, 0.0, -1.0]),
    ([30.0, 0.0, 15.0], [0.0, -1.0, 0.0]),
    ([30.0, 60.0, 15.0], [0.0, 1.0, 0.0]),
];

fn press_escape(h: &mut H) {
    h.input_mut().events.push(Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.run();
}

/// The seeded shell, the block tilted, Setup1, the Model page open.
fn tilted_block() -> H {
    let mut h = shell_harness();
    h.run();
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::MoveModel {
            name: "Block".into(),
            pos: [0.0, 0.0, 0.0],
            roll_deg: 30.0,
            pitch_deg: 0.0,
            yaw_deg: 0.0,
        });
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        st.pending.push_back(CommandKind::FrameAll);
        st.drain_actions();
        crate::actions::target(st, UiTarget::Model("Block".into()));
    }
    h.run_steps(3);
    h
}

fn doc_pose(sh: &ShellUi) -> Location {
    let e = model::find_by_name(&sh.state.world, "Block").expect("the seed's Block");
    model::transform_of(&sh.state.world, &e).unwrap_or_default()
}

fn bits(l: Location) -> [u64; 7] {
    [l.pos.x, l.pos.y, l.pos.z, l.rot[0], l.rot[1], l.rot[2], l.rot[3]].map(f64::to_bits)
}

fn placed(loc: Location, p: [f64; 3]) -> [f64; 3] {
    let q = transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot);
    [q.x, q.y, q.z]
}

fn turned(loc: Location, v: [f64; 3]) -> [f64; 3] {
    let q = quat_rotate_point(loc.rot, Point3::new(v[0], v[1], v[2]));
    [q.x, q.y, q.z]
}

/// The tilted face that most faces the camera: (local centre, local normal).
fn facing_face(h: &H) -> ([f64; 3], [f64; 3]) {
    let at = doc_pose(h.state());
    let eye = h.state().state.cam.eye_f32().map(f64::from);
    TILTED
        .into_iter()
        .max_by(|a, b| {
            let facing = |(c, n): ([f64; 3], [f64; 3])| {
                let (w, d) = (placed(at, c), turned(at, n));
                (0..3).map(|k| (eye[k] - w[k]) * d[k]).sum::<f64>()
            };
            facing(*a).total_cmp(&facing(*b))
        })
        .expect("four faces")
}

fn pixel(sh: &ShellUi, p: [f64; 3]) -> egui::Pos2 {
    let ([x0, y0], [x1, y1]) = sh.state.viewport_rect;
    let (w, hgt) = (x1 - x0, y1 - y0);
    let mvp = sh.state.cam.mvp(f64::from(w / hgt));
    let uv = interact::project_uv(&mvp, p).expect("the face is in front of the camera");
    egui::pos2(x0 + uv[0] * w, y0 + uv[1] * hgt)
}

/// The block's face with LOCAL normal `n`, as a pick.
fn face_pick(sh: &ShellUi, n: [f64; 3], c: [f64; 3]) -> GeoSel {
    let e = model::find_by_name(&sh.state.world, "Block").expect("Block");
    let f = model::features_of(&sh.state.world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|x| {
            let plane = (0..3).map(|k| x.normal[k] * c[k]).sum::<f64>();
            (0..3).all(|k| (x.normal[k].abs() - n[k].abs()).abs() < 1e-9) && (plane - x.offset).abs() < 1e-9
        })
        .map(|x| x.id)
        .expect("the block has that face");
    GeoSel { entity: "Block".into(), feature: FeatureSel::Face(id) }
}

/// The drawn Z range of the block's scene vertices this frame.
fn drawn_z(sh: &ShellUi) -> (f32, f32) {
    let e = model::find_by_name(&sh.state.world, "Block").expect("Block");
    let src = super::super::world_verts::model_src(&sh.state, &e, [0.0; 3]).expect("the block is drawn");
    src.verts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[2]), hi.max(v[2])))
}

/// Does the viewport draw the block as the document holds it: rolled
/// 30 degrees, its top corner at 60 sin 30 + 30 cos 30?
fn draws_the_document_pose(sh: &ShellUi) -> bool {
    let top = 60.0 * 30f32.to_radians().sin() + 30.0 * 30f32.to_radians().cos();
    (drawn_z(sh).1 - top).abs() < 1e-3
}

/// Does the viewport draw the block standing on Z 0 on one of its flat
/// faces: 30 or 60 high?
fn draws_the_block_laid_flat(sh: &ShellUi) -> bool {
    let (lo, hi) = drawn_z(sh);
    lo.abs() < 1e-3 && ((hi - 30.0).abs() < 1e-3 || (hi - 60.0).abs() < 1e-3)
}

/// Click a Properties control by its label; the long Model page scrolls.
fn click(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run(); // the scroll animation settles before the pointer click
    h.get_by_label(label).click();
    h.run_steps(2);
}

fn disabled(h: &H, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn the_action_is_on_the_model_page_and_enters_face_mode() {
    let mut h = tilted_block();
    assert!(h.query_by_label("Align to Z plane").is_some(), "the section is on the Model page");
    assert!(h.query_by_label(super::super::model_align_row::TARGET).is_some(), "the read-only target is shown");
    assert!(h.state().state.model_align.is_none(), "no draft before the action starts");
    h.state_mut().state.geo_pick = GeoPick::Model;
    let depth = h.state().state.history.done_len();
    click(&mut h, "Pick a face");
    h.run_steps(2);
    let st = &h.state().state;
    assert!(model_align_pick::collecting(st), "the action collects a face");
    assert_eq!(st.geo_pick, GeoPick::Face, "the action enters Face mode");
    assert_eq!(st.history.done_len(), depth, "arming is not a command");
    // No face yet: Apply is off, with the plain reason on the page.
    assert!(disabled(&h, "Apply alignment"), "Apply is off with no face");
    assert!(h.query_by_label_contains("Cannot apply - see Issues").is_some(), "the state word is on the page");
    assert_eq!(
        h.get_by_label("Down").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True),
        "Down is the default"
    );
    assert_eq!(
        h.get_by_label("Place face at Z = 0").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True),
        "placement is on by default"
    );
}

#[test]
fn a_clicked_face_previews_with_no_history_and_apply_adds_one_command() {
    let mut h = tilted_block();
    let before = doc_pose(h.state());
    let depth = h.state().state.history.done_len();
    let (face_c, face_n) = facing_face(&h);
    assert!(draws_the_document_pose(h.state()), "{:?}", drawn_z(h.state()));
    click(&mut h, "Pick a face");
    assert!(draws_the_document_pose(h.state()), "an armed draft with no face previews nothing");
    h.run_steps(2);
    let px = pixel(h.state(), placed(before, face_c));
    click_viewport(&mut h, px);
    let st = &h.state().state;
    let picks = st.model_align.as_ref().map(|d| d.picks.clone()).unwrap_or_default();
    assert_eq!(picks, vec![face_pick(h.state(), face_n, face_c)], "the clicked face ({})", st.status);
    assert_eq!(st.pane_target(), UiTarget::Model("Block".into()), "the pick did not change the page's model");

    // The preview: the document is untouched, history is untouched, the
    // viewport draws the block standing on Z 0 and the face wears violet.
    assert_eq!(bits(doc_pose(h.state())), bits(before), "the document keeps the original pose");
    assert_eq!(st.history.done_len(), depth, "the preview is not a history step");
    let preview = model_align_pick::preview_pose(st, "Block").expect("the solved pose previews");
    let n = turned(preview, face_n);
    assert!(n[2] < 0.0 && (n[0] * n[0] + n[1] * n[1]).sqrt() < 1e-9, "the previewed face looks down: {n:?}");
    assert!(placed(preview, face_c)[2].abs() < 1e-9, "the previewed face is on Z 0");
    assert!(draws_the_block_laid_flat(h.state()), "the viewport draws the previewed pose: {:?}", drawn_z(h.state()));
    let ([x0, y0], [x1, y1]) = st.viewport_rect;
    let marks = crate::align_pick_viz::align_marks(st, f64::from((x1 - x0) / (y1 - y0)));
    assert_eq!(marks.faces.len(), 2, "the picked face is filled (two facets) with the pick violet");
    assert!(marks.edges.is_empty() && marks.points.is_empty());
    assert!(h.query_by_label_contains("Lands at X").is_some(), "the form shows the solved translation");
    assert!(h.query_by_label_contains("Rotation: roll").is_some(), "the form shows the solved rotation");

    // Apply: one command, the page's fields show the landed pose.
    assert!(!disabled(&h, "Apply alignment"));
    click(&mut h, "Apply alignment");
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.status.starts_with("aligned Block: face down on Z = 0"), "{}", st.status);
    assert_eq!(st.history.done_len(), depth + 1, "Apply adds one command");
    assert!(st.model_align.is_none(), "the draft ends with Apply");
    let after = doc_pose(h.state());
    let n = turned(after, face_n);
    assert!(n[2] < 0.0 && (n[0] * n[0] + n[1] * n[1]).sqrt() < 1e-9, "the face looks down: {n:?}");
    assert!(placed(after, face_c)[2].abs() < 1e-9, "the face is on Z 0");
    assert!((st.model_ui.x - after.pos.x).abs() < 1e-12 && (st.model_ui.y - after.pos.y).abs() < 1e-12 && (st.model_ui.z - after.pos.z).abs() < 1e-12, "the position fields show where it landed");
    let (roll, _, _) = camcraft_app::geometry::quat_to_euler(after.rot);
    assert!((st.model_ui.roll_deg - roll.to_degrees()).abs() < 1e-9, "the rotation fields show how it landed");
    // One undo puts the exact pose back.
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert_eq!(bits(doc_pose(h.state())), bits(before), "one undo restores the pose");
}

#[test]
fn cancel_and_escape_clear_the_preview_and_add_no_history() {
    let mut h = tilted_block();
    let before = doc_pose(h.state());
    let depth = h.state().state.history.done_len();
    let (c, n) = facing_face(&h);
    for escape in [false, true] {
        let pick = face_pick(h.state(), n, c);
        let st = &mut h.state_mut().state;
        model_align_pick::arm(st, "Block");
        model_align_pick::take(st, pick);
        h.run_steps(2);
        assert!(model_align_pick::preview_pose(&h.state().state, "Block").is_some(), "the preview is up");
        assert!(draws_the_block_laid_flat(h.state()), "{:?}", drawn_z(h.state()));
        if escape {
            press_escape(&mut h);
        } else {
            click(&mut h, "Cancel");
        }
        h.run_steps(2);
        let st = &h.state().state;
        assert!(st.model_align.is_none(), "the draft is gone (escape: {escape})");
        assert!(model_align_pick::preview_pose(st, "Block").is_none(), "the preview is gone");
        assert!(draws_the_document_pose(h.state()), "the viewport draws the document pose again: {:?}", drawn_z(h.state()));
        assert_eq!(st.history.done_len(), depth, "nothing reached history");
        assert_eq!(bits(doc_pose(h.state())), bits(before), "the model did not move");
    }
}

#[test]
fn a_wrong_pick_is_refused_and_the_last_valid_face_stays() {
    let mut h = tilted_block();
    let (c, n) = facing_face(&h);
    let good = face_pick(h.state(), n, c);
    let edge = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Block").expect("Block");
        let f = model::features_of(&st.world, &e).expect("features");
        let id = feature::chains(&f).first().map(|c| c.id).expect("an edge");
        GeoSel { entity: "Block".into(), feature: FeatureSel::Chain(id) }
    };
    let st = &mut h.state_mut().state;
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, good.clone());
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, edge);
    h.run_steps(2);
    let st = &h.state().state;
    let d = st.model_align.as_ref().expect("the draft stays");
    assert_eq!(d.picks, vec![good], "the last valid face stays");
    assert!(d.refusal.as_deref().is_some_and(|w| w.contains("is an edge")), "{:?}", d.refusal);
    assert!(st.status.contains("is an edge"), "{}", st.status);
    assert!(h.query_by_label_contains("Not taken - see Issues").is_some(), "the state word is on the page");
    assert!(!disabled(&h, "Apply alignment"), "the kept face can still be applied");
}

#[test]
fn layout_model_align_controls_stay_inside_a_narrow_properties_pane() {
    let mut h = tilted_block();
    let (c, n) = facing_face(&h);
    let pick = face_pick(h.state(), n, c);
    let st = &mut h.state_mut().state;
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, pick);
    h.run_steps(3);
    let leaf = super::layout::leaf_rect(&h.state().dock, &Tab::Properties).expect("the Properties leaf");
    assert!(leaf.width() < 420.0, "the pane is narrow at the hand-test window size: {leaf:?}");
    let mut last = f32::MIN;
    for label in ["Align to Z plane", "Pick a face", "Face direction", "Place face at Z = 0", "Apply alignment"] {
        let r = h.get_by_label(label).rect();
        assert!(r.left() >= leaf.left() - 1.0 && r.right() <= leaf.right() + 1.0, "{label:?} {r:?} leaves the pane {leaf:?} across");
        assert!(r.top() > last, "{label:?} stacks under the control before it");
        last = r.top();
    }
    // #6191: the "same row within 1 px" and "same right edge within 1 px"
    // pins left; the choices stand right of their caption, and the actions
    // stay reachable at 1280 x 720.
    let caption = h.get_by_label("Face direction").rect();
    for label in ["Down", "Up"] {
        let r = h.get_by_label(label).rect();
        assert!(r.left() >= caption.right(), "{label} is in the property control column");
    }
    for label in ["Down", "Up", "Cancel"] {
        let r = h.get_by_label(label).rect();
        assert!(r.left() >= leaf.left() - 1.0 && r.right() <= leaf.right() + 1.0, "{label:?} {r:?} leaves the pane {leaf:?} across");
    }
    super::fit_rule::reachable_at_min_window(&mut h, "Model align", super::fit_rule::Room::Leaf(Tab::Properties), &["Apply alignment", "Cancel"]);
}

/// The frame-cost rule (#2238): a still frame solves nothing again, and a
/// changed input - the option, or the model's pose under the draft -
/// solves again and moves the preview.
#[test]
fn a_still_frame_solves_nothing_again_and_a_changed_input_solves_again() {
    let mut h = tilted_block();
    let (c, n) = facing_face(&h);
    let pick = face_pick(h.state(), n, c);
    let st = &mut h.state_mut().state;
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, pick);
    h.run_steps(3);
    let count = |h: &H| h.state().state.model_align.as_ref().map(|d| d.solve_count()).expect("the draft");
    let first = count(&h);
    assert!(first >= 1, "the draft solved");
    let shown = model_align_pick::preview_pose(&h.state().state, "Block").expect("a preview");
    h.run_steps(5);
    assert_eq!(count(&h), first, "five still frames solve nothing again");
    // A changed option is a changed input.
    if let Some(d) = h.state_mut().state.model_align.as_mut() {
        d.place = false;
    }
    h.run_steps(2);
    assert_eq!(count(&h), first + 1, "the changed option solves one time");
    let unplaced = model_align_pick::preview_pose(&h.state().state, "Block").expect("a preview");
    assert_ne!(bits(unplaced), bits(shown), "the preview follows the option");
    // The model moves under the draft (a sibling command): the pose is in
    // the key, so the stale preview is not shown.
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::MoveModelBy { name: "Block".into(), delta: [7.0, 0.0, 0.0] });
        st.drain_actions();
    }
    h.run_steps(2);
    assert_eq!(count(&h), first + 2, "the moved model solves one time");
    let moved = model_align_pick::preview_pose(&h.state().state, "Block").expect("a preview");
    assert!((moved.pos.x - unplaced.pos.x - 7.0).abs() < 1e-9, "the preview follows the model: {moved:?}");
}

/// #6302: each Face direction option writes its own direction.
#[test]
fn each_face_direction_option_writes_its_own_direction() {
    let mut h = tilted_block();
    let (c, n) = facing_face(&h);
    let pick = face_pick(h.state(), n, c);
    let st = &mut h.state_mut().state;
    model_align_pick::arm(st, "Block");
    model_align_pick::take(st, pick);
    h.run_steps(3);
    let dir = |h: &H| h.state().state.model_align.as_ref().map(|d| d.dir).expect("the draft");
    let start = dir(&h);
    let (other, label, back) = if start == FaceDir::Down { (FaceDir::Up, "Up", "Down") } else { (FaceDir::Down, "Down", "Up") };
    h.pick_choice("Face direction", label);
    assert_eq!(dir(&h), other, "{label}");
    h.pick_choice("Face direction", back);
    assert_eq!(dir(&h), start, "{back}");
    assert_eq!(start, FaceDir::Down, "the draft starts facing down");
}
