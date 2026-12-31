//! #9252: the stock of Setup1 is a model whose mesh is not closed. The areas
//! of its facets add up to a full block, because a facet that is there two
//! times replaces a missing one, or because the hole is small. The block that
//! Setup2 states is not proved to be inside such a stock, so the post is held.
//! A closed block stays free, also with a T-vertex on an edge.
//!
//! Provenance: the jobs of the issue, our own synthetic meshes; no vendor
//! material.
//!
//! Gate map (#9252): covers app::setup_stock_stated, app::pick (winding),
//! app::posting.

use camcraft_app::commands::DeleteEntity;

use super::*;

/// The corner of a facet.
type P = [f64; 3];

fn tri(a: P, b: P, c: P) -> Triangle {
    let p = |[x, y, z]: P| Point3::new(x, y, z);
    Triangle::new(p(a), p(b), p(c))
}

/// The rectangle X `x`, Y `y` at Z `z`, seen from +Z.
fn flat((x0, x1): (f64, f64), (y0, y1): (f64, f64), z: f64) -> [Triangle; 2] {
    let (a, b, c, d) = ([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]);
    [tri(a, b, c), tri(a, c, d)]
}

/// The block from `lo` to `hi` with no top.
fn no_top(lo: P, hi: P) -> Vec<Triangle> {
    let whole = cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    let below = |f: &&Triangle| [f.a, f.b, f.c].iter().any(|p| p.z < hi[2]);
    whole.facets.iter().filter(below).copied().collect()
}

/// `no_top` of the block of 80 x 80 x 30 of [`job`], and `top`.
fn eighty(top: impl IntoIterator<Item = Triangle>) -> Vec<Triangle> {
    no_top([-40.0, -40.0, 0.0], [40.0, 40.0, 30.0]).into_iter().chain(top).collect()
}

/// The block X 0..1000, Y 0..1000, Z 0..30 with the hole `x`, `y` in its top.
/// The top has a facet on each corner of the block, and no facet has a corner
/// on the side of a different one.
fn holed((x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Vec<Triangle> {
    let s = 1000.0;
    let out = [[0.0, 0.0, 30.0], [s, 0.0, 30.0], [s, s, 30.0], [0.0, s, 30.0]];
    let inn = [[x0, y0, 30.0], [x1, y0, 30.0], [x1, y1, 30.0], [x0, y1, 30.0]];
    let ring = (0..4).flat_map(|i| {
        let k = (i + 1) % 4;
        [tri(out[i], out[k], inn[k]), tri(out[i], inn[k], inn[i])]
    });
    no_top([0.0; 3], [s, s, 30.0]).into_iter().chain(ring).collect()
}

fn inward(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// Setup1 takes the model `facets` as its stock.
fn blank(j: &mut Job, facets: Vec<Triangle>) {
    j.h.execute(&j.world, ImportModel::from_mesh("blank", Mesh { facets: facets.into(), solids: Default::default() }));
    set_stock(&j.world, &mut j.h, "Setup1", StockShape::FromModel { source: "blank".into() }, 0.0);
}

/// The top of the block of 80 x 80 with a corner in the middle of its edge at
/// Y-40, `off` beside that edge. The side below keeps its long edge.
fn t_vertex(off: f64) -> Vec<Triangle> {
    let (a, b, c, d, m) = ([-40.0, -40.0, 30.0], [40.0, -40.0, 30.0], [40.0, 40.0, 30.0], [-40.0, 40.0, 30.0], [0.0, -40.0 + off, 30.0]);
    eighty([tri(a, m, d), tri(m, b, c), tri(m, c, d)])
}

#[test]
fn a_model_stock_that_is_not_closed_is_not_a_full_block() {
    let block = sized(80.0, 80.0, 30.0);
    let [one, two] = flat((-40.0, 40.0), (-40.0, 40.0), 30.0);
    for (what, facets, held) in [
        ("a closed block", eighty([one, two]), false),
        ("one facet two times, its neighbour missing", eighty([one, one]), true),
        ("the other facet two times", eighty([two, two]), true),
        ("the same, all facets inward", inward(&eighty([one, one])), true),
        ("one facet missing", eighty([one]), true),
        ("a T-vertex on an edge of the top", t_vertex(0.0), false),
        ("the same, all facets inward", inward(&t_vertex(0.0)), false),
        ("a T-vertex 0.00005 mm beside the edge", t_vertex(5e-5), false),
    ] {
        let mut j = job(block.clone(), true, block.clone(), 0.0, None, SMALL);
        blank(&mut j, facets);
        assert_eq!(j.lines().len(), usize::from(held), "{what}: {:?}", j.lines());
    }
}

/// The hole is too small for the areas to show it.
#[test]
fn a_model_stock_with_a_small_hole_is_not_a_full_block() {
    let block = sized(1000.0, 1000.0, 30.0);
    let mid = (500.0, 500.0);
    let corners = no_top([0.0; 3], [1000.0, 1000.0, 30.0]);
    let closed: Vec<_> = corners.into_iter().chain(flat((0.0, 1000.0), (0.0, 1000.0), 30.0)).collect();
    for (what, facets, held) in [
        ("a closed block", closed, false),
        ("a hole that is closed to a point", holed(mid, mid), false),
        ("a hole of 0.5 x 0.5", holed((499.75, 500.25), (499.75, 500.25)), true),
        ("a hole of 0.05 x 0.05", holed((499.975, 500.025), (499.975, 500.025)), true),
        ("a slit of 0.002 x 400", holed((499.999, 500.001), (300.0, 700.0)), true),
    ] {
        let mut j = job(block.clone(), true, block.clone(), 0.0, None, SMALL);
        blank(&mut j, facets);
        // The model has its corner at X0 Y0, so the stated block goes there too.
        j.h.execute(&j.world, ActivateSetup::new(&j.world, Some("Setup2")).expect("activate"));
        let at = Location { pos: Point3::new(500.0, 500.0, 0.0), ..Default::default() };
        j.h.execute(&j.world, SetStock::new(&j.world, block.clone(), at).expect("stock"));
        assert_eq!(j.lines().len(), usize::from(held), "{what}: {:?}", j.lines());
    }
}

/// The job that posted `G00 X25. Y-5. Z13.5` through the block of Setup2: a
/// part of the top is there two times, and the part at X10..40 is missing.
#[test]
fn a_rapid_through_the_block_beside_an_open_top_does_not_post() {
    let block = sized(80.0, 80.0, 30.0);
    let mut j = Job::new(block.clone());
    let strip = |a: f64, b: f64| flat((a, b), (-40.0, 40.0), 30.0);
    blank(&mut j, eighty([strip(-40.0, -20.0), strip(-20.0, 10.0), strip(-20.0, 10.0)].concat()));
    j.h.execute(&j.world, DeleteEntity::new(&j.world, "blank").expect("delete"));
    j.face("Setup1", "Face1", 28.0);
    j.own("Setup2", "Setup1", block, 0.0);
    j.own("Setup3", "Setup2", sized(50.0, 80.0, 12.0), 0.0);
    let at = Location { pos: Point3::new(-15.0, 0.0, 0.0), ..Default::default() };
    j.h.execute(&j.world, SetStock::new(&j.world, sized(50.0, 80.0, 12.0), at).expect("stock"));
    drill_at(&mut j, "Drill1", 32.0, &[(25.0, -30.0)]);
    drill_at(&mut j, "Drill2", 13.5, &[(25.0, -30.0), (25.0, -5.0)]);

    let posted = j.post();
    let lines = j.lines();
    assert_eq!(lines.len(), 1, "{lines:?}, post {posted:?}");
    assert!(lines[0].contains("a model that is not a plain full block"), "{lines:?}");
    let why = posted.expect_err("the block of Setup2 stands at X25 Y-5");
    assert!(why.contains("the simulation does not have that material"), "{why}");
}

/// A Drill in Setup3 from Z12 with the clearance `clearance`.
fn drill_at(j: &mut Job, name: &str, clearance: f64, at: &[(f64, f64)]) {
    j.drill("Setup3", name, 12.0);
    let hole = |&(x, y): &(f64, f64)| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: 12.0, floor_z: 8.0, through: false, stepped: false };
    let op = camcraft_app::model::find_by_name(&j.world, name).expect("drill");
    let mut params = camcraft_app::model::operation_of(&j.world, &op).expect("operation").params;
    if let OpParams::Drill { clearance_z, holes, .. } = &mut params {
        *clearance_z = Height::fixed(clearance);
        *holes = at.iter().map(hole).collect();
    }
    let edit = camcraft_app::commands::EditOperationParams::new(&j.world, name, params).expect("edit");
    j.h.execute(&j.world, edit);
}
