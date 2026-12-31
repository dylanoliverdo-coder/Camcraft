//! #6858 review: the Chamfer's side arrows belong to the Chamfer's own
//! picks. While another collector owns the drawn picks (the Setups face
//! picker), the open Chamfer draws no arrows on them.
//!
//! Provenance: our own display law; no vendor material consulted.

use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};

use super::tests::{self, chamfer_state};
use super::*;

fn layer(name: &str) -> GeoSel {
    GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(name.into()) }
}

#[test]
fn a_setup_collector_owning_the_drawn_picks_gets_no_chamfer_arrows() {
    let mut st = chamfer_state("bore");
    assert!(!strokes(&st).is_empty(), "the Chamfer's own bore carries arrows");
    // The Setups face picker collects while the Chamfer stays open.
    crate::plane_pick::arm(&mut st, "Setup1");
    st.plane_pick.as_mut().expect("armed").picks.push(layer("outer"));
    assert_eq!(crate::interact::shown_picks(&st), vec![layer("outer")], "the collector's pick is the drawn one");
    assert!(strokes(&st).is_empty(), "an unrelated ring carries no arrows of this Chamfer");
    let mut marks = 0;
    for_each_mark(&st, 1.5, |_, _, _| marks += 1);
    assert_eq!(marks, 0, "and nothing is painted");
    // The collector ends: the Chamfer's own picks draw again.
    crate::plane_pick::disarm(&mut st);
    assert!(!strokes(&st).is_empty(), "the bore's arrows return");
}

/// The plate's top face as a pick: its loops are the outer edge and the bore.
fn top_face(st: &State) -> Vec<GeoSel> {
    let e = model::find_by_name(&st.world, "part").expect("part");
    let f = model::features_of(&st.world, &e).expect("features");
    let face = f
        .faces
        .iter()
        .find(|face| {
            !face.loops.is_empty()
                && face.loops.iter().all(|l| l.verts.iter().all(|&v| f.verts.get(v as usize).is_some_and(|p| (p[2] - tests::TOP).abs() < 1e-9)))
        })
        .expect("the top face");
    vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(face.id) }]
}

/// A plate with a ROUND outer edge, so the outer edge is one closed chain
/// (a square outline comes as four open runs), and the same bore.
fn round_plate() -> Mesh {
    use camcraft_app::geometry::{Point3, Triangle};
    let ang = |k: usize| std::f64::consts::TAU * (k % 32) as f64 / 32.0;
    let ring = |k: usize, r: f64, z: f64| Point3::new(tests::CX + r * ang(k).cos(), tests::CY + r * ang(k).sin(), z);
    let mut f = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    let (ro, ri, top) = (15.0, tests::R, tests::TOP);
    for k in 0..32 {
        let n = k + 1;
        quad(ring(k, ro, top), ring(n, ro, top), ring(n, ri, top), ring(k, ri, top));
        quad(ring(k, ri, 0.0), ring(n, ri, 0.0), ring(n, ro, 0.0), ring(k, ro, 0.0));
        quad(ring(k, ro, 0.0), ring(n, ro, 0.0), ring(n, ro, top), ring(k, ro, top));
        quad(ring(k, ri, top), ring(n, ri, top), ring(n, ri, 0.0), ring(k, ri, 0.0));
    }
    Mesh::from_facets(f)
}

/// The round plate's rings at `z` as chain picks (outer edge and bore).
fn round_chains(st: &State, z: f64) -> Vec<GeoSel> {
    use camcraft_app::geometry::feature;
    let e = model::find_by_name(&st.world, "round").expect("round");
    let f = model::features_of(&st.world, &e).expect("features");
    feature::chains(&f)
        .into_iter()
        .filter(|c| c.closed && feature::chain_points(&f, c).iter().all(|p| (p[2] - z).abs() < 1e-9))
        .map(|c| GeoSel { entity: "round".into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

fn pick(st: &mut State, items: Vec<GeoSel>) {
    st.pending.push_back(crate::state::CommandKind::SetOperationGeometry { name: "Chamfer1".into(), items });
    st.drain_actions();
    st.sync_ops_ui();
}

/// The arrows of the open Chamfer split into the bore's and the outer
/// edge's, each as (in, out) counts around the plate's centre.
fn split(st: &State) -> ((usize, usize), (usize, usize)) {
    let strokes = strokes(st);
    let centre = [tests::CX, tests::CY];
    let (bore, outer): (Vec<_>, Vec<_>) = strokes.chunks(3).partition(|c| (c[0].0[0] - centre[0]).hypot(c[0].0[1] - centre[1]) < tests::R + 1.0);
    (tests::into_and_out(&bore.concat(), centre), tests::into_and_out(&outer.concat(), centre))
}

/// The region side decides: Inside points into the outer edge and out of
/// the hole, Outside the other way round - one rule from the generator's
/// own region, whatever the level of each ring.
fn assert_region_arrows(st: &State, why: &str) {
    let side = tests::side_of(st).unwrap_or_else(|| panic!("{why}: Auto resolves a side for the annulus"));
    let ((b_in, b_out), (o_in, o_out)) = split(st);
    assert!(b_in + b_out > 0 && o_in + o_out > 0, "{why}: both rings carry arrows");
    if side {
        assert!(o_in > 0 && o_out == 0, "{why}: region Inside: the outer edge points in ({o_in} in, {o_out} out)");
        assert!(b_out > 0 && b_in == 0, "{why}: region Inside: the bore points out of the hole ({b_in} in, {b_out} out)");
    } else {
        assert!(o_out > 0 && o_in == 0, "{why}: region Outside: the outer edge points out ({o_in} in, {o_out} out)");
        assert!(b_in > 0 && b_out == 0, "{why}: region Outside: the bore points into the hole ({b_in} in, {b_out} out)");
    }
}

/// The top face (outer edge and bore as its two loops).
#[test]
fn an_annulus_face_turns_the_bore_arrows_with_the_hole() {
    let mut st = tests::model_state(false);
    let face = top_face(&st);
    pick(&mut st, face);
    assert_region_arrows(&st, "face pick");
}

/// The same annulus as two separate closed chains.
#[test]
fn an_annulus_of_two_chains_turns_the_bore_arrows_with_the_hole() {
    let mut st = tests::model_state(false);
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("round", round_plate()));
    let rings = round_chains(&st, tests::TOP);
    assert_eq!(rings.len(), 2, "an outer edge and a bore");
    pick(&mut st, rings);
    assert_region_arrows(&st, "chain pick");
}

/// The generator ignores the level of a ring: the plate's top outer edge
/// and the bottom rim of the through bore make the same annulus.
#[test]
fn rings_at_different_levels_nest_as_the_generator_reads_them() {
    let mut st = tests::model_state(false);
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("round", round_plate()));
    let top = round_chains(&st, tests::TOP);
    let bottom = round_chains(&st, 0.0);
    assert!(top.len() == 2 && bottom.len() == 2, "two chains at each level");
    // The chain at the larger radius is the outer edge: find it by its first point.
    let radius = |g: &GeoSel| {
        let e = model::find_by_name(&st.world, "round").expect("round");
        let f = model::features_of(&st.world, &e).expect("features");
        let FeatureSel::Chain(id) = g.feature else { return 0.0 };
        let c = model::resolve_chain(&f, id).expect("chain");
        let p = camcraft_app::geometry::feature::chain_points(&f, &c)[0];
        (p[0] - tests::CX).hypot(p[1] - tests::CY)
    };
    let outer_top = top.iter().max_by(|a, b| radius(a).total_cmp(&radius(b))).cloned().expect("outer");
    let bore_bottom = bottom.iter().min_by(|a, b| radius(a).total_cmp(&radius(b))).cloned().expect("bore");
    pick(&mut st, vec![outer_top, bore_bottom]);
    assert_region_arrows(&st, "top edge + bottom rim");
}

/// Rings the generator fuses (two overlapping squares) carry arrows on the
/// fused outline only; the edges inside the union get none.
#[test]
fn overlapping_rings_draw_on_the_fused_outline_only() {
    let sq = |x: f64, y: f64| vec![[x, y, 0.0], [x + 20.0, y, 0.0], [x + 20.0, y + 20.0, 0.0], [x, y + 20.0, 0.0]];
    let hl = ResolvedHighlights {
        id: 1,
        polylines: [sq(0.0, 0.0), sq(10.0, 5.0)].into_iter().map(|pts| crate::pick_highlight::WorldPolyline { pts, closed: true }).collect(),
        vertices: Vec::new(),
    };
    let strokes = build_of(&hl, true);
    assert!(!strokes.is_empty());
    // Every arrow foot stands on the union's outline, not inside the union.
    let region = ring_region(&hl);
    for (foot, _) in strokes.iter().step_by(3) {
        let (px, py) = (foot[0], foot[1]);
        let probe = |dx: f64, dy: f64| region.contains(camcraft_app::geo2d::Point2::new(px + dx, py + dy));
        assert!(probe(0.05, 0.0) != probe(-0.05, 0.0) || probe(0.0, 0.05) != probe(0.0, -0.05), "foot ({px}, {py}) is on a fused-away edge");
    }
}
