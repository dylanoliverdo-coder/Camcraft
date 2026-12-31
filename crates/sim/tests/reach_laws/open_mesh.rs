//! Review of #9980 (#9327): a part with walls and no lids still has solid sections. A rapid in the stock over it is held, as over the closed part. The sections of walls with two sides can not be read, and that is said.
//!
//! Provenance: our own fixture; no vendor material.
//!
//! Gate map (#9327): covers camcraft_sim::verify (island_threshold, column_top, rapids).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// Four feeds beside the box, a feed down through its middle and along at Z -1,
/// up at rapid, and the rapid back at Z 5 (move 7).
fn moves() -> Vec<Move> {
    let p = Point3::new;
    let mut m: Vec<Move> = [8.0, 6.0, 4.0, 2.0].map(|z| Move::new(MoveKind::Feed, p(5.0, 5.0, z), p(95.0, 5.0, z), Some(500.0))).to_vec();
    m.push(Move::new(MoveKind::Feed, p(40.0, 50.0, 12.0), p(40.0, 50.0, -1.0), Some(500.0)));
    m.push(Move::new(MoveKind::Feed, p(40.0, 50.0, -1.0), p(60.0, 50.0, -1.0), Some(500.0)));
    m.push(Move::new(MoveKind::Rapid, p(60.0, 50.0, -1.0), p(60.0, 50.0, 5.0), None));
    m.push(Move::new(MoveKind::Rapid, p(60.0, 50.0, 5.0), p(42.0, 50.0, 5.0), None));
    m
}

fn judge(model: &[Triangle], mode: Mode) -> Vec<Warning> {
    let ring = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].map(|(x, y)| Point2::new(x, y));
    let region = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 30.0 };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&region),
        model: Some(model),
        tool: &tool,
        mode,
        stock_top_z: 10.0,
        clearance_z: 12.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..Default::default()
    };
    verify(&Toolpath { moves: moves(), ..Toolpath::default() }, &cx)
}

#[test]
fn a_rapid_in_the_stock_over_walls_without_lids_is_held() {
    let block = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 9.5)).facets;
    let walls: Vec<Triangle> = block.iter().filter(|t| t.normal().z.abs() < 0.5).copied().collect();
    assert_eq!(walls.len(), 8);
    for mode in [Mode::Area, Mode::Boundary, Mode::Engrave, Mode::Envelope] {
        let (open, closed) = (judge(&walls, mode), judge(&block, mode));
        assert!(open.contains(&Warning::RapidInStock { at: 7 }), "{mode:?}, walls alone: {open:?}");
        assert!(closed.contains(&Warning::RapidInStock { at: 7 }), "{mode:?}, the closed box: {closed:?}");
    }
}

/// The same walls with a second facet on the back of each one. In Carve law (c)
/// reads no plane, so only the search for the top of the part can name one that
/// can not be read: the halving reads Z 4 first. In Engrave law (c) can read the
/// planes too (#9814), and then the plane that it reads first is named.
#[test]
fn walls_with_two_sides_are_refused_in_carve_and_engrave() {
    let block = cube(Point3::new(20.0, 20.0, 0.0), Point3::new(80.0, 80.0, 9.5)).facets;
    let walls = block.iter().filter(|t| t.normal().z.abs() < 0.5);
    let two_sided: Vec<Triangle> = walls.flat_map(|t| [*t, Triangle::new(t.a, t.c, t.b)]).collect();
    assert_eq!(two_sided.len(), 16);
    let carve = judge(&two_sided, Mode::Carve);
    assert!(carve.contains(&Warning::SectionUnjudged { at: 2, z_mm: 4.0 }), "{carve:?}");
    let engrave = judge(&two_sided, Mode::Engrave);
    assert!(engrave.iter().any(|w| matches!(w, Warning::SectionUnjudged { .. })), "{engrave:?}");
}
