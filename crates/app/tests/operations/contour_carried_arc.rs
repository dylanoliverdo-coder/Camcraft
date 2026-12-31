//! #9038: a whole-model 2D Contour with the Arc transition under a box stock
//! that stands over Top Z by no more than the plunge height. No rapid ends in
//! that stock, so the application gives the entry no `material_top`, and the
//! arc read the stock's top as Top Z: it cut 8.660 mm at a stepdown of 5 mm.
//!
//! Gate map (#9038): covers app::operation (generate, top_stock),
//! motion::machining2d (contour_entry_arc, contour_arc_lane).
//!
//! Provenance: our own stepped fixture (`common::solid_part`) and our own
//! height map; no vendor material consulted.

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-1000-4FL";
const R: f64 = 5.0;
const TOP: f64 = 25.0;
const STEP: f64 = 5.0;
/// Half the side of the box stock.
const BOX: f64 = 45.0;

/// The path over a boss (to Top Z) on a base with its step at `step_z`, in a
/// box stock to `stock`.
fn generate(step_z: f64, stock: f64, plunge_height: f64, transition: Entry3D) -> Toolpath {
    let world = new_world();
    let mut h = History::default();
    let (o, b) = (rect(-20.0, -20.0, 20.0, 20.0), rect(-10.0, -10.0, 10.0, 10.0));
    let mut f = Vec::new();
    walls(&o, 0.0, step_z, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, Some(&b), step_z, true, &mut f);
    walls(&b, step_z, TOP, true, &mut f);
    cap(&b, None, TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 2.0 * BOX, dy: 2.0 * BOX, dz: stock };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let mut links = Links { transition: Some(transition), ..Links::PLANAR };
    links.approach.plunge_height = plunge_height;
    let op = OpParams::Contour {
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(stock + 10.0),
        retract_z: Height::fixed(stock + 5.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(0.0),
        stepdown: STEP,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), op).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    model::toolpath_of(&world, &e).expect("cached path").path.clone()
}

/// The deepest bite of a feed and of a rapid in the box stock, 0.05 mm inside
/// the tool radius on a 0.4 mm grid.
fn bites(t: &Toolpath, stock: f64) -> [f64; 2] {
    let (cell, r, n) = (0.4, R - 0.05, (2.0 * BOX / 0.4) as usize);
    let mut top = vec![stock; n * n];
    let mut worst = [0.0_f64; 2];
    let span = |c: f64| (((c - r + BOX) / cell).floor().max(0.0) as usize)..((((c + r + BOX) / cell).ceil().max(0.0) as usize).min(n));
    for m in &t.moves {
        let slot = usize::from(m.kind == MoveKind::Rapid);
        for (a, b) in m.segments3(0.0002) {
            let len = (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z);
            let steps = (len / (cell * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let u = s as f64 / steps as f64;
                let (px, py, pz) = (a.x + u * (b.x - a.x), a.y + u * (b.y - a.y), a.z + u * (b.z - a.z));
                if pz >= stock {
                    continue;
                }
                for j in span(py) {
                    for i in span(px) {
                        let (cx, cy) = ((i as f64 + 0.5) * cell - BOX, (j as f64 + 0.5) * cell - BOX);
                        let h = &mut top[j * n + i];
                        if (cx - px).powi(2) + (cy - py).powi(2) <= r * r && pz < *h {
                            worst[slot] = worst[slot].max(*h - pz);
                            *h = pz;
                        }
                    }
                }
            }
        }
    }
    worst
}

#[test]
fn the_arc_transition_cuts_one_stepdown_under_stock_that_no_entry_dives_into() {
    for (stock, plunge_height) in [(27.0, 2.0), (30.0, 5.0)] {
        for step_z in [22.0, 5.0] {
            for transition in [Entry3D::Arc, Entry3D::Plunge] {
                let t = generate(step_z, stock, plunge_height, transition);
                let [feed, rapid] = bites(&t, stock);
                let label = format!("stock Z{stock}, step Z{step_z}, {transition:?}");
                assert!(feed > 1.0, "{label}: the path cuts the stock; notes {:?}", t.notes);
                assert!(feed <= STEP + 1e-3, "{label}: {feed:.3} mm deep; notes {:?}", t.notes);
                assert!(rapid <= 1e-3, "{label}: a rapid {rapid:.3} mm in stock; notes {:?}", t.notes);
            }
        }
    }
}
