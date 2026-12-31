//! #7125: several picked floors are one region. A piece narrower than the
//! tool is left out of the cut and named. The same piece alone stays
//! refused. A 2D Adaptive Spiral or a 2D Pocket whose Do not touch item
//! reaches the wide piece names that narrow piece too.
//! Provenance: our own regression from the #7125 report; no vendor material.

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    CornerRelief, PocketParams, PocketStrategy, adaptive_spiral_avoid, pocket, pocket_avoid,
};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let l = Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ]);
    Region::new(vec![l.expect("loop")]).expect("region")
}

fn pocket_params() -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: Links::PLANAR,
        tool_diameter: 1.5875,
        stepover: 0.5,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 0.508,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry: Entry3D::Plunge,
        helix_radius: 0.4,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
    }
}

fn names_narrow_piece(notes: &[String]) -> bool {
    notes.iter().any(|n| {
        n.contains("narrower than the tool")
            && n.contains("left out")
            && n.contains("30.600")
            && n.contains("0.600")
    })
}

/// #7125: several picked floors are one region. A piece narrower than
/// the tool is left out of the cut, and the path names that piece. The
/// same piece alone stays refused.
#[test]
fn a_multi_piece_pocket_names_a_piece_narrower_than_the_tool() {
    let narrow = rect(30.0, 0.0, 31.2, 1.2);
    let both = rect(0.0, 0.0, 20.0, 20.0)
        .union(&narrow)
        .expect("two pieces");
    let path = pocket(&both, &pocket_params()).expect("the wide piece still cuts");
    assert!(
        names_narrow_piece(&path.notes),
        "the narrow piece must be named, got {:?}",
        path.notes
    );
    assert!(path.is_chained() && path.all_finite());
    let alone = pocket(&narrow, &pocket_params()).expect_err("one narrow piece is refused");
    let msg = alone.to_string();
    assert!(msg.contains("pocket is narrower than the tool"), "{msg}");
}

fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| {
        Point3::new(
            [min[0], max[0]][i & 1],
            [min[1], max[1]][(i >> 1) & 1],
            [min[2], max[2]][(i >> 2) & 1],
        )
    };
    let quad = |a: usize, b: usize, c: usize, d: usize| {
        [
            Triangle::new(v(a), v(b), v(c)),
            Triangle::new(v(a), v(c), v(d)),
        ]
    };
    [
        quad(4, 5, 7, 6),
        quad(0, 2, 3, 1),
        quad(0, 1, 5, 4),
        quad(2, 6, 7, 3),
        quad(1, 3, 7, 5),
        quad(2, 0, 4, 6),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn small_cutter() -> Cutter {
    Cutter::flat(&ToolGeom {
        radius: 0.79375,
        nose_radius: 0.0,
        flute_len: 8.0,
        shank_radius: 0.9,
        shank_len: 6.0,
        holder_radius: 1.2,
        holder_len: 10.0,
    })
}

/// One shallow Adaptive level. A high load keeps the spiral short.
fn adaptive() -> PocketParams {
    PocketParams {
        blend_radius: None,
        links: Links::ROUGH3D,
        tool_diameter: 1.5875,
        stepover: 0.6,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -0.5,
        stepdown: 0.5,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 0.4,
        optimal_load: 0.45,
        blend_turns: false,
    }
}

/// #7125: `adaptive_spiral_avoid_on` used to pass an empty note list once
/// a Do not touch item reached the region, so the narrow piece vanished.
#[test]
fn an_adaptive_spiral_keepout_names_a_piece_narrower_than_the_tool() {
    let narrow = rect(30.0, 0.0, 31.2, 1.2);
    let both = rect(0.0, 0.0, 12.0, 12.0)
        .union(&narrow)
        .expect("two pieces");
    let spec = AvoidSpec {
        items: vec![AvoidItem {
            label: "mid pin".into(),
            tris: box_facets([4.0, 4.0, -2.0], [6.0, 6.0, 1.0]),
            edges: vec![],
        }],
        cutter: small_cutter(),
        clearance: 0.2,
    };
    let path = adaptive_spiral_avoid(&both, &adaptive(), &spec, &CornerRelief::default())
        .expect("the wide piece still cuts around the pin");
    assert!(
        path.notes
            .iter()
            .any(|n| n.contains("Do not touch (mid pin)")),
        "the keep-out must engage, got {:?}",
        path.notes
    );
    assert!(
        names_narrow_piece(&path.notes),
        "the narrow piece must be named on the keep-out path, got {:?}",
        path.notes
    );
    assert!(path.is_chained() && path.all_finite());
}

/// #7125: a 2D Pocket whose Do not touch item reaches the region goes
/// through `pocket_avoid_seated_on`; that path names the narrow piece too.
#[test]
fn a_pocket_keepout_names_a_piece_narrower_than_the_tool() {
    let narrow = rect(30.0, 0.0, 31.2, 1.2);
    let both = rect(0.0, 0.0, 12.0, 12.0)
        .union(&narrow)
        .expect("two pieces");
    let spec = AvoidSpec {
        items: vec![AvoidItem {
            label: "mid pin".into(),
            tris: box_facets([4.0, 4.0, -2.0], [6.0, 6.0, 1.0]),
            edges: vec![],
        }],
        cutter: small_cutter(),
        clearance: 0.2,
    };
    let p = PocketParams { bottom_z: -0.5, stepdown: 0.5, ..pocket_params() };
    // A non-empty AvoidSpec takes `pocket_avoid_seated_on`, not plain
    // `pocket`; that path adds a keep-out note only when a level is blocked.
    let path = pocket_avoid(&both, &p, &spec).expect("the wide piece still cuts around the pin");
    assert!(
        names_narrow_piece(&path.notes),
        "the narrow piece must be named on the pocket keep-out path, got {:?}",
        path.notes
    );
    assert!(path.is_chained() && path.all_finite());
}
