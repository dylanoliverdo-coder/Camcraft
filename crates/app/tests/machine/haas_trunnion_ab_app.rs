//! The app's own stream on the made-up A B trunnion of
//! `haas_trunnion_ab.rs`: a turned setup states its stored part turn
//! (`PARAM PartTurn`, `PARAM PartShift`), and the Haas post turns the
//! table to it.
//!
//! Provenance: our own test over a made-up L prism.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle, quat_rotate_point};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::post::cnc;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{posting, setup_align, world::new_world};

use super::haas_trunnion_ab::{ab_lines, index_opts, mch, post, rx};

const TOOL: &str = "EM-0400-2FL";

/// An L prism, z in [0, 10], as modelled.
fn l_prism() -> Vec<Triangle> {
    const L: [(f64, f64); 6] = [(0.0, 0.0), (30.0, 0.0), (30.0, 8.0), (10.0, 8.0), (10.0, 20.0), (0.0, 20.0)];
    let b = |i: usize| Point3::new(L[i].0, L[i].1, 0.0);
    let t = |i: usize| Point3::new(L[i].0, L[i].1, 10.0);
    let n = L.len();
    let mut f = Vec::new();
    for i in 1..n - 1 {
        f.push(Triangle::new(t(0), t(i), t(i + 1)));
        f.push(Triangle::new(b(0), b(i + 1), b(i)));
    }
    for i in 0..n {
        let j = (i + 1) % n;
        f.push(Triangle::new(b(i), b(j), t(j)));
        f.push(Triangle::new(b(i), t(j), t(i)));
    }
    f
}

/// The L prism in Setup1, turned 30 degrees about X when `turn`, with one
/// contour generated: the app's own stream.
fn app_stream(turn: bool) -> (Vec<cnc::Record>, Option<Location>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(l_prism())));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if turn {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [30.0, 0.0, 0.0]).expect("turn about X"));
    }
    let at = Location { pos: Point3::new(15.0, 10.0, -6.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 54.0, dz: 21.0 }, at).expect("stock"));
    let params = OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Height::fixed(24.0),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::TopOfModel, -11.0),
        stepdown: 4.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").expect("generate"));
    let recs = posting::stream_records(&world).expect("the stream");
    (recs, setup_align::stored(&world, "Setup1"))
}

fn param(recs: &[cnc::Record], name: &str) -> Option<Vec<f64>> {
    recs.iter().find_map(|r| match r {
        cnc::Record::Param { name: n, value } if n == name => {
            Some(value.as_str().expect("a text PARAM").split(' ').map(|t| t.parse::<f64>().expect("a number")).collect())
        }
        _ => None,
    })
}

/// The stream states the setup's stored turn, and the post turns the
/// table to it: 30 degrees about X is A30 B0.
#[test]
fn the_apps_stream_carries_each_setups_part_turn() {
    let (recs, a) = app_stream(true);
    let a = a.expect("the turn is stored");
    let turn = param(&recs, "PartTurn").expect("a turned setup states its part turn");
    let shift = param(&recs, "PartShift").expect("... and its translation");
    let col = |e: [f64; 3]| {
        let v = quat_rotate_point(a.rot, Point3::new(e[0], e[1], e[2]));
        [v.x, v.y, v.z]
    };
    let (x, y, z) = (col([1.0, 0.0, 0.0]), col([0.0, 1.0, 0.0]), col([0.0, 0.0, 1.0]));
    let want = [x[0], y[0], z[0], x[1], y[1], z[1], x[2], y[2], z[2]];
    let r = rx(30.0);
    for k in 0..9 {
        assert!((turn[k] - want[k]).abs() < 1e-8, "PartTurn[{k}] {} for {}", turn[k], want[k]);
        assert!((turn[k] - r[k / 3][k % 3]).abs() < 1e-8, "the stored turn is Rx(30): [{k}] {}", turn[k]);
    }
    assert_eq!(shift.len(), 3);
    for (k, v) in [a.pos.x, a.pos.y, a.pos.z].into_iter().enumerate() {
        assert!((shift[k] - v).abs() < 1e-8, "PartShift[{k}] {} for {v}", shift[k]);
    }
    let out = post(&mch("table_rh"), &cnc::serialize(&recs), index_opts("index"));
    assert!(out.warnings.is_empty(), "{:?}\n{}", out.warnings, out.program);
    let got: Vec<String> = ab_lines(&out.program).into_iter().map(|(_, l)| l).collect();
    assert_eq!(got, ["G0 A30. B0.", "G0 A0. B0."], "{}", out.program);
    // An unturned setup's stream says nothing new.
    let (recs, a) = app_stream(false);
    assert!(a.is_none());
    assert!(param(&recs, "PartTurn").is_none() && param(&recs, "PartShift").is_none());
}
