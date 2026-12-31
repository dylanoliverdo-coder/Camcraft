//! #9418: how a leaned Multi-Axis Contour leaves the top edge of a block, against the stock that the operations ahead leave.
//! Provenance: our own synthetic fixtures (a block of 40 x 40 x 20.5 in a stock box or a stock round).

use camcraft_app::cl::Move;
use camcraft_app::geometry::feature;
use camcraft_app::operation::{FeatureSel, GeoSel, OpType, seed_params};

use super::*;

const PART_TOP: f64 = 20.5;
const STOCK_TOP: f64 = 30.0;
const RETRACT: f64 = 45.0;
const BALL_R: f64 = 3.0;

/// What cuts ahead of the edge.
#[derive(Clone, Copy, Debug)]
enum Ahead {
    /// A face of the whole stock to this Z.
    Face(f64),
    /// A face over the part only, to the top of the part. It meets the profile in one line: no width of metal stands there.
    FacePart,
    /// A 2D Contour round the outside of the part, from the top of the part to Z5.
    Profile,
}

fn box_of(side: f64) -> StockShape {
    StockShape::Box { dx: 40.0 + 2.0 * side, dy: 40.0 + 2.0 * side, dz: STOCK_TOP }
}

fn profile() -> OpParams {
    let mut p = seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { top_z, bottom_z, retract_z, clearance_z, .. } = &mut p {
        (*top_z, *bottom_z) = (Height::fixed(PART_TOP), Height::fixed(5.0));
        (*retract_z, *clearance_z) = (Height::fixed(RETRACT), Height::fixed(60.0));
    }
    p
}

fn edge() -> OpParams {
    OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(RETRACT)),
        top_z: Height::fixed(26.0),
        bottom_z: Height::fixed(19.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    }
}

/// The top edge of the part at X-20.
fn left_edge(world: &World) -> SrcRef {
    let e = model::find_by_name(world, "block").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let on_it = |p: &[f64; 3]| (p[0] + 20.0).abs() < 1e-9 && (p[2] - PART_TOP).abs() < 1e-9;
    let chain = feature::chains(&f).into_iter().find(|c| feature::chain_points(&f, c).iter().all(on_it)).expect("the edge");
    SrcRef::Selection(vec![GeoSel { entity: "block".into(), feature: FeatureSel::Chain(chain.id) }])
}

/// The document with its edge generated on a tilt head.
fn doc(stock: StockShape, ahead: &[Ahead]) -> World {
    doc_of(cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, PART_TOP)), stock, ahead)
}

fn doc_of(part: Mesh, stock: StockShape, ahead: &[Ahead]) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("block", part));
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let head = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/machines/tilthead.mch");
    h.execute(&world, LoadMachine::from_file(&world, &head).expect("tilt head"));
    add_tool(&world, &mut h, "EM-1200-2FL");
    add_tool(&world, &mut h, "BN-0600");
    for (k, a) in ahead.iter().enumerate() {
        let name = format!("Ahead{k}");
        let part = || SrcRef::Entity("block".into());
        let (src, p) = match a {
            Ahead::Face(z) => (SrcRef::Stock, face(*z)),
            Ahead::FacePart => (part(), face(PART_TOP)),
            Ahead::Profile => (part(), profile()),
        };
        h.execute(&world, CreateOperation::new(&world, &name, "EM-1200-2FL", src, p).expect("create"));
        generate(&world, &mut h, &name).unwrap_or_else(|e| panic!("{a:?}: {e}"));
    }
    let edge = CreateOperation::new(&world, "Edge", "BN-0600", left_edge(&world), edge()).expect("edge");
    h.execute(&world, edge);
    generate(&world, &mut h, "Edge").expect("the edge generates");
    world
}

/// The moves of the edge after its last cut: from the first one that goes out of the plane of the edge.
fn leave(world: &World) -> Vec<Move> {
    let path = model::toolpath_of(world, &model::find_by_name(world, "Edge").expect("op")).expect("path").path;
    let last = path.moves.iter().rposition(|m| m.kind == MoveKind::Feed && (m.to.z - m.from.z).abs() < 1e-9).expect("a cut");
    path.moves[last + 1..].to_vec()
}

/// Straight up at rapid from where the cut ends.
fn rises_at_once(m: &[Move]) -> bool {
    m.first().is_some_and(|m| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() < 1e-9 && m.to.z > m.from.z)
}

/// Back along the axis of the cut at feed, then straight up at rapid.
fn slides_at_feed(m: &[Move]) -> bool {
    let [slide, rise, ..] = m else { return false };
    let axis = slide.axis.unwrap_or([0.0, 0.0, 1.0]);
    let d = [slide.to.x - slide.from.x, slide.to.y - slide.from.y, slide.to.z - slide.from.z];
    let l = d.iter().map(|v| v * v).sum::<f64>().sqrt();
    let along = d.iter().zip(axis).all(|(d, a)| (d - a * l).abs() < 1e-6);
    slide.kind == MoveKind::Feed && l > 0.1 && along && rises_at_once(&[*rise])
}

/// The review of #9494: a face and a profile take the stock over and beside the edge, so the ball rises from the cut. It went
/// back into the ring that the profile leaves at the side, and the post held the program for a rapid in stock.
#[test]
fn an_edge_after_a_face_and_a_profile_rises_at_once_and_posts() {
    for side in [0.0, 2.0, 3.5, 4.0, 4.5, 5.0, 6.0] {
        let w = doc(box_of(side), &[Ahead::Face(PART_TOP), Ahead::Profile]);
        let m = leave(&w);
        assert!(rises_at_once(&m), "{side} mm at the side: {m:?}");
        let program = post(&w, FANUC, "edge-9418").unwrap_or_else(|e| panic!("{side} mm at the side: {e}"));
        assert!(program.contains("Z45."), "{program}");
    }
}

/// The proof does not clear a line where two cuts meet without an overlap. The ball can then go back first, and the program
/// still posts: that move is a feed.
#[test]
fn an_edge_after_two_cuts_that_only_meet_posts() {
    for side in [0.0, 2.0, 3.5, 4.0, 4.5, 5.0, 6.0] {
        let w = doc(box_of(side), &[Ahead::FacePart, Ahead::Profile]);
        let m = leave(&w);
        assert!(rises_at_once(&m) || slides_at_feed(&m), "{side} mm at the side: {m:?}");
        post(&w, FANUC, "met-edge-9418").unwrap_or_else(|e| panic!("{side} mm at the side: {e}"));
    }
}

/// With nothing cut ahead, the box stands over the edge: the ball goes back through its own slot, at feed.
#[test]
fn an_edge_in_raw_stock_goes_back_at_feed_and_posts() {
    for side in [0.0, 2.0, 3.5, 5.0] {
        let w = doc(box_of(side), &[]);
        let m = leave(&w);
        assert!(slides_at_feed(&m), "{side} mm at the side: {m:?}");
        post(&w, FANUC, "raw-edge-9418").unwrap_or_else(|e| panic!("{side} mm at the side: {e}"));
    }
}

/// An operation ahead opens the rise only where it took the metal. The centre of the ball stands at about Z22.6: a face to Z24
/// leaves metal over it, and so does a profile without a face, which leaves the block over the part.
#[test]
fn metal_that_an_operation_ahead_leaves_over_the_ball_still_turns_the_leave() {
    for ahead in [&[Ahead::Face(24.0)][..], &[Ahead::Profile]] {
        let m = leave(&doc(box_of(5.0), ahead));
        assert!(!rises_at_once(&m) && m[0].kind == MoveKind::Feed, "{ahead:?}: {m:?}");
    }
    let m = leave(&doc(box_of(5.0), &[Ahead::Face(PART_TOP)]));
    assert!(rises_at_once(&m), "the metal is not higher than the centre of the ball: {m:?}");
}

/// The mesh of a stock round stands inside its true circle. No rapid of the leave has the ball in that circle.
#[test]
fn the_leave_of_an_edge_in_a_round_clears_the_true_circle() {
    for radius in [28.5, 29.0, 29.5, 30.0, 31.0, 32.0] {
        let w = doc(StockShape::Cylinder { diameter: 2.0 * radius, height: STOCK_TOP }, &[]);
        let m = leave(&w);
        assert!(slides_at_feed(&m), "R{radius}: {m:?}");
        let axis = m[1].axis.expect("a leaned tool");
        let c = [0, 1, 2].map(|k| [m[1].from.x, m[1].from.y, m[1].from.z][k] + axis[k] * BALL_R);
        let (out, over) = ((c[0].hypot(c[1]) - radius).max(0.0), (c[2] - STOCK_TOP).max(0.0));
        let deep = BALL_R - out.hypot(over);
        assert!(deep <= 0.0101, "R{radius}: the ball is {deep:.4} mm in the round, from {c:?}");
    }
}

/// A post of the part stands in the way of the slide, and the raw stock over the rise: no way out is clear. The ball goes back
/// through the place of its own flutes, so the part can only be in its way where the tool is in the part. The program is held.
#[test]
fn a_leave_with_no_clear_way_is_held() {
    let mut facets = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, PART_TOP)).facets.to_vec();
    facets.extend(cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(-25.7, 20.0, 40.0)).facets.iter().cloned());
    let w = doc_of(Mesh::from_facets(facets), StockShape::Box { dx: 60.0, dy: 40.0, dz: 40.0 }, &[]);
    let m = leave(&w);
    assert!(m.iter().all(|m| m.kind == MoveKind::Feed), "no rapid through the stock: {m:?}");
    assert!(post(&w, FANUC, "blocked-edge-9418").is_err(), "the program is held");
}
