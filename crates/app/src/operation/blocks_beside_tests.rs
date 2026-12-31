//! #9377: which form of the stock stands for the block of another folder. The solid is a round prism along Z, so along X+Y the box round
//! it is higher than it is. Provenance: our own synthetic fixtures, specced from the reviews of the PR of the issue.

use super::*;
use crate::commands::{ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::operation::{Height, OpParams, OpType, seed_params};
use crate::schema::{Location, PatternKind};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

const R: f64 = 25.0;

/// A closed prism of 4 * `n` - 4 facets: `n` corners on the circle of radius [`R`], one of them along X+Y, and Z0 to Z30.
fn prism(n: usize) -> Vec<Triangle> {
    let at = |i: usize, z: f64| {
        let (s, c) = (std::f64::consts::FRAC_PI_4 + std::f64::consts::TAU * (i % n) as f64 / n as f64).sin_cos();
        Point3::new(R * c, R * s, z)
    };
    let sides = (0..n).flat_map(|i| {
        let (a, b, c, d) = (at(i, 0.0), at(i + 1, 0.0), at(i + 1, 30.0), at(i, 30.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    });
    let ends = (1..n - 1).flat_map(|i| [Triangle::new(at(0, 0.0), at(i + 1, 0.0), at(i, 0.0)), Triangle::new(at(0, 30.0), at(i, 30.0), at(i + 1, 30.0))]);
    sides.chain(ends).collect()
}

/// "Out" is in no folder. "In" has a second copy `apart` along X. The stock is the model "blank", a prism of 36 corners.
fn world(apart: f64) -> World {
    world_in(apart, None)
}

/// [`world`], in a setup of this name.
fn world_in(apart: f64, setup: Option<&str>) -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    if setup.is_some() {
        h.execute(&w, CreateSetup::new(&w, setup, None).expect("setup"));
    }
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
    h.execute(&w, AddTool::new(&w, "EM8", mill).expect("tool"));
    h.execute(&w, ImportModel::from_mesh("blank", crate::geometry::Mesh { facets: prism(36).into(), ..crate::geometry::Mesh::new() }));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    let mut face = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { cut_z, clearance_z, .. } = &mut face {
        (*cut_z, *clearance_z) = (Height::fixed(29.0), Height::fixed(50.0));
    }
    for name in ["In", "Out"] {
        h.execute(&w, CreateOperation::new(&w, name, "EM8", SrcRef::Stock, face.clone()).expect("operation"));
    }
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: apart };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["In".to_owned()]).expect("folder"));
    h.execute(&w, GenerateOperation::new(&w, "In").expect("path"));
    w
}

/// How far the block at `apart` goes along X+Y from its own middle; none where no block counts.
fn reach(points: &[Point3], apart: f64) -> Option<f64> {
    let far = points.iter().map(|p| (p.x - apart + p.y) * std::f64::consts::FRAC_1_SQRT_2).fold(f64::NEG_INFINITY, f64::max);
    far.is_finite().then_some((far * 1e6).round() / 1e6)
}

fn box_reach() -> f64 {
    (R * std::f64::consts::SQRT_2 * 1e6).round() / 1e6
}

/// With one place the last mesh that is read has [`MOST_FACETS`] facets. The next one is the box round it, which is higher: the block
/// counts on the two sides of the limit.
#[test]
fn the_block_counts_on_the_two_sides_of_the_facet_limit() {
    let corners = MOST_FACETS / 4 + 1;
    let size = (Point3::new(-R, -R, 0.0), Point3::new(R, R, 30.0));
    let read = |w: &World, n: usize, apart: f64| {
        let mesh = prism(n);
        (mesh.len(), reach(&points(w, "Out", None, Some(&(mesh, size))).expect("the blocks"), apart))
    };
    let w = world(90.0);
    assert_eq!(read(&w, corners, 90.0), (MOST_FACETS, Some(R)), "the last mesh that is read");
    assert_eq!(read(&w, corners + 1, 90.0), (MOST_FACETS + 4, Some(box_reach())), "the box");
    // A copy on the first block. Over the limit nothing proves it.
    let w = world(10.0);
    assert_eq!(read(&w, 36, 10.0).1, None);
    assert_eq!(read(&w, corners + 1, 10.0).1, Some(box_reach()));
}

/// The model of the stock changes after the stock took it, so the error of its mesh is not known.
#[test]
fn a_stock_of_unknown_fidelity_is_its_box_and_proves_no_plate() {
    // The corners of the prism nearest to X are 5 degrees from it, so its box is a little inside the box of the circle.
    let boxed = Some((R * 5.0_f64.to_radians().cos() * std::f64::consts::SQRT_2 * 1e6).round() / 1e6);
    for (apart, known, unknown) in [(90.0, Some(R), boxed), (10.0, None, boxed)] {
        let w = world(apart);
        let read = || reach(&points(&w, "Out", None, None).expect("the blocks"), apart);
        assert!(crate::model_fidelity::stock_fidelity_known(&w, None));
        assert_eq!(read(), known, "{apart}: known");
        let blank = crate::model::find_by_name(&w, "blank").expect("the model");
        crate::model::set_facets(&w, &blank, prism(40).into());
        assert!(!crate::model_fidelity::stock_fidelity_known(&w, None));
        assert_eq!(read(), unknown, "{apart}: unknown");
    }
}

/// An earlier setup cut the first block down to a small box. The block beside it is the uncut stock: its mesh, or the box round it where
/// the error of the mesh is not known.
#[test]
fn a_block_beside_a_cut_one_is_the_uncut_stock() {
    let w = world_in(90.0, Some("First"));
    let mut h = History::default();
    h.execute(&w, CreateSetup::new(&w, Some("Second"), Some("First")).expect("setup"));
    h.execute(&w, SetSetupStockSource::new(&w, "Second", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Second")).expect("activate"));
    let mut face = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { cut_z, clearance_z, .. } = &mut face {
        (*cut_z, *clearance_z) = (Height::fixed(28.0), Height::fixed(50.0));
    }
    h.execute(&w, CreateOperation::new(&w, "Behind", "EM8", SrcRef::Stock, face).expect("operation"));
    let left = (Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0));
    let cut = (crate::geometry::cube(left.0, left.1).facets.to_vec(), left);
    let read = || reach(&points(&w, "Behind", Some("Second"), Some(&cut)).expect("the blocks"), 90.0);
    assert!(crate::rest::carried_solids(&w, "Behind", Some("Second")).expect("the chain").is_some(), "the stock is carried");
    assert_eq!(read(), Some(R), "the mesh");
    let blank = crate::model::find_by_name(&w, "blank").expect("the model");
    crate::model::set_facets(&w, &blank, prism(40).into());
    let boxed = (R * 5.0_f64.to_radians().cos() * std::f64::consts::SQRT_2 * 1e6).round() / 1e6;
    assert_eq!(read(), Some(boxed), "the box");
}
