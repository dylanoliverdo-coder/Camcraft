//! #4565: the model-local face-to-Z solve - one flat face of ONE model
//! turned onto the setup's -Z (face down) or +Z (face up) about that
//! model's own bounds centre, and optionally set on setup Z = 0. Pinned
//! on a square block and on a tilted one, in an unaligned setup and in a
//! setup that holds the parts turned, with every refusal by name.
//! Provenance: our own fixtures over plain datum-face practice; no vendor
//! material consulted.
//!
//! Part of the `commands_undo` suite; its Gate map is in
//! `tests/commands_undo.rs`. All tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, MoveModel, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, feature, quat_from_euler, quat_rotate_point, transform_point};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{FaceDir, ModelLay, align_model_to_z};
use camcraft_app::schema::Location;
use camcraft_app::setup_align;
use camcraft_app::world::new_world;

const TIGHT: f64 = 1e-9;
const TOP: [f64; 3] = [0.0, 0.0, 1.0];
const DOWN: ModelLay = ModelLay { dir: FaceDir::Down, place: true };
const UP: ModelLay = ModelLay { dir: FaceDir::Up, place: true };

fn tilted() -> Location {
    let [x, y, z] = [20.0_f64, -35.0, 50.0].map(f64::to_radians);
    Location { pos: Point3::new(5.0, -3.0, 2.0), rot: quat_from_euler(x, y, z) }
}

/// Model "a" (20 x 20 x 10, placed at `at`), model "b" (10 mm cube at
/// X 60), and Setup1 holding the parts with `held` when given.
fn doc(at: Location, held: Option<Location>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::new(60.0, 0.0, 0.0), Point3::new(70.0, 10.0, 10.0))));
    if at != Location::default() {
        h.execute(&world, MoveModel::new(&world, "a", at).expect("place a"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if held.is_some() {
        h.execute(&world, AlignPartToSetup::new(&world, "Setup1", held).expect("held turned"));
    }
    (world, h)
}

fn features(world: &World, name: &str) -> std::sync::Arc<feature::Features> {
    let e = model::find_by_name(world, name).expect("entity");
    model::features_of(world, &e).expect("features")
}

/// The face of `name` whose LOCAL outward-or-inward normal is `n`.
fn face(world: &World, name: &str, n: [f64; 3], offset: f64) -> GeoSel {
    let id = features(world, name)
        .faces
        .iter()
        .find(|f| {
            let d = f.normal[0] * n[0] + f.normal[1] * n[1] + f.normal[2] * n[2];
            d.abs() > 0.999 && (f.offset * d.signum() - offset).abs() < 1e-9
        })
        .map(|f| f.id)
        .expect("the model has that face");
    GeoSel { entity: name.into(), feature: FeatureSel::Face(id) }
}

/// The top face of "a" (local z = 10, outside +Z).
fn top(world: &World) -> GeoSel {
    face(world, "a", TOP, 10.0)
}

/// The setup-frame bounds centre of "a" as the document holds it now.
fn centre(world: &World) -> Point3 {
    let e = model::find_by_name(world, "a").expect("a");
    let b = setup_align::entity_aabb_in(world, &e, Some("Setup1")).expect("bounds");
    Point3::new(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), 0.5 * (b.min.z + b.max.z))
}

fn setup_pose(world: &World) -> Location {
    let e = model::find_by_name(world, "a").expect("a");
    setup_align::pose_in(world, &e, Some("Setup1")).expect("pose")
}

fn dir(at: Location, local: [f64; 3]) -> [f64; 3] {
    let v = quat_rotate_point(at.rot, Point3::new(local[0], local[1], local[2]));
    [v.x, v.y, v.z]
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

fn lands(v: [f64; 3], z: f64) -> bool {
    v[2] * z > 0.0 && (v[0] * v[0] + v[1] * v[1]).sqrt() <= TIGHT
}

#[test]
fn a_tilted_face_turns_down_onto_minus_z_and_lands_on_z_zero() {
    let (world, _h) = doc(tilted(), None);
    let got = align_model_to_z(&world, "a", None, &[top(&world)], DOWN).expect("solved");
    assert!(lands(dir(got.setup_pose, TOP), -1.0), "the face looks down: {:?}", dir(got.setup_pose, TOP));
    assert_eq!(got.target, [0.0, 0.0, -1.0]);
    // Every corner of the picked face is on Z 0, and the part is above it.
    for (x, y) in [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)] {
        let p = transform_point(Point3::new(x, y, 10.0), got.setup_pose.pos, got.setup_pose.rot);
        assert!(p.z.abs() <= TIGHT, "the face plane is Z 0: {p:?}");
    }
    let under = transform_point(Point3::new(10.0, 10.0, 0.0), got.setup_pose.pos, got.setup_pose.rot);
    assert!((under.z - 10.0).abs() <= TIGHT, "the part stands on the face: {under:?}");
    // No setup alignment: the document pose is the setup pose.
    assert_eq!(got.pose, got.setup_pose);
    assert!(got.pose.pos.is_finite() && got.pose.rot.iter().all(|v| v.is_finite()));
}

#[test]
fn a_face_turns_up_onto_plus_z_and_lands_on_z_zero() {
    let (world, _h) = doc(tilted(), None);
    let got = align_model_to_z(&world, "a", None, &[top(&world)], UP).expect("solved");
    assert!(lands(dir(got.setup_pose, TOP), 1.0), "{:?}", dir(got.setup_pose, TOP));
    assert_eq!(got.target, [0.0, 0.0, 1.0]);
    let p = transform_point(Point3::new(3.0, 17.0, 10.0), got.setup_pose.pos, got.setup_pose.rot);
    assert!(p.z.abs() <= TIGHT, "{p:?}");
    let under = transform_point(Point3::new(10.0, 10.0, 0.0), got.setup_pose.pos, got.setup_pose.rot);
    assert!((under.z + 10.0).abs() <= TIGHT, "the part hangs under the face: {under:?}");
}

#[test]
fn orientation_only_keeps_the_bounds_centre_in_place() {
    let (world, _h) = doc(tilted(), None);
    let (c, before) = (centre(&world), setup_pose(&world));
    let local = transform_point(c, setup_align::inverse(before).pos, setup_align::inverse(before).rot);
    let got = align_model_to_z(&world, "a", None, &[top(&world)], ModelLay { dir: FaceDir::Down, place: false })
        .expect("solved");
    assert!(lands(dir(got.setup_pose, TOP), -1.0));
    let after = transform_point(local, got.setup_pose.pos, got.setup_pose.rot);
    assert!(dist(after, c) <= TIGHT, "the pivot stays: {after:?} vs {c:?}");
}

#[test]
fn placement_moves_the_bounds_centre_in_z_only() {
    let (world, _h) = doc(tilted(), None);
    let (c, before) = (centre(&world), setup_pose(&world));
    let local = transform_point(c, setup_align::inverse(before).pos, setup_align::inverse(before).rot);
    let got = align_model_to_z(&world, "a", None, &[top(&world)], DOWN).expect("solved");
    let after = transform_point(local, got.setup_pose.pos, got.setup_pose.rot);
    assert!((after.x - c.x).abs() <= TIGHT && (after.y - c.y).abs() <= TIGHT, "X and Y stay: {after:?} vs {c:?}");
    assert!((after.z - c.z).abs() > 1.0, "only Z carries the face to the plane");
}

#[test]
fn the_setup_alignment_converts_the_solve_to_the_document_frame() {
    let held = Location { pos: Point3::new(4.0, 9.0, -6.0), rot: quat_from_euler(0.0, 90f64.to_radians(), 30f64.to_radians()) };
    let (world, _h) = doc(tilted(), Some(held));
    let got = align_model_to_z(&world, "a", Some("Setup1"), &[top(&world)], DOWN).expect("solved");
    // In the SETUP frame the face looks down and lies on Z 0 ...
    assert!(lands(dir(got.setup_pose, TOP), -1.0));
    let p = transform_point(Point3::new(10.0, 10.0, 10.0), got.setup_pose.pos, got.setup_pose.rot);
    assert!(p.z.abs() <= TIGHT, "{p:?}");
    // ... and the document pose is that pose brought back through A^-1.
    let back = setup_align::compose(held, got.pose);
    assert!(dist(back.pos, got.setup_pose.pos) <= TIGHT, "{back:?}");
    assert!(lands(dir(back, TOP), -1.0));
    assert!(!lands(dir(got.pose, TOP), -1.0), "the document pose is not the setup pose here");
}

#[test]
fn an_already_aligned_model_gives_no_change() {
    // The block as imported: its bottom looks down and lies on Z 0.
    let (world, _h) = doc(Location::default(), None);
    let bottom = face(&world, "a", [0.0, 0.0, -1.0], 0.0);
    let e = align_model_to_z(&world, "a", None, std::slice::from_ref(&bottom), DOWN).expect_err("nothing to do");
    assert!(e.contains("already"), "{e}");
    let e = align_model_to_z(&world, "a", None, &[bottom], ModelLay { dir: FaceDir::Down, place: false })
        .expect_err("nothing to turn");
    assert!(e.contains("already"), "{e}");
}

fn says(world: &World, model: &str, picks: &[GeoSel], needle: &str) {
    let e = align_model_to_z(world, model, None, picks, DOWN).expect_err("refused");
    assert!(e.contains(needle), "wanted '{needle}' in: {e}");
}

#[test]
fn edge_vertex_missing_and_foreign_picks_are_refused_by_name() {
    let (world, mut h) = doc(tilted(), None);
    let f = features(&world, "a");
    let chain = feature::chains(&f).first().map(|c| c.id).expect("an edge");
    says(&world, "a", &[GeoSel { entity: "a".into(), feature: FeatureSel::Chain(chain) }], "is an edge");
    let vid = feature::corner_verts(&f).first().and_then(|&vi| feature::vertex_id(&f, vi)).expect("a corner");
    says(&world, "a", &[GeoSel { entity: "a".into(), feature: FeatureSel::Vertex(vid) }], "is a vertex");
    says(&world, "a", &[], "no face is picked");
    says(&world, "a", &[top(&world), top(&world)], "pick one flat face");
    // A face of the OTHER model never aligns this one.
    says(&world, "a", &[face(&world, "b", TOP, 10.0)], "is on 'b'");
    says(&world, "ghost", &[top(&world)], "'ghost' is no longer in the document");
    let e = align_model_to_z(&world, "a", Some("Nope"), &[top(&world)], DOWN).expect_err("refused");
    assert!(e.contains("no setup named 'Nope'"), "{e}");
    // A fixture is not a part, and its face is not a pick.
    h.execute(&world, TagFixture::new(&world, "b", None).expect("b is workholding now"));
    says(&world, "a", &[face(&world, "b", TOP, 10.0)], "'b' is a fixture");
    says(&world, "b", &[face(&world, "b", TOP, 10.0)], "'b' is a fixture");
}

#[test]
fn curved_and_degenerate_faces_are_refused_by_name() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cylinder(20.0, 10.0, 48)));
    let mut sliver = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0)).facets.to_vec();
    sliver.push(Triangle::new(Point3::new(40.0, 0.0, 0.0), Point3::new(41.0, 1.0, 1.0), Point3::new(42.0, 2.0, 2.0)));
    h.execute(&world, ImportModel::from_mesh("s", Mesh::from_facets(sliver)));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let wall = feature::patches(&features(&world, "a")).first().map(|p| p.id).expect("the round wall");
    says(&world, "a", &[GeoSel { entity: "a".into(), feature: FeatureSel::Patch(wall) }], "is curved");
    let id = features(&world, "s")
        .faces
        .iter()
        .find(|f| f.kind == feature::FaceKind::Degenerate)
        .map(|f| f.id)
        .expect("the sliver is a degenerate face");
    says(&world, "s", &[GeoSel { entity: "s".into(), feature: FeatureSel::Face(id) }], "is degenerate");
}
