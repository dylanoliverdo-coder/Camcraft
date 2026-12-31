//! #9336: a stock from the setup before, with a cut there. The rapid law reads
//! the carried stock as a box. The box ended in the metal where the last grid
//! column was air: a round of 80 or 110 mm on the +X and +Y sides, a stock from a
//! model there also, and each stock in a setup that is turned by an angle that is
//! no quarter turn. A drill that went past there at rapid was in the stock and the
//! job posted. The drill hops on a tangent of the stock, `deep` mm in it, or goes
//! down there. Its shank and holder are as thin as the cutter, so the cutter alone
//! is in question.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9336): covers app::rest (across, round_rim), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock, SetStockSourceOnly,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle, quat_mul};
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The height of the hop, and of the plane that the drill rapids down to.
const HOP: f64 = 12.0;
/// How far the drill is in the stock.
const DEPTHS: [f64; 3] = [0.05, 0.1, 0.2];

/// A stock that Setup1 cuts, and the turn of Setup2 (degrees about X, Y and Z).
struct Job {
    stock: StockShape,
    at: Location,
    turn: [f64; 3],
    /// The diameter of the two cutters: the grid cell comes from it.
    cutter: f64,
    /// The holder of the drill, where it is wider than the drill: then the drill is
    /// in air and the holder is in question.
    holder: Option<f64>,
    /// A second part: then a round can lean in Setup2.
    parts: usize,
}

impl Job {
    fn new(stock: StockShape) -> Self {
        Job { stock, at: Location::default(), turn: [0.0; 3], cutter: 6.0, holder: None, parts: 1 }
    }

    fn round(diameter: f64) -> Self {
        Job::new(StockShape::Cylinder { diameter, height: 30.0 })
    }

    fn turned(self, deg: f64) -> Self {
        Job { turn: [0.0, 0.0, deg], ..self }
    }

    /// Is the rapid in question named as a rapid in stock (or, for a dive, refused
    /// before there is a path), and is the post refused?
    /// `dive`: one hole at the contact, and the rapid down to it. Else the hop.
    fn held(&self, reach: f64, deg: f64, deep: f64, dive: bool) -> (bool, bool) {
        let w = camcraft_app::world::new_world();
        let mut h = History::default();
        let from_model = matches!(self.stock, StockShape::FromModel { .. });
        if from_model {
            h.execute(&w, ImportModel::from_mesh("blank", cube(Point3::new(-40.0, -40.0, 0.0), Point3::new(40.0, 40.0, 30.0))));
        }
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        h.execute(&w, SetStock::new(&w, self.stock.clone(), self.at).expect("stock"));
        if from_model {
            h.execute(&w, SetStockSourceOnly::new(&w, true).expect("raw stock only"));
        }
        let d = self.cutter;
        let wide = self.holder.unwrap_or(d);
        // A wide holder starts 13 mm over the tip, under the top of the stock.
        let (flute_len, shank_len) = if self.holder.is_some() { (10.0, 3.0) } else { (30.0, 30.0) };
        let thin = Tool { diameter: d, flute_len, shank_d: d, shank_len, holder_d: wide, holder_len: 25.0, ..catalog_tool("DR-0600") };
        for (name, tool) in [("Drill", thin), ("Mill", Tool { diameter: d, shank_d: d, ..long_mill() })] {
            h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
        }
        for i in 0..self.parts {
            let name = if i == 0 { "part" } else { "other" };
            h.execute(&w, ImportModel::from_mesh(name, cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 6.0))));
        }
        h.execute(&w, CreateOperation::new(&w, "Slot1", "Mill", SrcRef::Stock, slot(0.0, d)).expect("slot"));
        h.execute(&w, GenerateOperation::new(&w, "Slot1").expect("slot path"));
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        if self.turn == [0.0; 3] {
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
        } else {
            h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", self.turn).expect("turn"));
        }
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));

        let mut params = drill(0.0, HOP, 3.0);
        let (s, c) = f64::to_radians(deg).sin_cos();
        let (at, half) = (reach + wide / 2.0 - deep, (reach * 1.2).max(70.0));
        let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
        for (hole, t) in holes.iter_mut().zip([if dive { 0.0 } else { -half }, half]) {
            hole.xy = Point2::new(c * at + s * t, s * at - c * t);
        }
        if dive {
            holes.truncate(1);
        }
        h.execute(&w, CreateOperation::new(&w, "Drill1", "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        let refused = |w: &_| posting::post_setup_unwritten(w).is_err();
        match GenerateOperation::new(&w, "Drill1") {
            Ok(path) => h.execute(&w, path),
            // The R plane law reads the same box: this drill gets no path at all.
            Err(e) => {
                let e = format!("{e:?}");
                assert!(dive && e.contains("the rapid down to R would cross uncut stock"), "{e}");
                return (true, refused(&w));
            }
        }

        let tp = model::toolpath_of(&w, &model::find_by_name(&w, "Drill1").expect("op")).expect("path");
        let in_question = |m: &Move| {
            let far = (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            let way = if dive { far < 1e-9 && m.to.z < m.from.z } else { far > 20.0 };
            m.kind == MoveKind::Rapid && way && (m.from.z.min(m.to.z) - HOP).abs() < 1e-9
        };
        let at = tp.path.moves.iter().position(in_question).expect("the rapid in question");
        let hit = match self.holder {
            Some(_) => Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 },
            None => Warning::RapidInStock { at },
        };
        (tp.warnings.contains(&hit), refused(&w))
    }

    /// `sides`: the direction in degrees, and the distance of the stock's edge.
    fn on_sides(&self, sides: &[(f64, f64)], depths: &[f64], what: &str) {
        let what = format!("{what}, turned {:?}, {} mm cutters", self.turn, self.cutter);
        for (deg, reach) in sides {
            for dive in [false, true] {
                for deep in depths {
                    assert_eq!(self.held(*reach, *deg, *deep, dive), (true, true), "{what} at {deg}, {deep} mm in it, down: {dive}");
                }
                assert_eq!(self.held(*reach, *deg, -0.05, dive), (false, false), "{what} at {deg}, clear, down: {dive}");
            }
        }
    }

    fn each_side(&self, reach: f64, depths: &[f64], what: &str) {
        self.on_sides(&[0.0, 90.0, 180.0, 270.0].map(|deg| (deg, reach)), depths, what);
    }
}

/// The two diameters of the issue whose last column was air on +X and +Y.
#[test]
fn a_rapid_into_a_carried_round_is_held_on_each_side() {
    for dia in [80.0, 110.0] {
        Job::round(dia).each_side(dia / 2.0, &DEPTHS, &format!("{dia} mm"));
    }
}

/// Setup2 is turned about Z: the last column was air on all four sides, 0.06 to
/// 0.25 mm in the metal.
#[test]
fn a_rapid_into_a_round_turned_about_z_is_held_on_each_side() {
    Job::round(100.0).turned(45.0).each_side(50.0, &DEPTHS[..1], "100 mm");
    Job { cutter: 12.0, ..Job::round(80.0).turned(30.0) }.each_side(40.0, &DEPTHS[..1], "80 mm");
    for (deg, cutter) in [(30.0, 6.0), (45.0, 12.0)] {
        Job { cutter, ..Job::round(110.0).turned(deg) }.on_sides(&[(0.0, 55.0)], &DEPTHS[..1], "110 mm");
    }
}

/// A block of 80 x 80 mm from a model; its corners at 45 degrees, and the
/// corners of a box.
#[test]
fn a_rapid_into_a_carried_model_or_a_turned_box_is_held_on_each_side() {
    let model = || Job::new(StockShape::FromModel { source: "blank".into() });
    let corners = [(0.0, 40.0 * f64::sqrt(2.0)), (270.0, 40.0 * f64::sqrt(2.0))];
    model().each_side(40.0, &DEPTHS, "a model");
    model().turned(45.0).on_sides(&corners, &DEPTHS[..1], "a model");
    Job::new(StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }).turned(45.0).on_sides(&corners, &DEPTHS[..1], "a box");
}

/// The drill and its shank are in air, and a holder of 20 mm goes in the round.
#[test]
fn a_holder_in_a_carried_round_is_held_on_each_side() {
    for (dia, turn) in [(100.3, 0.0), (99.8, 0.0), (100.0, 5.625), (100.0, 45.0)] {
        let job = Job { holder: Some(20.0), ..Job::round(dia).turned(turn) };
        for deg in [0.0, 90.0] {
            for (deep, want) in [(0.04, true), (-0.05, false)] {
                assert_eq!(job.held(dia / 2.0, deg, deep, false), (want, want), "{dia} mm, turned {turn}, at {deg}, {deep} mm in it");
            }
        }
    }
}

/// A round of 80 mm that lies along Y, held at its widest line. Turned by 5.625
/// degrees about its own axis it has the middle of a side of its mesh there.
#[test]
fn a_rapid_into_a_carried_bar_is_held_at_its_widest_line() {
    let lying = quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2);
    for spin in [0.0, 5.625] {
        let rot = quat_mul(lying, quat_from_axis_angle(2, f64::to_radians(spin)));
        let at = Location { pos: Point3::new(0.0, 60.0, -10.0), rot };
        let bar = Job { at, ..Job::new(StockShape::Cylinder { diameter: 80.0, height: 120.0 }) };
        bar.on_sides(&[(0.0, 40.0), (180.0, 40.0)], &DEPTHS, &format!("a bar, {spin} degrees about its axis"));
    }
}

/// Setup2 leans the round by 30 degrees about X, about the part's centre at Z3.
/// With one part the round would have to lean too, and that is refused by name.
#[test]
fn a_rapid_into_a_round_that_leans_is_held_on_each_side() {
    let stock = StockShape::Cylinder { diameter: 100.0, height: 20.0 };
    let job = Job { turn: [30.0, 0.0, 0.0], parts: 2, ..Job::new(stock) };
    let (s, c) = f64::to_radians(30.0).sin_cos();
    let sides = [(0.0, 50.0), (90.0, 50.0 * c + 3.0 * s), (180.0, 50.0), (270.0, 50.0 * c + 17.0 * s)];
    job.on_sides(&sides, &DEPTHS[..1], "a round");
}

/// A round that already leans in Setup1 does not post, in contact or clear.
#[test]
fn a_round_that_leans_in_the_first_setup_does_not_post() {
    let at = Location { pos: Point3::new(0.0, 0.0, 20.0), rot: quat_from_axis_angle(0, std::f64::consts::FRAC_PI_4) };
    let job = Job { at, ..Job::new(StockShape::Cylinder { diameter: 80.0, height: 60.0 }) };
    for deep in [0.05, -0.05] {
        assert!(job.held(40.0, 0.0, deep, true).1, "{deep} mm in it");
    }
}

/// These were held before, and a clear rapid posted.
#[test]
fn a_whole_round_and_a_box_read_as_before() {
    Job::round(100.0).each_side(50.0, &DEPTHS, "100 mm");
    Job::new(StockShape::Box { dx: 80.0, dy: 80.0, dz: 30.0 }).each_side(40.0, &DEPTHS, "a box");
}
