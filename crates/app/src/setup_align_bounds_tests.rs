//! #5933: the part and solid bounds folded in place equal, bit for bit,
//! the bounds of the copied facets they replaced, for posed models,
//! with a fixture left out of the part.
//! Gate map: app::setup_align (models_aabb_in).
//! Provenance: our own tests over our own setup frame code.

use flecs_ecs::prelude::World;

use super::{alignment, bounds, facets_in, is_part, part_aabb_in, solid_aabb_in};
use crate::commands::{History, ImportModel};
use crate::geometry::{Aabb, Point3, cube};
use crate::model;
use crate::schema::Location;

/// The bounds as computed before #5933: every model's facets copied
/// into one list, then bounded.
fn copied(world: &World, declared: Option<&str>, parts_only: bool) -> Option<Aabb> {
    let tris: Vec<_> = model::model_entities(world)
        .into_iter()
        .filter(|(_, e)| !parts_only || !model::is_fixture(world, e))
        .filter_map(|(_, e)| facets_in(world, &e, declared))
        .flatten()
        .collect();
    bounds(tris.iter().flat_map(|t| [t.a, t.b, t.c]))
}

fn bits(b: Option<Aabb>) -> Option<[u64; 6]> {
    b.map(|b| [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z].map(f64::to_bits))
}

#[test]
fn the_folded_bounds_equal_the_copied_ones() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cube(Point3::new(-3.0, 1.0, 0.5), Point3::new(7.0, 4.0, 9.25))));
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::ZERO, Point3::new(2.0, 30.0, 1.0))));
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let a = model::find_by_name(&world, "a").expect("a");
    a.entity_view(&world).set(Location { pos: Point3::new(1.5, -2.0, 0.3), rot: [half, 0.0, half, 0.0] });
    let b = model::find_by_name(&world, "b").expect("b");
    b.entity_view(&world).set(Location { pos: Point3::new(-40.0, 0.0, -1.0), rot: [half, 0.0, 0.0, half] });
    assert!(alignment(&world, None).is_none(), "an unaligned document");
    assert!(is_part(&world, &a) && is_part(&world, &b));
    assert!(part_aabb_in(&world, None).is_some());
    assert_eq!(bits(part_aabb_in(&world, None)), bits(copied(&world, None, true)), "the part bounds");
    assert_eq!(bits(super::models_aabb_in(&world, None, super::Kept::Every, |_| true)), bits(copied(&world, None, false)), "every model");
    assert_eq!(bits(solid_aabb_in(&world, None)), bits(model::solid_world_aabb(&world)), "the solid bounds");
}

#[test]
fn an_empty_document_has_no_bounds() {
    let world = crate::world::new_world();
    assert!(part_aabb_in(&world, None).is_none());
    assert!(copied(&world, None, true).is_none());
}

/// The answer is kept for its inputs: asking again walks nothing; a new
/// pose or a new model walks once, and each answer equals the copy's.
#[test]
fn a_kept_answer_is_walked_once_per_input() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cube(Point3::ZERO, Point3::new(5.0, 5.0, 5.0))));
    let _ = part_aabb_in(&world, None);
    let w0 = super::memo::walks();
    for _ in 0..4 {
        assert_eq!(bits(part_aabb_in(&world, None)), bits(copied(&world, None, true)));
    }
    assert_eq!(super::memo::walks(), w0, "asking again walks nothing");
    let a = model::find_by_name(&world, "a").expect("a");
    a.entity_view(&world).set(Location { pos: Point3::new(0.0, 0.0, 12.0), ..Location::default() });
    assert_eq!(bits(part_aabb_in(&world, None)), bits(copied(&world, None, true)), "the moved part");
    let _ = part_aabb_in(&world, None);
    assert_eq!(super::memo::walks(), w0 + 1, "a new pose walks once");
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::ZERO, Point3::new(1.0, 90.0, 1.0))));
    assert_eq!(bits(part_aabb_in(&world, None)), bits(copied(&world, None, true)), "with a new model");
    let _ = part_aabb_in(&world, None);
    assert_eq!(super::memo::walks(), w0 + 2, "a new model walks once");

    let e0 = super::memo::entity_walks();
    for _ in 0..4 {
        assert_eq!(bits(super::entity_aabb_in(&world, &a, None)), bits(model::entity_world_aabb(&world, &a)));
    }
    assert_eq!(super::memo::entity_walks(), e0 + 1, "entity_aabb_in walks once per unchanged pose");
    a.entity_view(&world).set(Location { pos: Point3::new(0.0, 0.0, 24.0), ..Location::default() });
    assert_eq!(bits(super::entity_aabb_in(&world, &a, None)), bits(model::entity_world_aabb(&world, &a)));
    assert_eq!(super::memo::entity_walks(), e0 + 2, "entity_aabb_in re-walks when pose changes");
}

/// A tilted, moved part alignment and a mesh with non-finite vertices:
/// the kept answers equal the copy's, bit for bit, for the parts and for
/// every model, in the aligned setup and with no setup named.
#[test]
fn an_aligned_setup_and_a_nan_mesh_keep_the_copied_bits() {
    use crate::commands::{AlignPartToSetup, CreateSetup};
    use crate::geometry::Triangle;
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cube(Point3::new(-3.0, 1.0, 0.5), Point3::new(7.0, 4.0, 9.25))));
    h.execute(&world, ImportModel::from_mesh("odd", cube(Point3::ZERO, Point3::new(2.0, 2.0, 2.0))));
    let odd = model::find_by_name(&world, "odd").expect("odd");
    let mut tris: Vec<Triangle> = model::facets_of(&world, &odd).expect("facets").to_vec();
    let nan = Point3::new(f64::NAN, 1.0, f64::INFINITY);
    tris.push(Triangle::new(nan, Point3::new(-1e308, 4.0, 1.0), Point3::new(1.0, f64::NEG_INFINITY, 3.0)));
    model::set_facets(&world, &odd, tris.into());
    h.execute(&world, CreateSetup::new(&world, Some("S1"), None).expect("setup"));
    let n = (0.9_f64 * 0.9 + 0.3 * 0.3 + 0.2 * 0.2 + 0.25 * 0.25).sqrt();
    let tilt = Location { pos: Point3::new(4.0, -7.5, 12.0), rot: [0.9 / n, 0.3 / n, -0.2 / n, 0.25 / n] };
    h.execute(&world, AlignPartToSetup::new(&world, "S1", Some(tilt)).expect("align"));
    assert!(alignment(&world, Some("S1")).is_some(), "S1 is aligned");
    for declared in [Some("S1"), None] {
        for _ in 0..2 {
            assert_eq!(bits(part_aabb_in(&world, declared)), bits(copied(&world, declared, true)), "{declared:?}: the part");
            assert_eq!(
                bits(super::models_aabb_in(&world, declared, super::Kept::Every, |_| true)),
                bits(copied(&world, declared, false)),
                "{declared:?}: every model"
            );
            assert_eq!(bits(solid_aabb_in(&world, declared)), bits(copied(&world, declared, false)), "{declared:?}: the solid");
        }
    }
}

/// A released mesh leaves the kept answers: no allocation stays held.
#[test]
fn a_closed_document_frees_its_kept_meshes() {
    let weak = {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("gone", cube(Point3::ZERO, Point3::new(3.0, 3.0, 3.0))));
        assert!(part_aabb_in(&world, None).is_some());
        let e = model::find_by_name(&world, "gone").expect("gone");
        let w = std::sync::Arc::downgrade(&model::facets_of(&world, &e).expect("facets"));
        assert!(super::memo::holds(&w), "the answer is kept");
        drop((h, world));
        w
    };
    assert_eq!(weak.strong_count(), 0, "the document let go of the mesh");
    super::prune_bounds_memo();
    assert!(!super::memo::holds(&weak), "and no kept answer holds its allocation");
    // A new document prunes too.
    let world = crate::world::new_world();
    assert!(part_aabb_in(&world, None).is_none());
}

/// #6629: one entity's kept bounds leave with a closed document, without
/// a later bounds call.
#[test]
fn a_closed_document_frees_its_kept_entity_bounds() {
    let weak = {
        let world = crate::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("one_gone", cube(Point3::ZERO, Point3::new(3.0, 1.0, 2.0))));
        let e = model::find_by_name(&world, "one_gone").expect("one_gone");
        assert!(super::entity_aabb_in(&world, &e, None).is_some());
        let w = std::sync::Arc::downgrade(&model::facets_of(&world, &e).expect("facets"));
        assert!(super::memo::holds(&w), "the entity answer is kept");
        drop((h, world));
        w
    };
    assert_eq!(weak.strong_count(), 0, "the document let go of the mesh");
    crate::world::forget_closed_document();
    assert!(!super::memo::holds(&weak), "and no kept entity answer holds its allocation");
}
