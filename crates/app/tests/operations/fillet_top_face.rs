//! #5890: a plain click picks the ONE face under the cursor - the flat top
//! of a plate with filleted edges alone, or one fillet - and a double-click
//! picks the tangent faces round it (the whole smooth band). Also pinned: a
//! Face operation is set up from a height with no face pick. Provenance: own
//! geometry test, no outside source. Lives in the `operations` suite (#3187).
//!
//! Gate map (#5890): covers app::pick::feature_graph, app::pick::feature_sel,
//! app::pick::feature_pick, geometry::feature (face_patches, tangent_patches).

use std::sync::Arc;

use camcraft_app::geometry::feature::{face_patches, features_of_facets, patch_rings, tangent_patches};
use camcraft_app::geometry::{Triangle, cylinder};
use camcraft_app::operation::{FeatureSel, HeightReference};
use camcraft_app::pick::{
    EdgeUnit, FeaturePick, PickBody, PickKinds, PickQuery, PickRay, PickTarget, Projection, pick_bodies, selection_of,
    tangent_selection,
};

use super::*;

const W: f64 = 40.0;
const H: f64 = 10.0;
const D: f64 = 40.0;
const R: f64 = 3.0;

/// Profile in (x, z), counter-clockwise, the two top corners rounded in
/// `seg` chords each.
fn profile(seg: usize) -> Vec<[f64; 2]> {
    let step = std::f64::consts::FRAC_PI_2 / seg as f64;
    let mut p = vec![[0.0, 0.0], [W, 0.0]];
    for k in 0..=seg {
        let a = k as f64 * step;
        p.push([W - R + R * a.cos(), H - R + R * a.sin()]);
    }
    for k in (0..=seg).rev() {
        let a = k as f64 * step;
        p.push([R - R * a.cos(), H - R + R * a.sin()]);
    }
    p
}

/// The profile extruded along +y, outward winding, flat end caps.
fn plate() -> Mesh {
    let p = profile(6);
    let n = p.len();
    let v = |i: usize, y: f64| Point3::new(p[i % n][0], y, p[i % n][1]);
    let mut t = Vec::new();
    for i in 0..n {
        t.push(Triangle::new(v(i, 0.0), v(i, D), v(i + 1, D)));
        t.push(Triangle::new(v(i, 0.0), v(i + 1, D), v(i + 1, 0.0)));
    }
    for k in 1..n - 1 {
        t.push(Triangle::new(v(0, 0.0), v(k, 0.0), v(k + 1, 0.0)));
        t.push(Triangle::new(v(0, D), v(k + 1, D), v(k, D)));
    }
    Mesh::from_facets(t)
}

fn body(tris: &Mesh) -> PickBody {
    PickBody::new("plate", Arc::clone(&tris.facets), Location::default())
}

fn ray(origin: [f64; 3], dir: [f64; 3]) -> PickQuery {
    PickQuery {
        ray: PickRay { origin, dir, projection: Projection::Ortho },
        radius: 0.2,
        radius_per_depth: 0.0,
        kinds: PickKinds::FACES,
        through: false,
    }
}

fn pick(b: &PickBody, q: &PickQuery) -> FeaturePick {
    pick_bodies(std::slice::from_ref(b), q).expect("a hit")
}

/// The welded face a pick lands on: its facet count.
fn facets_of(b: &PickBody, p: &FeaturePick) -> usize {
    let PickTarget::Face { face, .. } = p.target else { panic!("not a face: {p:?}") };
    b.graph.faces[face as usize].facets.len()
}

fn top(b: &PickBody) -> FeaturePick {
    pick(b, &ray([20.0, 20.0, 100.0], [0.0, 0.0, -1.0]))
}

fn fillet(b: &PickBody) -> FeaturePick {
    pick(b, &ray([W - 1.0, 20.0, 100.0], [0.0, 0.0, -1.0]))
}

#[test]
fn a_plain_click_on_the_flat_top_picks_the_top_alone() {
    let b = body(&plate());
    let p = top(&b);
    let sel = selection_of(&b.graph, &p, EdgeUnit::Chain);
    assert!(matches!(sel, Some(FeatureSel::Face(_))), "one flat face, got {sel:?}");
    assert_eq!(facets_of(&b, &p), 2, "the top's two triangles, not top + fillets + sides");
}

#[test]
fn a_plain_click_on_a_fillet_picks_that_one_fillet() {
    let b = body(&plate());
    let p = fillet(&b);
    let sel = selection_of(&b.graph, &p, EdgeUnit::Chain);
    assert!(matches!(sel, Some(FeatureSel::Patch(_))), "one curved face, got {sel:?}");
    assert_eq!(facets_of(&b, &p), 12, "its six chords, two triangles each - not the other fillet");
}

#[test]
fn a_double_click_picks_the_tangent_faces_round_the_flat() {
    let b = body(&plate());
    let f = features_of_facets(&plate().facets);
    let band = tangent_patches(&f);
    assert_eq!(band.len(), 1, "top, two fillets and two walls weld into one band");
    assert_eq!(band[0].faces.len(), 15, "1 top + 12 fillet strips + 2 walls");
    assert_eq!(face_patches(&f).len(), 2, "one single curved face for each fillet");
    for p in [top(&b), fillet(&b)] {
        let sel = tangent_selection(&b.graph, &p);
        assert_eq!(sel, Some(FeatureSel::Patch(band[0].id)), "the band, from the flat or from a fillet");
    }
    assert!(patch_rings(&f, band[0].id).is_some(), "the band resolves by id");
    for p in face_patches(&f) {
        assert!(patch_rings(&f, p.id).is_some(), "a single curved face resolves by id");
    }
}

#[test]
fn a_cylinder_wall_is_one_face_for_a_plain_click_and_a_double_click() {
    let b = body(&cylinder(20.0, 10.0, 48));
    let p = pick(&b, &ray([100.0, 0.0, 5.0], [-1.0, 0.0, 0.0]));
    let one = selection_of(&b.graph, &p, EdgeUnit::Chain);
    assert!(matches!(one, Some(FeatureSel::Patch(_))), "{one:?}");
    assert_eq!(tangent_selection(&b.graph, &p), one, "nothing tangent beyond the wall");
    assert_eq!(facets_of(&b, &p), 96, "the whole wall");
}

#[test]
fn a_face_stands_on_the_model_top_with_no_face_pick() {
    let world = new_world();
    let mut h = History::default();
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, ImportModel::from_mesh("part", plate()));
    let stock = SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 44.0, dz: 14.0 }, at(20.0, 20.0, 0.0));
    h.execute(&world, stock.expect("stock"));
    let mut p = face_params();
    if let OpParams::Face { cut_z, clearance_z, .. } = &mut p {
        *cut_z = Height::of(HeightReference::TopOfModel, 0.0);
        *clearance_z = Height::fixed(20.0);
    }
    h.execute(&world, CreateOperation::new(&world, "F1", "EM-0400-2FL", SrcRef::Stock, p).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "F1").expect("generate"));
    let path = cache(&world, "F1").expect("cached path").path;
    let cuts: Vec<_> = path.moves.iter().filter(|m| m.kind == camcraft_app::cl::MoveKind::Feed).collect();
    assert!(!cuts.is_empty(), "the Face cuts");
    assert!(cuts.iter().all(|m| (m.from.z - H).abs() < 1e-9), "every row at the model top {H}");
}
