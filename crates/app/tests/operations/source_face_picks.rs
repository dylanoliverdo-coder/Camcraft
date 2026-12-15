//! #6582 review: what a click on a tangent source seam stores. Every tangent
//! seam of `filleted_block` (STEP and `.sc`), in every edge unit, stores a
//! selection that `check_pickable` accepts and that the names table names:
//! a unit that would run on into the facet seams of a fan falls back to
//! the next narrower one (Chain, Run, Segment). A unit that is already a
//! feature chain keeps its id, with a record or without one. Two coplanar
//! source faces (a split cap), or two a lattice step from coplanar, meet on
//! no edge, as the wire draws them.
//! Provenance: our own pins over our own fixtures; no vendor material.
//!
//! Gate map (#6582): covers app::pick::feature_sel (edge_selection),
//! app::pick::names (feature_names_of), app::pick::feature_graph.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::feature::NameKind;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{self, EdgeUnit, FeaturePick, PickTarget, check_pickable, selection_of};
use flecs_ecs::prelude::World;

use super::source_face_edges::{cylinder_with, graph, import, seams_of, world_with};

const UNITS: [EdgeUnit; 3] = [EdgeUnit::Chain, EdgeUnit::Run, EdgeUnit::Segment];

/// What a pick of topology edge `edge` stores in `unit`.
fn stored(world: &World, edge: u32, unit: EdgeUnit) -> Option<FeatureSel> {
    let pick = FeaturePick { entity: "part".into(), target: PickTarget::Edge { edge }, at: [0.0; 3], surface: None };
    selection_of(&graph(world), &pick, unit)
}

#[test]
fn every_tangent_seam_in_every_unit_stores_a_pickable_named_selection() {
    for file in ["filleted_block.step", "filleted_block.sc"] {
        let (world, _h) = world_with(import(file));
        let e = model::find_by_name(&world, "part").expect("part");
        let names = pick::feature_names_of(&world, &e).expect("names");
        let mut bad = Vec::new();
        for seam in seams_of(&world) {
            for unit in UNITS {
                let Some(FeatureSel::Chain(id)) = stored(&world, seam, unit) else {
                    bad.push(format!("{seam} {unit:?}: no chain"));
                    continue;
                };
                let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(id) };
                if let Err(why) = check_pickable(&world, &pick) {
                    bad.push(format!("{seam} {unit:?}: {why}"));
                }
                if names.get(NameKind::Chain, id).is_none() {
                    bad.push(format!("{seam} {unit:?}: unnamed"));
                }
            }
        }
        assert!(bad.is_empty(), "{file}: {} bad picks, first {:?}", bad.len(), bad.first());
    }
}

#[test]
fn a_unit_that_is_already_a_feature_chain_keeps_its_id() {
    let step = import("filleted_block.step");
    let bare = ImportModel::from_mesh("part", step.mesh.clone());
    for cmd in [step, import("filleted_block.sc"), bare] {
        let (world, _h) = world_with(cmd);
        let g = graph(&world);
        for &edge in &g.edges {
            for (unit, list) in [(EdgeUnit::Chain, g.chains()), (EdgeUnit::Run, g.runs())] {
                let Some(c) = list.iter().find(|c| c.edges.contains(&edge)) else { continue };
                if pick::is_feature_chain(&g, c) {
                    assert_eq!(stored(&world, edge, unit), Some(FeatureSel::Chain(c.id)), "edge {edge} {unit:?}");
                }
            }
        }
    }
}

#[test]
fn two_coplanar_source_faces_meet_on_no_edge() {
    let (world, _h) = world_with(cylinder_with(false, true));
    assert_eq!(graph(&world).edges.len(), 96, "a cap split in two coplanar halves adds no edge to the two rims");
}

/// A 100 mm square of two source faces, its far corner lifted by `lift` mm.
fn square(lift: f64) -> ImportModel {
    use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let tris = vec![
        Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 0.0, 0.0), p(100.0, 100.0, 0.0)),
        Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 100.0, 0.0), p(0.0, 100.0, lift)),
    ];
    let names = (0..2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    let mut cmd = ImportModel::from_mesh("part", Mesh::from_facets(tris));
    cmd.source_faces = SourceFaces::from_tri_face(&[0, 1], names).map(std::sync::Arc::new);
    cmd
}

#[test]
fn a_seam_between_two_near_coplanar_source_faces_is_no_edge_but_a_shallow_bend_is() {
    // One lattice step (1 um) over 141 mm: two planes to the topology, so a
    // topology edge, but coplanar to the split rule - as the wire draws it.
    let (flat, _h) = world_with(square(0.001));
    assert_eq!(graph(&flat).features.edges.len(), 5, "the topology has the seam");
    assert_eq!(graph(&flat).edges.len(), 4, "the outline only");
    let (bent, _h2) = world_with(square(5.0));
    assert_eq!(graph(&bent).edges.len(), 5, "a 3-degree bend between two source faces is an edge");
}
