//! #9229: a V-Carve of a picked recess, with a sharp V-bit and with a second
//! part beside the picks. The other rows of that issue are in
//! `vcarve_stock_picks`.
//!
//! Provenance: our own blocks, built in code; no vendor material.
//!
//! Gate map (#9229): covers app::operation::vcarve_stock.

use super::vcarve_stock_picks::{copy_job, posts, stock_name, with_draft};
use super::vcarve_whole_model::{VBIT, carve_from, grid, letter_rim, refused_in};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// The edges of the letter in the stock, 1 mm deep, with walls of `deg`.
fn letter(deg: f64) -> (World, History, SrcRef) {
    let (world, h) = copy_job(with_draft(grid(&[(2, 2)], 9.0, 10.0), 9.0, 1.0 / deg.to_radians().tan()));
    let rim = SrcRef::Selection(letter_rim(&world, &stock_name(&world), 10.0));
    (world, h, rim)
}

/// The flank of a V-bit of 60 degrees is 60 degrees from flat.
#[test]
fn a_sharp_v_bit_carves_only_walls_as_steep_as_its_flank() {
    let sharp = |deg: f64, tag: &str| {
        let (world, mut h, rim) = letter(deg);
        let mut t = catalog().into_iter().find(|(n, _)| *n == VBIT).map(|(_, t)| t).expect("catalog");
        t.tip_angle = 60.0;
        h.execute(&world, AddTool::new(&world, "V60", t).expect("tool"));
        h.execute(&world, CreateOperation::new(&world, "V", "V60", rim, carve_from(10.0, 9.0)).expect("create"));
        let made = GenerateOperation::new(&world, "V").map_err(|e| e.to_string())?;
        h.execute(&world, made);
        let out = std::env::temp_dir().join(format!("camcraft-9229-{tag}-{}.nc", std::process::id()));
        let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
        let _ = std::fs::remove_file(&out);
        posted
    };
    for (deg, tag) in [(75.0, "sharp-75"), (60.0, "sharp-60")] {
        assert_eq!(sharp(deg, tag), Ok(()), "{tag}");
    }
    let why = sharp(50.0, "sharp-50").expect_err("the flank cuts the wall");
    assert!(why.contains("would cut up to 0.31 mm into it"), "{why}");
    // The V-bit of 90 degrees follows that wall.
    let (world, mut h, rim) = letter(50.0);
    posts(&world, &mut h, rim, carve_from(10.0, 9.0), "wide-50");
}

/// A block from X 22.5 to 24.5, on the land beside the letter.
fn block(high: f64) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (x0, x1, y0, y1, z0) = (22.5, 24.5, -2.0, 2.0, 10.0);
    let c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let mut f = vec![
        Triangle::new(p(x0, y0, high), p(x1, y0, high), p(x1, y1, high)),
        Triangle::new(p(x0, y0, high), p(x1, y1, high), p(x0, y1, high)),
        Triangle::new(p(x0, y0, z0), p(x1, y1, z0), p(x1, y0, z0)),
        Triangle::new(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0)),
    ];
    for k in 0..4 {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        f.push(Triangle::new(p(a.0, a.1, z0), p(b.0, b.1, z0), p(b.0, b.1, high)));
        f.push(Triangle::new(p(a.0, a.1, z0), p(b.0, b.1, high), p(a.0, a.1, high)));
    }
    f
}

/// The block is a part of its own, 0.5 mm beside the picked letter: no point of
/// it is in the picked area.
#[test]
fn a_second_part_over_top_beside_the_picks_is_refused() {
    let with = |high: f64| {
        let (world, mut h, rim) = letter(60.0);
        h.execute(&world, ImportModel::from_mesh("second", Mesh::from_facets(block(high))));
        (world, h, rim)
    };
    let (world, h, rim) = with(12.0);
    let words = "beside the picked area, and the flank of the V-bit would cut up to 1.50 mm into it";
    refused_in(&world, h, rim, carve_from(10.0, 9.0), words, "second-beside");
    // Under the flank it is not cut, and the V-Carve generates. It does not post
    // here: the stock is a copy of the first part, so it has no material for the
    // block, and the post reads that as a cut.
    let (world, mut h, rim) = with(10.3);
    h.execute(&world, CreateOperation::new(&world, "V", VBIT, rim, carve_from(10.0, 9.0)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "V").expect("the flank is over the block"));
}
