//! #6323: the Rotary Flow exit leaves the material at feed. On a bar
//! whose stock stands proud of the finished band (stock radius 12 over
//! the r5 neck), the program's last moves must not rapid out along the
//! radial through stock the operation never cut: the tool feeds out
//! of the stock before any rapid. (The operation layer states no
//! stock to the kernel yet, so the exit feeds all the way to
//! clearance; the stock-aware law is pinned in camcraft-motion's
//! `rotary_flow/stock_exit.rs`.) Pinned for every link style (Lift, the full-band
//! Spiral, the lap+link SpiralLap), by geometry and by the verify's own
//! blocking word.
//!
//! Provenance: our own fixture (the rotary suite's laid bar,
//! `common::rotary_bar`) over our own machine file and commands;
//! nothing of vendor binaries.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm),
//! camcraft-motion (rotary_flow, rotary_flow_emit), app::verify.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLinkStyle;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;

use crate::common::rotary_bar::{band_picks, laid_at, params, Kind, HALF_L, R};

/// The proud stock's radius: twice the finished neck's r5 and more.
const STOCK_R: f64 = 12.0;

/// The laid bar under a d24 stock on the microARC's stated A, the
/// flow op over the neck band with `style`, generated.
fn world_with(style: RotaryLinkStyle) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    let loc = Location { pos: Point3::new(-HALF_L, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let stock = SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * STOCK_R, height: 2.0 * HALF_L }, loc);
    h.execute(&world, stock.expect("proud stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    let mut p = params(Kind::Flow);
    if let OpParams::RotaryFlow { link_style, .. } = &mut p {
        *link_style = style;
    }
    let op = CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), p);
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

/// The ball centre's radius about the laid bar's axis (world X): the
/// tip pushed back out along its own pose by the ball radius.
fn centre_r(m: &Move) -> f64 {
    let a = m.axis.unwrap_or([0.0, 0.0, 0.0]);
    let (y, z) = (m.to.y + a[1] * R, m.to.z + a[2] * R);
    y.hypot(z)
}

fn check(style: RotaryLinkStyle) {
    let world = world_with(style);
    let e = model::find_by_name(&world, "OP").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "{style:?}: the band generates");
    let cached = model::toolpath_of(&world, &e).expect("a cached path");
    let ms = &cached.path.moves;
    let rapid_in_stock: Vec<&Warning> =
        cached.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    // The exit leaves the material at feed: the last move after the
    // last cut stands on the clearance cylinder (r25), and no rapid
    // after the last cut starts inside the stock.
    let last = ms.last().expect("moves");
    assert!((centre_r(last) - 25.0).abs() < 1e-6, "{style:?}: the program ends on clearance");
    // Every rapid of the program starts clear of the stock: none rides
    // out of (or along) the band through material.
    for (i, m) in ms.iter().enumerate().skip(1) {
        if m.kind == MoveKind::Rapid {
            let from = centre_r(&ms[i - 1]);
            assert!(
                from >= STOCK_R + R - 1e-6,
                "{style:?}: rapid {i} starts at ball-centre radius {from:.3}, inside stock radius {STOCK_R} + ball \
                 {R} - it rapids through uncut stock (verify: {rapid_in_stock:?}, of {} moves)",
                ms.len()
            );
        }
    }
    assert!(rapid_in_stock.is_empty(), "{style:?}: verify convicts a rapid: {rapid_in_stock:?}");
}

#[test]
fn the_lift_exit_leaves_the_stock_at_feed() {
    check(RotaryLinkStyle::Lift);
}

#[test]
fn the_spiral_exit_leaves_the_stock_at_feed() {
    check(RotaryLinkStyle::Spiral);
}

#[test]
fn the_lap_link_exit_leaves_the_stock_at_feed() {
    check(RotaryLinkStyle::SpiralLap);
}
