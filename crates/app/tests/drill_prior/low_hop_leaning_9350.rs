//! #9350: the low hop of #9001 along a stock that does not stand square to the tool. Its widest line is lower than its top and
//! can be between two of the slices that its outline is joined from, so a holder under that line went through metal and posted.
//! Provenance: our own synthetic fixtures; the job of the issue.

use camcraft_app::geometry::{Mesh, Triangle, cube};
use camcraft_app::schema::Location;

use super::*;

/// Setup1 is active, with `shape` as its own stock, turned about X and moved so that its widest line is at Z26: the holder
/// starts at Z24, 2 mm under it.
fn leaning(shape: StockShape, about_x: f64, middle: Point3) -> Doc {
    let (s, c) = (about_x.to_radians() * 0.5).sin_cos();
    let mut d = Doc::carrying(None, shape, Location { pos: middle, rot: [s, 0.0, 0.0, c] });
    d.activate("Setup1");
    d
}

/// The square bar of the issue, on its edge.
fn on_edge() -> Doc {
    let half = 30.0 * std::f64::consts::SQRT_2;
    // The stock's own origin is the middle of its bottom.
    leaning(full(100.0, 60.0, 60.0), 45.0, Point3::new(0.0, half * 0.5, 26.0 - half * 0.5))
}

/// A round of 100 mm length that lies along X. A corner of its mesh is at the front, so the mesh and the true round end there.
fn lying(r: f64) -> Doc {
    // Its own Z is along X, and its own X is along Y.
    let at = Location { pos: Point3::new(-50.0, 0.0, 26.0), rot: [0.5; 4] };
    let mut d = Doc::carrying(None, StockShape::Cylinder { diameter: 2.0 * r, height: 100.0 }, at);
    d.activate("Setup1");
    d
}

/// With a shallow cut along the top edge at Z`top`, far from the hop.
fn ahead(mut d: Doc, top: f64) -> Doc {
    let mut far = super::super::declared_over_9073::channel();
    if let OpParams::Slot { a, b, width, clearance_z, top_z, bottom_z, .. } = &mut far {
        (*a, *b, *width) = (Point2::new(-20.0, 0.0), Point2::new(20.0, 0.0), 8.0);
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(OVER), Height::fixed(top), Height::fixed(top - 3.0));
    }
    d.add("Ahead", "Mill", SrcRef::Stock, far);
    d
}

/// Over each stock here: a first rapid under the top has its own finding.
const OVER: f64 = 200.0;

fn refused(what: &str, mut d: Doc, holes: [Hole; 2]) {
    is_refused(what, hop_from(&mut d, holes, 12.0, OVER));
}

fn posts(what: &str, mut d: Doc, holes: [Hole; 2]) {
    let (warns, _, posted) = hop_from(&mut d, holes, 12.0, OVER);
    assert_eq!(warns, vec![], "{what}");
    assert!(posted.is_ok(), "{what}: {posted:?}");
}

/// Along the front of a stock that ends at Y`edge`: the holder is `deep` mm in it.
fn along(edge: f64, deep: f64) -> [Hole; 2] {
    [(-61.0, edge + 10.0 - deep), (61.0, edge + 10.0 - deep)]
}

const EDGE: f64 = 30.0 * std::f64::consts::SQRT_2;

#[test]
fn a_holder_in_a_block_on_its_edge_holds_the_post() {
    for deep in [0.1, 1.0, 2.5, 3.0] {
        refused(&format!("own stock, {deep}"), on_edge(), along(EDGE, deep));
    }
    posts("0.3 mm clear", on_edge(), along(EDGE, -0.3));
}

/// Setup2 takes the block and no operation cut it.
#[test]
fn a_leaning_block_from_an_earlier_setup_is_read_in_the_same_way() {
    let taken = || {
        let mut d = on_edge();
        d.activate("Setup2");
        d
    };
    for deep in [0.1, 2.5] {
        refused(&format!("{deep}"), taken(), along(EDGE, deep));
    }
    posts("0.3 mm clear", taken(), along(EDGE, -0.3));
}

#[test]
fn a_holder_in_a_round_that_lies_holds_the_post() {
    for r in [20.0, 150.0] {
        for deep in [0.1, 0.5] {
            refused(&format!("radius {r}, {deep}"), lying(r), along(r, deep));
        }
    }
    posts("radius 20, 0.3 mm clear", lying(20.0), along(20.0, -0.3));
    // #9258: the solid round the true circle stands 0.73 mm past it at this corner, so a hop nearer than that is held.
    refused("radius 150, 0.6 mm clear", lying(150.0), along(150.0, -0.6));
    posts("radius 150, 0.8 mm clear", lying(150.0), along(150.0, -0.8));
}

/// A cut ahead changes neither answer.
#[test]
fn an_operation_ahead_hides_no_strike_in_a_leaning_block() {
    for deep in [0.1, 2.5] {
        refused(&format!("{deep}"), ahead(on_edge(), 69.0), along(EDGE, deep));
    }
    posts("0.3 mm clear", ahead(on_edge(), 69.0), along(EDGE, -0.3));
}

#[test]
fn an_operation_ahead_hides_no_strike_in_a_round_that_lies() {
    for r in [20.0, 150.0] {
        for deep in [0.1, 0.5] {
            refused(&format!("radius {r}, {deep}"), ahead(lying(r), 26.0 + r), along(r, deep));
        }
        posts(&format!("radius {r}, 0.3 mm clear"), ahead(lying(r), 26.0 + r), along(r, -0.3));
    }
}

/// The same block as a model, turned 10 degrees about Z too, so that its edge is oblique to each lattice. The model is a part
/// of the setup, so other laws can name the hop and the cut as well: the finding of the holder alone is read.
#[test]
fn a_leaning_block_from_a_model_is_read_across_the_lattice() {
    let (s, c) = 10.0_f64.to_radians().sin_cos();
    let turn = |(x, y): Hole| (c * x - s * y, s * x + c * y);
    let place = |p: Point3| {
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let (x, y) = turn((p.x, k * (p.y - p.z)));
        Point3::new(x, y, k * (p.y + p.z) + 26.0)
    };
    let block = || {
        let b = cube(Point3::new(-50.0, -30.0, -30.0), Point3::new(50.0, 30.0, 30.0));
        let mesh = Mesh::from_facets(b.facets.iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect::<Vec<_>>());
        let mut d = Doc::carrying(Some(mesh), StockShape::FromModel { source: "blank".into() }, Location::default());
        d.activate("Setup1");
        d
    };
    let named = |mut d: Doc, deep: f64| {
        let (warns, link, _) = hop_from(&mut d, along(EDGE, deep).map(turn), 12.0, OVER);
        warns.iter().any(|w| matches!(w, Warning::ShankHit { at, .. } if *at == link))
    };
    for deep in [0.05, 0.1, 0.5, 2.5] {
        assert!(named(block(), deep), "{deep}");
        assert!(named(ahead(block(), 69.0), deep), "a cut ahead, {deep}");
    }
    assert!(!named(block(), -0.3), "0.3 mm clear");
    assert!(!named(ahead(block(), 69.0), -0.3), "0.3 mm clear, a cut ahead");
}

/// An upright block in a 3+2 plane at A45 leans to the tool in the same way. A disc beside its widest line goes from level to
/// level at rapid, and its holder starts 2 mm under that line. Its feeds and its first traverse have their own findings.
#[test]
fn an_upright_block_in_a_leaning_plane_is_read_to_its_edge() {
    let lean = Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3] };
    let frame = lean.frame().expect("frame");
    let corners = [(-30.0, 0.0), (-30.0, 60.0), (30.0, 0.0), (30.0, 60.0)].map(|(y, z)| frame.to_local(Point3::new(0.0, y, z)));
    let edge = corners.into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).expect("a corner");
    let low = edge.z - 14.0;
    // The three rapids from level to level.
    let named = |deep: f64| {
        let mut d = leaning(full(100.0, 60.0, 60.0), 0.0, Point3::ZERO);
        let mut params = disc_at(0.0, edge.y + 10.0 - deep);
        if let OpParams::Circular { tilt, retract_z, clearance_z, top_z, bottom_z, .. } = &mut params {
            (*tilt, *retract_z, *clearance_z) = (Some(lean), Some(Height::fixed(low)), Height::fixed(OVER));
            (*top_z, *bottom_z) = (Height::fixed(low - 1.0), Height::fixed(low - 4.0));
        }
        d.add("Disc", "Short", SrcRef::Stock, params);
        let warns = d.verdict().1;
        [10, 19, 28].map(|link| warns.iter().any(|w| matches!(w, Warning::ShankHit { at, .. } if *at == link)))
    };
    for deep in [0.1, 1.0, 2.0] {
        assert_eq!(named(deep), [true; 3], "{deep} mm in it");
    }
    assert_eq!(named(-0.3), [false; 3], "0.3 mm clear");
}

#[test]
fn an_upright_block_reads_as_before() {
    let upright = || leaning(full(100.0, 60.0, 30.0), 0.0, Point3::ZERO);
    refused("0.1 mm in it", upright(), along(30.0, 0.1));
    posts("0.1 mm clear", upright(), along(30.0, -0.1));
}
