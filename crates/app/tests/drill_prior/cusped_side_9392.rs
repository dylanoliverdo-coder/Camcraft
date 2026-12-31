//! #9392: Setup1 cuts the top of a plate of 24 x 80 x 30 with a row of slots, so that
//! cusps stand between them, and Setup2 stands the plate on its edge. The tops of the
//! cusps are a side of the stock there. They can stand between two grid lines, and the
//! rapid law read each line at its centre only: a drill that went along that side at
//! rapid, up to 0.2 mm in the cusps, had no finding, and the job posted. The drill, its
//! shank and its holder have one diameter, so the cutter alone is in question.
//!
//! Two more jobs were safe but did not end in a useful time (#9408, review): a side that
//! a 2D Adaptive with a corner radius cut, and cusps in a stock from a model.
//!
//! Provenance: the job of the issue, our own synthetic fixture; no vendor material.
//!
//! Gate map (#9392): covers app::rest (cut_side, round_rim), camcraft_sim::stock_sim
//! (side_reach), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel, SetStock, SetStockSourceOnly,
};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::AdaptiveMethod;
use camcraft_app::operation::{self, AreaControls, Height, OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill, long_mill, slot};

/// The width of the plate, across the slots.
const WIDE: f64 = 24.0;

/// A stock, and what Setup1 cuts from it with one tool. Setup2 stands it on its edge.
fn on_edge(stock: StockShape, mill: Tool, cuts: Vec<OpParams>) -> (World, History) {
    on_edge_with([0.5 * WIDE, 40.0], [10.0, 6.0], stock, mill, cuts)
}

/// The same. `blank`: half the size in X and Y of the model that a stock from a model has.
/// `part`: half the width of the part, and its height.
fn on_edge_with(blank: [f64; 2], part: [f64; 2], stock: StockShape, mill: Tool, cuts: Vec<OpParams>) -> (World, History) {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    let from_model = matches!(stock, StockShape::FromModel { .. });
    if from_model {
        let [x, y] = blank;
        h.execute(&w, ImportModel::from_mesh("blank", cube(Point3::new(-x, -y, 0.0), Point3::new(x, y, 30.0))));
    }
    h.execute(&w, SetStock::new(&w, stock, Default::default()).expect("stock"));
    if from_model {
        h.execute(&w, SetStockSourceOnly::new(&w, true).expect("a raw stock"));
    }
    let thin = Tool { diameter: 12.0, flute_len: 50.0, shank_d: 12.0, shank_len: 30.0, holder_d: 12.0, holder_len: 25.0, ..catalog_tool("DR-0600") };
    for (name, tool) in [("Drill", thin), ("Mill", mill)] {
        h.execute(&w, AddTool::new(&w, name, tool).expect("tool"));
    }
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-part[0], -20.0, 0.0), Point3::new(part[0], 20.0, part[1]))));
    for (i, p) in cuts.into_iter().enumerate() {
        let name = format!("Cut{i}");
        let past = matches!(p, OpParams::Adaptive2D { .. });
        let src = if matches!(p, OpParams::Finish3D { .. }) { SrcRef::Entity("part".into()) } else { SrcRef::Stock };
        h.execute(&w, CreateOperation::new(&w, &name, "Mill", src, p.clone()).expect("cut"));
        if past {
            // Past the stock on each side: no corner of it stays.
            let area = AreaControls { extension: 8.0, ..Default::default() };
            h.execute(&w, EditOperationParams::with_area(&w, &name, p, area).expect("area"));
        }
        h.execute(&w, GenerateOperation::new(&w, &name).expect("cut path"));
    }
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [90.0, 0.0, 0.0]).expect("turn"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    (w, h)
}

/// Each hop of `in_it` mm in the side is held, and each one of `clear` posts. `top`: the
/// height of that side in Setup1, and `middle` the height that the turn is about.
fn hops((w, mut h): (World, History), (top, middle): (f64, f64), in_it: &[f64], clear: &[f64], job: &str) {
    // The clear ones first: a finding of one operation holds the post of all.
    for (n, deep) in clear.iter().map(|c| -c).chain(in_it.iter().copied()).enumerate() {
        let out = top - middle + 6.0 - deep;
        let mut params = drill(0.0, 12.0, 6.0);
        let OpParams::Drill { holes, clearance_z, .. } = &mut params else { panic!("a drill") };
        *clearance_z = Height::fixed(60.0);
        for (hole, t) in holes.iter_mut().zip([-30.0, 30.0]) {
            hole.xy = Point2::new(t, -out);
        }
        let name = format!("Drill{n}");
        h.execute(&w, CreateOperation::new(&w, &name, "Drill", SrcRef::Entity("part".into()), params).expect("drill"));
        h.execute(&w, GenerateOperation::new(&w, &name).expect("drill path"));
        let tp = model::toolpath_of(&w, &model::find_by_name(&w, &name).expect("op")).expect("path");
        let named = tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. }));
        let post = posting::post_setup_unwritten(&w).map(|_| ()).map_err(|e| format!("{e:?}"));
        let what = format!("{job}, top Z{top}: {deep} mm in: {:?}, {post:?}", tp.warnings);
        assert_eq!(named, deep > 0.0, "{what}");
        assert_eq!(post.is_err(), deep > 0.0, "{what}");
    }
}

/// Slots along Y with a ball of 12 mm, one beside the other over the whole plate.
struct Cusps {
    /// From slot to slot, mm.
    step: f64,
    /// All slots together, along X.
    shift: f64,
    /// The height of the cusp tops.
    top: f64,
}

impl Cusps {
    fn row_in(&self, stock: StockShape, in_it: &[f64], clear: &[f64]) {
        let sag = 6.0 - (36.0 - self.step * self.step / 4.0).sqrt();
        let ball = Tool { kind: ToolKind::BallNose, diameter: 12.0, corner_r: 6.0, shank_d: 12.0, ..long_mill() };
        let cut = |i: i32| {
            let at = -18.0 + self.shift + self.step * f64::from(i);
            let mut p = slot(at, 12.0);
            let OpParams::Slot { a, b, top_z, bottom_z, floor_radius, .. } = &mut p else { panic!("a slot") };
            (*a, *b, *floor_radius) = (Point2::new(at, -55.0), Point2::new(at, 55.0), 6.0);
            (*top_z, *bottom_z) = (Height::fixed(30.0), Height::fixed(self.top - sag));
            p
        };
        let cuts = (0..=((36.0 / self.step) as i32)).map(cut).collect();
        // The part alone has its middle at Z3; the model of the stock has it at Z15.
        let middle = if matches!(stock, StockShape::FromModel { .. }) { 15.0 } else { 3.0 };
        hops(on_edge(stock, ball, cuts), (self.top, middle), in_it, clear, &format!("step {}, shift {}", self.step, self.shift));
    }

    /// Each hop of `in_it` mm in the cusp tops is held, and each one of `clear` posts.
    fn row(&self, in_it: &[f64], clear: &[f64]) {
        self.row_in(StockShape::Box { dx: WIDE, dy: 80.0, dz: 30.0 }, in_it, clear);
    }
}

/// The rows of the issue that posted, and a clear hop at each.
#[test]
fn a_rapid_into_the_cusps_is_held() {
    for (step, shift) in [(6.0, 0.0), (6.0, 0.5), (6.0, 0.625), (3.0, 0.0), (3.0, 0.625)] {
        Cusps { step, shift, top: 28.0 }.row(&[0.05, 0.1, 0.2], &[0.05]);
    }
}

/// The place of the cusp tops in their cell: half a cell on the side does not hold each.
/// At 28.3 and 28.4 the body keeps a column up to 0.2 mm past the tops, and no side moves
/// in from its columns: a hop is clear only past that column.
#[test]
fn the_cusps_are_held_at_each_height() {
    for i in 1..8 {
        let clear = if matches!(i, 3 | 4) { 0.25 } else { 0.05 };
        Cusps { step: 6.0, shift: 0.625, top: 28.0 + 0.1 * f64::from(i) }.row(&[0.05, 0.15], &[clear]);
    }
}

/// Two cells from cusp to cusp: each grid line reads the same height.
#[test]
fn close_cusps_are_held() {
    Cusps { step: 1.5, shift: 0.625, top: 28.0 }.row(&[0.02], &[0.05]);
}

/// The job of the review of #9408: a 2D Adaptive with a corner radius of 1 mm cuts the top
/// of the stock in hundreds of short and round moves, with ridges up to Z28.08 between them
/// (read on a grid of 0.1 mm: 28.072). Each move can leave a flank,
/// so the side was read to the last 0.0025 mm, and Generate of the drill did not end in 12
/// minutes. The number of reads has its own pin in `camcraft_sim` (`side_reach_tests`).
#[test]
fn a_side_that_an_adaptive_with_a_corner_radius_cut_is_held() {
    let bull = Tool { kind: ToolKind::BullNose, diameter: 12.0, corner_r: 1.0, shank_d: 12.0, ..long_mill() };
    let mut p = operation::retype_params(&slot(0.0, 12.0), OpType::Adaptive2D.ordinal());
    let OpParams::Adaptive2D { top_z, bottom_z, stepdown, method, .. } = &mut p else { panic!("an adaptive") };
    (*top_z, *bottom_z, *stepdown, *method) = (Height::fixed(30.0), Height::fixed(28.0), 4.0, AdaptiveMethod::Trochoidal);
    let (w, h) = on_edge(StockShape::Box { dx: 40.0, dy: 40.0, dz: 30.0 }, bull, vec![p]);
    let path = model::toolpath_of(&w, &model::find_by_name(&w, "Cut0").expect("op")).expect("path");
    assert!(path.path.moves.len() > 200, "the job must have many moves: {}", path.path.moves.len());
    // The body keeps a column past the ridges here, as in `the_cusps_are_held_at_each_height`.
    hops((w, h), (28.08, 3.0), &[0.05], &[0.25], "adaptive");
}

/// A stock from a model: each of its faces counts as one that can have a flank.
#[test]
fn cusps_in_a_stock_from_a_model_are_held() {
    let stock = StockShape::FromModel { source: "blank".into() };
    Cusps { step: 6.0, shift: 0.625, top: 28.0 }.row_in(stock, &[0.05], &[0.05]);
}

/// The job of the third review of #9408: a stock from a model that a 2D Adaptive with a corner
/// radius cut. Each read of an uncut face spent the budget of its rays, and what was in the
/// air proved nothing: Generate of the drill did not end, also after these 41 moves. The limit
/// of that work has its own pin in `rest/unseen_tests.rs`. A clear hop near the face can be
/// refused here, as before.
#[test]
fn an_adaptive_in_a_stock_from_a_model_ends() {
    let bull = Tool { kind: ToolKind::BullNose, diameter: 12.0, corner_r: 1.0, shank_d: 12.0, ..long_mill() };
    let mut p = operation::retype_params(&slot(0.0, 12.0), OpType::Adaptive2D.ordinal());
    let OpParams::Adaptive2D { top_z, bottom_z, stepdown, .. } = &mut p else { panic!("an adaptive") };
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(28.0), 4.0);
    let (w, h) = on_edge_with([10.0, 10.0], [10.0, 6.0], StockShape::FromModel { source: "blank".into() }, bull, vec![p]);
    hops((w, h), (28.0, 15.0), &[0.2], &[], "adaptive in a model");
}

/// The same review: a ball finish of the top, in passes along the side. A ray across the
/// passes meets each ridge, so the side read as uncut stock from 40 x 40 mm on, and a clear hop
/// was refused. `camcraft_sim` has the pins of the side itself, in the two directions.
#[test]
fn a_hop_beside_a_ball_finish_posts() {
    let ball = Tool { kind: ToolKind::BallNose, diameter: 12.0, corner_r: 6.0, shank_d: 12.0, ..long_mill() };
    let mut p = operation::seed_params(OpType::Finish3D.ordinal());
    let OpParams::Finish3D { pattern, direction_angle, stepover, clearance_z, top_z, bottom_z, .. } = &mut p else { panic!("a finish") };
    (*pattern, *direction_angle, *stepover) = (FinishPattern::Parallel, 0.0, Some(0.5));
    (*clearance_z, *top_z, *bottom_z) = (Height::fixed(50.0), Height::fixed(30.0), Height::fixed(27.0));
    let (w, h) = on_edge_with([0.0; 2], [20.0, 28.0], StockShape::Box { dx: 40.0, dy: 40.0, dz: 30.0 }, ball, vec![p]);
    // The ridges stand 0.0052 mm over the face.
    hops((w, h), (28.0052, 14.0), &[0.05], &[0.05], "ball finish");
}
