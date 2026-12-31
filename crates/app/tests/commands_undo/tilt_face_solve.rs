//! #6918: a 3+2 tilt from a picked face. On a prism whose three long
//! faces are the issue's table (upper slope, left slope, underside), the
//! picked face gives the table's Tool axis A and B, and the frame those
//! letters command (`Tilt::frame`, what the generators read) stands along
//! the face's outward normal - in the operation's setup frame, also when
//! the setup holds the parts turned. A face that needs A and B together
//! does so. A curved, degenerate, open or inside-out pick is refused by
//! name.
//! Provenance: our own fixtures over plain 3+2 practice; no vendor
//! material consulted.
//!
//! Part of the `commands_undo` suite; its Gate map is in
//! `tests/commands_undo.rs`. All tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, MoveModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, feature, quat_from_euler, quat_rotate_point};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Tilt};
use camcraft_app::pick::{FaceTilt, tilt_from_face};
use camcraft_app::schema::Location;
use camcraft_app::setup_align;
use camcraft_app::world::new_world;

/// The face normal is read from the welded face (float noise near 1e-10).
const TIGHT: f64 = 1e-8;
/// The upper slope's angle from the top (the issue's A -18.1158).
const UPPER_DEG: f64 = 18.1158;
/// The apex height and the left slope's run (rise 5 over 3: A 59.0362).
const H: f64 = 50.0;
const LEFT: f64 = 30.0;
const LONG: f64 = 40.0;

/// A prism along X: its cross-section is the triangle (Y -30, Z 0),
/// (Y right, Z 0), (Y 0, Z 50), so its long faces are the issue's upper
/// slope, left slope and underside. Each facet is wound outward.
fn prism() -> Mesh {
    let right = H / UPPER_DEG.to_radians().tan();
    let sec = [(-LEFT, 0.0), (right, 0.0), (0.0, H)];
    let p = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let inside = Point3::new(0.5 * LONG, 0.0, H / 3.0);
    let mut tris = Vec::new();
    let mut push = |a: Point3, b: Point3, c: Point3| {
        let n = (b - a).cross(c - a);
        let m = Point3::new((a.x + b.x + c.x) / 3.0, (a.y + b.y + c.y) / 3.0, (a.z + b.z + c.z) / 3.0);
        let out = (m.x - inside.x) * n.x + (m.y - inside.y) * n.y + (m.z - inside.z) * n.z;
        tris.push(if out > 0.0 { Triangle::new(a, b, c) } else { Triangle::new(a, c, b) });
    };
    for i in 0..3 {
        let (s, t) = (sec[i], sec[(i + 1) % 3]);
        push(p(0.0, s), p(LONG, s), p(LONG, t));
        push(p(0.0, s), p(LONG, t), p(0.0, t));
    }
    push(p(0.0, sec[0]), p(0.0, sec[1]), p(0.0, sec[2]));
    push(p(LONG, sec[0]), p(LONG, sec[1]), p(LONG, sec[2]));
    Mesh::from_facets(tris)
}

fn doc(mesh: Mesh, at: Option<Location>, held: Option<Location>) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("p", mesh));
    if let Some(at) = at {
        h.execute(&world, MoveModel::new(&world, "p", at).expect("place p"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if held.is_some() {
        h.execute(&world, AlignPartToSetup::new(&world, "Setup1", held).expect("held turned"));
    }
    world
}

fn features(world: &World) -> std::sync::Arc<feature::Features> {
    let e = model::find_by_name(world, "p").expect("p");
    model::features_of(world, &e).expect("features")
}

/// The face of `p` whose LOCAL normal (either sense) is along `n`.
fn face(world: &World, n: [f64; 3]) -> GeoSel {
    let n = unit(n);
    let id = features(world)
        .faces
        .iter()
        .find(|f| (f.normal[0] * n[0] + f.normal[1] * n[1] + f.normal[2] * n[2]).abs() > 1.0 - 1e-9)
        .map(|f| f.id)
        .expect("p has that face");
    GeoSel { entity: "p".into(), feature: FeatureSel::Face(id) }
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= TIGHT)
}

fn upper() -> [f64; 3] {
    let r = UPPER_DEG.to_radians();
    [0.0, r.sin(), r.cos()]
}

/// The frame the generators build from the letters stands along `n`, and
/// the letters pass the parameter door.
fn stands_along(t: &FaceTilt, n: [f64; 3]) {
    let tilt = Tilt { basis_version: 1, a_deg: t.a_deg, b_deg: t.b_deg, origin: [0.0; 3] };
    assert!(tilt.is_sane(), "A {} B {}: {:?}", t.a_deg, t.b_deg, tilt.refusal());
    let axis = tilt.frame().expect("a frame").axis;
    assert!(close(axis, n), "the tool stands along {axis:?}, the face looks along {n:?}");
    assert!(close(t.normal, n), "the pick read {:?}, not {n:?}", t.normal);
}

#[test]
fn the_table_faces_give_their_a_and_b_and_the_frame_stands_on_the_normal() {
    let world = doc(prism(), None, None);
    let t = tilt_from_face(&world, None, &[face(&world, upper())]).expect("upper slope");
    assert!((t.a_deg + 18.1158).abs() < 1e-6 && t.b_deg == 0.0, "upper slope: A {} B {}", t.a_deg, t.b_deg);
    stands_along(&t, upper());
    // The face is H cos(18.1158 deg) above the origin along the tool axis
    // (to 1e-6 mm: the normal's noise times the ~80 mm to the centroid).
    assert!((t.height_above([0.0; 3]) - H * UPPER_DEG.to_radians().cos()).abs() < 1e-6, "{}", t.height_above([0.0; 3]));
    assert!(t.height_above([0.0, 0.0, H]).abs() < 1e-6, "the apex lies in the face's plane: {}", t.height_above([0.0, 0.0, H]));
    let t = tilt_from_face(&world, Some("Setup1"), &[face(&world, [0.0, -H, LEFT])]).expect("left slope");
    assert!((t.a_deg - 59.0362).abs() < 1e-4 && t.b_deg == 0.0, "left slope: A {} B {}", t.a_deg, t.b_deg);
    stands_along(&t, unit([0.0, -H, LEFT]));
    let t = tilt_from_face(&world, None, &[face(&world, [0.0, 0.0, 1.0])]).expect("underside");
    assert_eq!((t.a_deg.to_bits(), t.b_deg), (0.0_f64.to_bits(), 180.0), "the underside is A 0, B 180");
    stands_along(&t, [0.0, 0.0, -1.0]);
    // An end face looks along X: B alone.
    let t = tilt_from_face(&world, None, &[face(&world, [1.0, 0.0, 0.0])]).expect("an end");
    assert!(t.a_deg.abs() < TIGHT && (t.b_deg.abs() - 90.0).abs() < TIGHT, "an end: A {} B {}", t.a_deg, t.b_deg);
}

#[test]
fn a_turned_part_gives_a_face_that_needs_a_and_b_together() {
    let rot = quat_from_euler(0.0, 0.0, 30f64.to_radians());
    let world = doc(prism(), Some(Location { pos: Point3::new(7.0, -4.0, 2.0), rot }), None);
    let t = tilt_from_face(&world, None, &[face(&world, upper())]).expect("upper slope");
    let u = upper();
    let n = quat_rotate_point(rot, Point3::new(u[0], u[1], u[2]));
    assert!(t.a_deg.abs() > 1.0 && t.b_deg.abs() > 1.0, "both letters move: A {} B {}", t.a_deg, t.b_deg);
    stands_along(&t, [n.x, n.y, n.z]);
}

/// The normal is read in the frame the operation machines in: the setup
/// holds the parts turned, and the face's facets as the setup holds them
/// (`setup_align::facets_in`, the generators' read) give the same axis.
#[test]
fn the_setup_alignment_turns_the_normal_the_generators_read() {
    let held = Location { pos: Point3::new(4.0, 9.0, -6.0), rot: quat_from_euler(0.0, 90f64.to_radians(), 30f64.to_radians()) };
    let world = doc(prism(), None, Some(held));
    let g = face(&world, upper());
    let t = tilt_from_face(&world, Some("Setup1"), std::slice::from_ref(&g)).expect("upper slope");
    let FeatureSel::Face(id) = g.feature else { panic!("a face pick") };
    let f = features(&world).faces.iter().find(|f| f.id == id).cloned().expect("the face");
    let e = model::find_by_name(&world, "p").expect("p");
    let tris = setup_align::facets_in(&world, &e, Some("Setup1")).expect("facets");
    let tri = tris[f.facets[0] as usize];
    let n = (tri.b - tri.a).cross(tri.c - tri.a);
    stands_along(&t, unit([n.x, n.y, n.z]));
    let flat = doc(prism(), None, None);
    let plain = tilt_from_face(&flat, None, &[face(&flat, upper())]).expect("unturned");
    assert!(!close(plain.normal, t.normal), "the alignment turns the read");
}

fn refused(world: &World, g: GeoSel, needle: &str) {
    let e = tilt_from_face(world, None, &[g]).expect_err("refused");
    assert!(e.contains(needle), "wanted '{needle}' in: {e}");
}

#[test]
fn curved_degenerate_open_and_inside_out_picks_are_refused_by_name() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("c", cylinder(20.0, 10.0, 48)));
    let wall = feature::patches(&model::features_of(&world, &model::find_by_name(&world, "c").expect("c")).expect("f"))
        .first()
        .map(|p| p.id)
        .expect("the round wall");
    let e = tilt_from_face(&world, None, &[GeoSel { entity: "c".into(), feature: FeatureSel::Patch(wall) }]).expect_err("curved");
    assert!(e.contains("is curved"), "{e}");

    let block = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0));
    let mut sliver = block.facets.to_vec();
    sliver.push(Triangle::new(Point3::new(40.0, 0.0, 0.0), Point3::new(41.0, 1.0, 1.0), Point3::new(42.0, 2.0, 2.0)));
    let w = doc(Mesh::from_facets(sliver), None, None);
    let id = features(&w).faces.iter().find(|f| f.kind == feature::FaceKind::Degenerate).map(|f| f.id).expect("sliver");
    refused(&w, GeoSel { entity: "p".into(), feature: FeatureSel::Face(id) }, "is degenerate");

    // An open box: the top's two facets are gone, so no face has a known outside.
    let open: Vec<Triangle> = block.facets.iter().copied().filter(|t| !(t.a.z == 10.0 && t.b.z == 10.0 && t.c.z == 10.0)).collect();
    assert_eq!(open.len() + 2, block.facets.len());
    let w = doc(Mesh::from_facets(open), None, None);
    refused(&w, face(&w, [1.0, 0.0, 0.0]), "open body");

    let inverted = Mesh::from_facets(block.facets.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect());
    let w = doc(inverted, None, None);
    refused(&w, face(&w, [0.0, 0.0, 1.0]), "inside-out");

    // An edge sets no plane.
    let w = doc(prism(), None, None);
    let chain = feature::chains(&features(&w)).first().map(|c| c.id).expect("an edge");
    refused(&w, GeoSel { entity: "p".into(), feature: FeatureSel::Chain(chain) }, "is an edge");
}
