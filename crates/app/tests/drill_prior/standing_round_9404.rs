//! #9404: a round bar of the setup before that still stands beside the own small
//! block of this setup. The first traverse goes over that bar too, and its top was
//! read from the mesh of 32 sides: 0.72 mm too low on 300 mm with a side of the
//! mesh on top. A clearance height between the two tops posted.
//!
//! Provenance: our own synthetic fixtures; no vendor material.
//!
//! Gate map (#9404): covers app::operation (standing_top, round_top, first_traverse_live,
//! empty_block), sim::verify (round_bar), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, cylinder, quat_from_axis_angle, quat_mul, transform_point};
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt, empty_block, first_traverse_entity_warnings};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{StockSource, effective};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::declared_over_9073::probe;
use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The turn of the bar about its own axis, in degrees: a corner of the mesh on
/// top, or the middle of a side there.
const TURNS: [f64; 2] = [0.0, 5.625];
const LENGTH: f64 = 120.0;

/// What stands in Setup1.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Bar {
    Round,
    /// A model that is a real prism of 32 sides.
    Model,
    Box,
}

/// How the bar stands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// On its side along Y, on Z0.
    Lying,
    /// On its end, on Z0. The tool of Setup2 comes from the side.
    Upright,
}

/// What runs in Setup1.
#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    /// The bar stands uncut, and only a note names it. The job posts for each turn.
    Nothing,
    Drill,
    Probe,
}

struct Job {
    bar: Bar,
    way: Way,
    dia: f64,
    turn: f64,
    first: First,
}

const LYING: Job = Job { bar: Bar::Round, way: Way::Lying, dia: 300.0, turn: 0.0, first: First::Probe };

/// What was read of `Op2`: the tops that `FirstTraverseLow` names, the refusal of
/// the post, and the notes about an empty setup.
struct Said {
    tops: Vec<f64>,
    post: Option<String>,
    notes: Vec<String>,
}

impl Job {
    fn at(&self) -> Location {
        let spin = quat_from_axis_angle(2, self.turn.to_radians());
        match self.way {
            Way::Lying => Location { pos: Point3::new(0.0, -LENGTH / 2.0, self.dia / 2.0), rot: quat_mul(quat_from_axis_angle(0, -std::f64::consts::FRAC_PI_2), spin) },
            Way::Upright => Location { pos: Point3::ZERO, rot: spin },
        }
    }

    fn stand(&self, w: &World, h: &mut History) {
        let (dia, at) = (self.dia, self.at());
        match self.bar {
            Bar::Round => h.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: dia, height: LENGTH }, at).expect("the bar")),
            Bar::Box => h.execute(w, SetStock::new(w, StockShape::Box { dx: dia, dy: LENGTH, dz: dia }, Location::default()).expect("a box")),
            Bar::Model => {
                let there = |p| transform_point(p, at.pos, at.rot);
                let facets = cylinder(dia, LENGTH, 32).facets.iter().map(|t| Triangle::new(there(t.a), there(t.b), there(t.c))).collect();
                h.execute(w, ImportModel::from_mesh("blank", Mesh::from_facets(facets)));
                h.execute(w, SetStock::new(w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("a model"));
            }
        }
    }

    /// Setup1 has the bar. Setup2 is in the same hold and has its own block of
    /// 20 mm beside the bar, with one hole in it at `clearance`.
    fn read(&self, clearance: f64) -> Said {
        let w = camcraft_app::world::new_world();
        let mut h = History::default();
        let x = self.dia / 2.0 + 13.0;
        let thin = Tool { diameter: 6.0, flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, holder_d: 6.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
        h.execute(&w, AddTool::new(&w, "Drill", thin).expect("tool"));
        h.execute(&w, AddTool::new(&w, "Mill", long_mill()).expect("tool"));
        h.execute(&w, AddTool::new(&w, "PRB-0400", catalog_tool("PRB-0400")).expect("tool"));
        h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
        self.stand(&w, &mut h);
        h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(x - 9.0, -9.0, 0.0), Point3::new(x + 9.0, 9.0, 10.0))));
        let high = self.dia.max(LENGTH) + 20.0;
        let first = match self.first {
            First::Nothing => None,
            First::Drill => Some(("Drill", hole_at(x, 20.0, high))),
            First::Probe => Some(("PRB-0400", probe_at([x + 6.0, 6.0, 10.0], high))),
        };
        if let Some((tool, params)) = first {
            h.execute(&w, CreateOperation::new(&w, "Op1", tool, SrcRef::Entity("part".into()), params).expect("create"));
            h.execute(&w, GenerateOperation::new(&w, "Op1").expect("generate"));
        }
        h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        if effective(&w, "Setup2") != Some(StockSource::Own) {
            h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("its own stock"));
        }
        h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 20.0, dy: 20.0, dz: 20.0 }, Location { pos: Point3::new(x, 0.0, 0.0), ..Location::default() }).expect("the own block"));
        let (tool, src, params) = match self.way {
            Way::Lying => ("Drill", SrcRef::Entity("part".into()), hole_at(x, 20.0, clearance)),
            Way::Upright => ("Mill", SrcRef::Stock, side_slot(self.dia / 2.0, clearance)),
        };
        h.execute(&w, CreateOperation::new(&w, "Op2", tool, src, params).expect("create"));
        h.execute(&w, GenerateOperation::new(&w, "Op2").expect("generate"));
        let op = model::find_by_name(&w, "Op2").expect("op");
        let tops = first_traverse_entity_warnings(&w, &op).into_iter().filter_map(|x| match x {
            Warning::FirstTraverseLow { top_mm, fixture: false, .. } => Some(top_mm),
            _ => None,
        });
        Said {
            tops: tops.collect(),
            post: posting::post_setup_unwritten(&w).err().map(|e| format!("{e:?}")),
            notes: empty_block::warnings(&w).into_iter().map(|n| n.message).collect(),
        }
    }
}

/// One 6 mm hole at X `x`, 3 mm deep from Z `top`, with Clearance and Retract at `clearance`.
fn hole_at(x: f64, top: f64, clearance: f64) -> OpParams {
    let mut params = drill(0.0, clearance, 3.0);
    if let OpParams::Drill { holes, clearance_z, top_z, .. } = &mut params {
        let one = holes[0];
        *holes = vec![camcraft_app::drilling::Hole { xy: Point2::new(x, 0.0), entry_z: top, floor_z: top - 5.0, ..one }];
        (*clearance_z, *top_z) = (Height::fixed(clearance), Height::fixed(top));
    }
    params
}

/// A touch of the top of the part.
fn probe_at(at: [f64; 3], clearance: f64) -> OpParams {
    let mut params = probe();
    if let OpParams::Probe { clearance_z, target, .. } = &mut params {
        (*clearance_z, *target) = (Height::fixed(clearance), at);
    }
    params
}

/// A slot on a plane that is square to -Y, near Z `side` of that plane.
fn side_slot(side: f64, clearance: f64) -> OpParams {
    let mut params = slot(0.0, 6.0);
    if let OpParams::Slot { a, b, clearance_z, top_z, bottom_z, tilt, .. } = &mut params {
        (*a, *b) = (Point2::new(0.0, 50.0), Point2::new(0.0, 70.0));
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(clearance), Height::fixed(side - 1.0), Height::fixed(side - 3.0));
        *tilt = Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    params
}

/// The bar of the program sim is a grid: at the middle of a cell its top is 0.0001 mm
/// under the round.
fn near(got: &[f64], want: f64) -> bool {
    got.len() == 1 && (got[0] - want).abs() < 1e-3
}

/// The rows of the issue, at 100 mm and at 300 mm. The clear job posts with a corner of
/// the mesh on top. The program sim takes no bar that is turned about its own axis, so
/// there the path gate (#9175) holds each job, also a clear one, by its own words.
#[test]
fn a_clearance_under_the_true_top_of_a_standing_bar_is_held() {
    let mut bad = Vec::new();
    for (first, dia, turn) in [First::Probe, First::Drill].into_iter().flat_map(|f| [100.0, 300.0].into_iter().flat_map(move |d| TURNS.map(|t| (f, d, t)))) {
        for under in [1.0, 0.6, 0.2, 0.05, -0.05] {
            let said = Job { first, dia, turn, ..LYING }.read(dia - under);
            let (low, refused) = (under > 0.0, turn != 0.0);
            let tops = if low { near(&said.tops, dia) } else { said.tops.is_empty() };
            if !tops || said.post.is_some() != (low || refused) {
                bad.push(format!("{first:?} {dia} mm turned {turn}, {under} mm under: tops {:?}, post {:?}", said.tops, said.post));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A box and a prism of 32 real sides are exact as they are.
#[test]
fn a_box_and_a_model_of_flat_sides_keep_their_tops() {
    let flat = 150.0 + 150.0 * TURNS[1].to_radians().cos();
    for (bar, turn, top) in [(Bar::Box, 0.0, 300.0), (Bar::Model, TURNS[1], flat), (Bar::Model, 0.0, 300.0)] {
        for (under, held) in [(0.05, true), (-0.05, false)] {
            let said = Job { bar, turn, ..LYING }.read(top - under);
            assert_eq!(near(&said.tops, top), held, "{bar:?} turned {turn}, {under} mm under: {:?}", said.tops);
            assert_eq!(said.post.is_some(), held, "{bar:?} turned {turn}, {under} mm under: {:?}", said.post);
        }
    }
}

/// A tool from the side meets an upright bar at its round, not at a side of the mesh.
#[test]
fn a_side_plane_reads_the_round_of_an_upright_bar() {
    for turn in TURNS {
        for (under, held) in [(0.6, true), (0.05, true), (-0.05, false)] {
            let said = Job { way: Way::Upright, turn, ..LYING }.read(150.0 - under);
            assert_eq!(near(&said.tops, 150.0), held, "turned {turn}, {under} mm under: {:?}", said.tops);
            assert_eq!(said.tops.is_empty(), !held, "turned {turn}, {under} mm under: {:?}", said.tops);
        }
    }
}

/// With no operation in Setup1 the bar holds nothing: the job posts for each turn, and
/// the note (#9357) names the true top.
#[test]
fn the_note_of_an_empty_setup_names_the_true_top() {
    for turn in TURNS {
        for (under, told) in [(0.6, true), (0.05, true), (-0.05, false)] {
            let said = Job { turn, first: First::Nothing, ..LYING }.read(300.0 - under);
            assert!(said.tops.is_empty() && said.post.is_none(), "turned {turn}, {under} mm under: {:?} {:?}", said.tops, said.post);
            assert_eq!(said.notes.len(), usize::from(told), "turned {turn}, {under} mm under: {:?}", said.notes);
            assert!(said.notes.iter().all(|n| n.contains("Z 300 mm")), "turned {turn}, {under} mm under: {:?}", said.notes);
        }
    }
}
