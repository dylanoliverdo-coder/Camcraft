//! #4848: an open cut-off whose run-out line crosses a thin rib of a
//! stock-from-model. The wire leaves the bar, then would cut the rib on
//! its way to the run-out point. Through the commands and the post: the
//! generation is refused by name and no NC text is written; the same
//! cut-off with the rib beside its run-out line generates and posts.
//!
//! Gate map (#4848): covers app::operation (generate's wire branch, the
//! stock outline of an open run), app::posting_wire, motion::wire_edm
//! (open, run_out).
//! Provenance: our own tests over our own synthetic fixture.

use super::*;

use camcraft_app::geometry::feature;
use camcraft_app::operation::{FeatureSel, GeoSel};

/// An axis-aligned box from `(x0, y0, 0)` to `(x1, y1, 12)`, outward faces.
fn block(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (a, b, c, d) = ((x0, y0), (x1, y0), (x1, y1), (x0, y1));
    let mut f = vec![
        Triangle::new(p(a.0, a.1, 12.0), p(b.0, b.1, 12.0), p(c.0, c.1, 12.0)),
        Triangle::new(p(a.0, a.1, 12.0), p(c.0, c.1, 12.0), p(d.0, d.1, 12.0)),
        Triangle::new(p(a.0, a.1, 0.0), p(c.0, c.1, 0.0), p(b.0, b.1, 0.0)),
        Triangle::new(p(a.0, a.1, 0.0), p(d.0, d.1, 0.0), p(c.0, c.1, 0.0)),
    ];
    for (s, e) in [(a, b), (b, c), (c, d), (d, a)] {
        f.push(Triangle::new(p(s.0, s.1, 0.0), p(e.0, e.1, 0.0), p(e.0, e.1, 12.0)));
        f.push(Triangle::new(p(s.0, s.1, 0.0), p(e.0, e.1, 12.0), p(s.0, s.1, 12.0)));
    }
    f
}

/// The 60 x 50 part, cut off at x = 60 by an open run along its edge,
/// out of a stock-from-model: a 100 x 50 bar and a 0.2 mm rib along X
/// 0.6 mm past the bar's far edge over `rib_x`.
fn rib_doc(rib_x: (f64, f64)) -> (World, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(FIXTURE).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(
        &world,
        camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"),
    );
    h.execute(&world, ImportModel::from_mesh("part", prism(&[(0.0, 0.0), (60.0, 0.0), (60.0, 50.0), (0.0, 50.0)])));
    let mut body = block(0.0, 0.0, 100.0, 50.0);
    body.extend(block(rib_x.0, 50.6, rib_x.1, 50.8));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(body)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, Location::default()).expect("stock"));
    let e = model::find_by_name(&world, "part").expect("model");
    let f = model::features_of(&world, &e).expect("features");
    let (chain, up) = feature::chains(&f)
        .into_iter()
        .filter(|c| !c.closed)
        .find_map(|c| {
            let p = feature::chain_points(&f, &c);
            let on = p.len() >= 2 && p.iter().all(|q| (q[0] - 60.0).abs() < 1e-9 && (q[2] - 12.0).abs() < 1e-9);
            on.then(|| (c.id, p[p.len() - 1][1] > p[0][1]))
        })
        .expect("the part's top edge at x = 60 is its own open chain");
    let op = WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: if up { WireSide::Right } else { WireSide::Left },
        picks: Default::default(),
        tabs: None,
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        burnout: None,
        clearance: operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        four_axis: None,
        sharp_corners: false,
    };
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Chain(chain) }]);
    h.execute(&world, CreateOperation::new(&world, "Cutoff1", "EDM-W025", src, OpParams::WireContour(op)).expect("op"));
    let generated = GenerateOperation::new(&world, "Cutoff1").map(|g| h.execute(&world, g)).map_err(|e| e.to_string());
    (world, generated)
}

/// Done means (#4848): the rib on the run-out line is refused by name at
/// generation, and the post writes no NC text for the op.
#[test]
fn an_open_cut_off_whose_run_out_crosses_a_rib_of_stock_never_posts() {
    let (world, generated) = rib_doc((0.0, 100.0));
    let dir = tempfile::tempdir().expect("a temp folder");
    let out = dir.path().join("camcraft-wire-run-out-rib.nc");
    let posted = posting::post_script(&world, &out, cps(WIRE));
    assert!(posted.is_err(), "nothing posts for the refused op: {:?}", posted.map(|p| p.program));
    assert!(!out.exists(), "no NC text is written");
    let why = generated.expect_err("a run-out through the rib is refused at generation");
    assert!(why.contains("wire's run-out near") && why.contains("crosses the stock"), "{why}");
}

/// The same cut-off with the rib beside its run-out line (it stops short
/// of x = 60) generates and posts.
#[test]
fn an_open_cut_off_with_a_rib_beside_its_run_out_still_posts() {
    let (world, generated) = rib_doc((70.0, 100.0));
    generated.expect("the run-out passes beside the rib");
    let text = post_text(&world);
    assert!(text.lines().any(|l| l.starts_with("G0 ")), "{text}");
}
