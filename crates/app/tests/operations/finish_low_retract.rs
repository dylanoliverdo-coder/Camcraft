//! #9658: a 3D Finish with a ball on a slope, with its retract height under the top of the stock.
//! Beside the ball the part stands over the tip of the ball and under its side. The cut cleared the
//! stock there, so the rapids at the retract height are clear and the program posts.
//!
//! Provenance: our own fixture, from the reviews of #9739; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rest, rapids, rapids_capsule, island_threshold, column_top), app::operation.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

/// The section `poly` in XZ, counter-clockwise and convex, from Y0 to `y`.
fn extrude(poly: &[(f64, f64)], y: f64) -> Vec<Triangle> {
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut out = Vec::new();
    for w in poly[1..].windows(2) {
        out.push(Triangle::new(p(poly[0], 0.0), p(w[0], 0.0), p(w[1], 0.0)));
        out.push(Triangle::new(p(poly[0], y), p(w[1], y), p(w[0], y)));
    }
    for (k, &a) in poly.iter().enumerate() {
        let b = poly[(k + 1) % poly.len()];
        out.push(Triangle::new(p(a, 0.0), p(a, y), p(b, y)));
        out.push(Triangle::new(p(a, 0.0), p(b, y), p(b, 0.0)));
    }
    out
}

/// One finish of a part in a box stock that stands on the part.
struct Finish<'a> {
    name: &'a str,
    section: &'a [(f64, f64)],
    /// The sides and the height of the stock. The part has the same sides.
    stock: (f64, f64, f64),
    /// The diameter of the ball.
    ball: f64,
    stepover: f64,
    deg: f64,
    /// Clearance, retract, top and bottom.
    heights: [f64; 4],
    waterlines: bool,
}

impl Finish<'_> {
    fn params(&self) -> OpParams {
        let [clearance, retract, top, bottom] = self.heights.map(Height::fixed);
        OpParams::Finish3D {
            pattern: FinishPattern::Parallel,
            direction_angle: self.deg,
            pass_start: Default::default(),
            stepover: Some(self.stepover),
            tolerance: 0.01,
            chord_tolerance: None,
            stock_to_leave: 0.0,
            clearance_z: clearance,
            retract_z: Some(retract),
            top_z: top,
            bottom_z: bottom,
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle: 45.0,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            fill_openings: None,
            gap_link: GapLink::Jump,
            waterlines: self.waterlines,
            stepdown: None,
            holder_tilt: None,
            picks: Default::default(),
            boundary_pass: false,
            boundary_feed: None,
        }
    }

    /// The program posts, and no finding holds it.
    fn posts(&self) {
        let (world, mut h) = (new_world(), History::default());
        let (dx, dy, dz) = self.stock;
        // A box stock is centred on its place in X and Y.
        let on_the_part = Location { pos: Point3::new(dx / 2.0, dy / 2.0, 0.0), ..Location::default() };
        h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(extrude(self.section, dy))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, on_the_part).expect("stock"));
        let mut ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("a ball of 6 mm").1;
        (ball.diameter, ball.corner_r, ball.shank_d) = (self.ball, self.ball / 2.0, self.ball);
        h.execute(&world, AddTool::new(&world, "BALL", ball).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, CreateOperation::new(&world, "F", "BALL", SrcRef::Entity("part".into()), self.params()).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("generate"));
        let e = model::find_by_name(&world, "F").expect("op");
        let path = model::toolpath_of(&world, &e).expect("a path");
        let holds: Vec<_> = path.warnings.iter().filter(|w| w.blocks_post()).collect();
        assert!(holds.is_empty(), "{} at {} degrees: {holds:?}", self.name, self.deg);
        posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{} at {} degrees: {e}", self.name, self.deg));
    }
}

#[test]
fn a_ball_finish_on_a_slope_with_a_retract_under_the_stock_top_posts() {
    let ramp = [(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (0.0, 4.0)];
    let roof = [(0.0, 0.0), (20.0, 0.0), (20.0, 4.0), (10.0, 8.0), (0.0, 4.0)];
    for (name, section, deg) in [("ramp", &ramp[..], 0.0), ("ramp", &ramp[..], 90.0), ("roof", &roof[..], 90.0)] {
        Finish { name, section, stock: (20.0, 20.0, 12.0), ball: 6.0, stepover: 1.0, deg, heights: [20.0, 11.7, 8.2, 1.0], waterlines: true }.posts();
    }
}

/// The four programs of the review of #9739. A point of the read of a rapid is in line with a crest, an
/// end wall or the diagonal of a flat face there, and the rapid is clear of the stock.
fn in_line(name: &str, section: &[(f64, f64)], ball: f64, stepover: f64, deg: f64, retract: f64) {
    Finish { name, section, stock: (40.0, 30.0, 20.0), ball, stepover, deg, heights: [30.0, retract, 16.2, 1.0], waterlines: false }.posts();
}

#[test]
fn a_rapid_over_the_diagonal_of_a_ramp_posts() {
    in_line("ramp", &[(0.0, 0.0), (40.0, 0.0), (40.0, 16.0), (0.0, 8.0)], 6.35, 0.5, 0.0, 19.0);
}

#[test]
fn a_rapid_in_line_with_the_crest_of_a_roof_posts() {
    let roof = |crest: f64| [(0.0, 0.0), (40.0, 0.0), (40.0, 8.0), (crest, 16.0), (0.0, 8.0)];
    in_line("roof, crest at X20", &roof(20.0), 6.35, 1.0, 90.0, 19.5);
}

#[test]
fn a_rapid_in_line_with_a_crest_off_the_middle_posts() {
    in_line("roof, crest at X17.3", &[(0.0, 0.0), (40.0, 0.0), (40.0, 8.0), (17.3, 16.0), (0.0, 8.0)], 6.0, 1.0, 90.0, 19.8);
}

#[test]
fn a_rapid_in_line_with_a_chord_of_a_dome_posts() {
    let arch = |k: i32| {
        let t = f64::from(k) / 48.0;
        (40.0 - 40.0 * t, 8.0 + 8.0 * (std::f64::consts::PI * t).sin())
    };
    let dome: Vec<(f64, f64)> = [(0.0, 0.0), (40.0, 0.0)].into_iter().chain((0..=48).map(arch)).collect();
    in_line("dome", &dome, 6.35, 1.0, 90.0, 19.8);
}
