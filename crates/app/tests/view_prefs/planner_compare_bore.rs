//! #4889: Bore under both planners. One job of round holes, generated on v1
//! and on v2 through the application, each path read by the independent measure
//! of `motion/tests/kernel_laws/bore_measure.rs` (built from the emitted moves,
//! the holes and the stock only). The usual jobs of the page are here; the
//! steel, the stock that was cut or carried, the drills ahead, the staleness and
//! the post are in `planner_compare_bore_cases.rs`.
//! Provenance: our own tests, specced from the plan of the issue.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::BoreStrategy;
use camcraft_app::operation::planner_choice::{V2_EXPERIMENTAL, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{cl::Toolpath, model};
use flecs_ecs::prelude::World;

pub(super) use super::super::{OP, Planned, cached};
use super::circular::measure as circular_measure;
#[path = "../../../motion/tests/kernel_laws/bore_measure.rs"]
mod bore_measure;
#[path = "planner_compare_bore_cases.rs"]
mod cases;
#[path = "planner_compare_bore_drills.rs"]
mod drills;
#[path = "planner_compare_bore_edges.rs"]
mod edges;
#[path = "planner_compare_bore_places.rs"]
mod places;

use bore_measure::{BoreReport, Rule, measure_bore};
pub(super) use super::circular::{path_of, refusal};

pub(super) const EM6: &str = "EM-0600-4FL";
pub(super) const EM10: &str = "EM-1000-4FL";
pub(super) const CLEAR: f64 = 60.0;
pub(super) const PART: &str = "part";
pub(super) type Edit = fn(&mut OpParams);

/// One job: the block of stock `[x, y, z]` with its lower corner at `at`, the part with its holes, the tool and the edit
/// of the seeded Bore.
#[derive(Clone)]
pub(super) struct Fix {
    pub stock: [f64; 3],
    pub z0: f64,
    pub top: f64,
    pub holes: Vec<Hole>,
    pub sides: usize,
    pub tool: &'static str,
    /// False: the tool does not cut at its centre.
    pub centre: bool,
    pub edit: Edit,
}

pub(super) fn hole(x: f64, y: f64, d: f64, mouth: f64, floor: f64) -> Hole {
    Hole { xy: Point2::new(x, y), radius: 0.5 * d, entry_z: mouth, floor_z: floor, through: floor <= 0.0, stepped: false }
}

impl Fix {
    /// A block of 60 x 60 with one hole of `d` at its middle, from `top` to `floor` (0: through).
    pub(super) fn one(tool: &'static str, d: f64, top: f64, floor: f64) -> Self {
        Self { stock: [60.0, 60.0, top], z0: 0.0, top, holes: vec![hole(0.0, 0.0, d, top, floor)], sides: 128, tool, centre: true, edit: |_| {} }
    }
    pub(super) fn with(mut self, change: impl Fn(&mut Self)) -> Self {
        change(&mut self);
        self
    }
    fn tool(&self) -> Tool {
        let t = catalog().into_iter().find(|(n, _)| *n == self.tool).map(|(_, t)| t).expect("catalog");
        Tool { center_cutting: self.centre, ..t }
    }
}

/// Set one helix a hole with this pitch, or keep the rings.
pub(super) fn helical(p: &mut OpParams) {
    let OpParams::Bore { strategy, stepdown, .. } = p else { return };
    (*strategy, *stepdown) = (BoreStrategy::Helical { spring_pass: false }, 1.0);
}

/// The part: a tile of 60 x 60 from Z0 for each hole, with its mouth as the top of the tile.
fn part(f: &Fix) -> Mesh {
    let mut out: Vec<Triangle> = Vec::new();
    for h in &f.holes {
        let (cx, cy, r, top, floor, n) = (h.xy.x, h.xy.y, h.radius, h.entry_z, h.floor_z.max(0.0), f.sides);
        let dir = |i: usize| (std::f64::consts::TAU * (i % n) as f64 / n as f64).sin_cos();
        let inner = |i: usize, z: f64| Point3::new(cx + r * dir(i).1, cy + r * dir(i).0, z);
        let outer = |i: usize, z: f64| {
            let (y, x) = dir(i);
            let s = x.abs().max(y.abs());
            Point3::new(cx + x * 30.0 / s, cy + y * 30.0 / s, z)
        };
        for i in 0..n {
            let j = i + 1;
            let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| out.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
            quad(inner(j, top), inner(i, top), outer(i, top), outer(j, top));
            quad(inner(i, top), inner(j, top), inner(j, floor), inner(i, floor));
            quad(outer(j, top), outer(i, top), outer(i, 0.0), outer(j, 0.0));
            if h.floor_z > 0.0 {
                out.push(Triangle::new(Point3::new(cx, cy, floor), inner(i, floor), inner(j, floor)));
                out.push(Triangle::new(Point3::new(cx, cy, 0.0), outer(j, 0.0), outer(i, 0.0)));
            } else {
                quad(inner(i, 0.0), inner(j, 0.0), outer(j, 0.0), outer(i, 0.0));
            }
        }
    }
    Mesh::from_facets(out)
}

/// The world of the job without its operation.
pub(super) fn base(f: &Fix) -> (World, History) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh(PART, part(f)));
    let [dx, dy, dz] = f.stock;
    let at = Location { pos: Point3::new(0.0, 0.0, f.z0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz }, at).expect("stock"));
    h.execute(&world, AddTool::new(&world, f.tool, f.tool()).expect("tool"));
    (world, h)
}

/// The seeded Bore of the page on the tool, with a fixed clearance plane, then the edit of the job.
pub(super) fn params(world: &World, f: &Fix) -> OpParams {
    let mut p = operation::seed_params(OpType::Bore.ordinal());
    operation::seed_for_tool(world, &mut p, &f.tool());
    if let OpParams::Bore { clearance_z, holes, .. } = &mut p {
        (*clearance_z, *holes) = (Height::fixed(CLEAR), f.holes.clone());
    }
    (f.edit)(&mut p);
    p
}

pub(super) fn add(world: &World, h: &mut History, f: &Fix) {
    h.execute(world, CreateOperation::new(world, OP, f.tool, SrcRef::Entity(PART.into()), params(world, f)).expect("create the Bore"));
}

/// The operation of `world` generated under one Settings choice: its path, or the refusal text.
pub(super) fn generated(world: &World, h: &mut History, v2: bool) -> Planned {
    super::circular::generated(world, h, v2)
}

pub(super) fn under(f: &Fix, v2: bool) -> (World, Planned) {
    let (world, mut h) = base(f);
    add(&world, &mut h, f);
    let planned = generated(&world, &mut h, v2);
    (world, planned)
}

/// The jobs of the measure: the parameters as they are typed, the real bands of the catalog tool, the stock.
pub(super) fn holes_of(f: &Fix) -> Vec<bore_measure::Hole> {
    let (world, _) = base(f);
    let t = f.tool();
    let OpParams::Bore { stock_to_leave, stepdown, feed, plunge_feed, climb, break_through, strategy, links, holes, entry, bottom_z, .. } = params(&world, f) else { panic!("a Bore") };
    let (shank, [dx, dy, dz]) = (t.flute_len + t.shank_len, f.stock);
    let run = break_through.unwrap_or(1.0);
    assert!(bottom_z.is_none(), "the measure reads the floors of the holes");
    let one = |h: &Hole| {
        let r = 0.5 * t.diameter;
        let rc = h.radius - stock_to_leave - r;
        let job = circular_measure::Job {
            c: [h.xy.x, h.xy.y],
            bore: h.radius,
            leave: stock_to_leave,
            r,
            stock: [-0.5 * dx, -0.5 * dy, 0.5 * dx, 0.5 * dy],
            top: f.z0 + dz,
            bottom: f.z0,
            patches: Vec::new(),
            floor: if h.through { h.floor_z - run } else { h.floor_z },
            stepdown,
            feed,
            plunge_feed,
            clearance: CLEAR,
            climb,
            plunge_r: if entry == camcraft_app::machining3d::Entry3D::Plunge { r } else { 0.0 },
            helix_deg: links.ramp_angle,
            slot_mm: 3.0,
            contact: if rc < r { 180.0 } else { 125.0 },
            wall_stock: 0.2,
            jaws: Vec::new(),
            bands: vec![(0.0, t.flute_len, r), (t.flute_len, shank, 0.5 * t.shank_d), (shank, shank + t.holder_len, 0.5 * t.holder_d)],
        };
        let rule = match strategy {
            BoreStrategy::Rings if entry == camcraft_app::machining3d::Entry3D::Helix => Rule::RingsByHelix { deg: if f.centre { 10.0 } else { 3.0 } },
            BoreStrategy::Rings => Rule::Rings,
            BoreStrategy::Helical { spring_pass } => Rule::Helix { pitch: stepdown, circles: 1 + usize::from(spring_pass) },
        };
        bore_measure::Hole { job, rule }
    };
    holes.iter().map(one).collect()
}

pub(super) fn warnings(world: &World) -> Vec<camcraft_app::verify::Warning> {
    let e = model::find_by_name(world, OP).expect("op");
    model::toolpath_of(world, &e).expect("path").warnings.clone()
}

/// The path on V2: marked experimental, with no warning of the shared laws, and clean by the measure of `holes`.
pub(super) fn clean(label: &str, (world, planned): (World, Planned), holes: &[bore_measure::Hole]) -> (Toolpath, BoreReport) {
    let path = path_of(planned, label);
    assert!(path.notes.iter().any(|n| n.starts_with(V2_EXPERIMENTAL)), "{label}: marked experimental: {:?}", path.notes);
    let r = measure_bore(&path.moves, holes);
    eprintln!("V2 | {label} | {} | {:?}", r.line(), path.notes);
    assert_eq!(r.problems(holes), Vec::<String>::new(), "{label}: {}", r.line());
    assert!(warnings(&world).is_empty(), "{label}: the shared laws are silent on V2: {:?}", warnings(&world));
    (path, r)
}

/// The usual jobs of the page on both planners. The numbers of both are printed for the record.
#[test]
fn the_usual_bores_are_planned_and_have_no_mark_on_the_wall() {
    let tall = |f: Fix, stock: f64| f.with(|f| f.stock[2] = stock);
    let jobs = [
        ("1: default D20 x 12, stock 2 over it", tall(Fix::one(EM10, 20.0, 20.0, 8.0), 22.0), vec![17.0, 12.0, 8.0]),
        ("D16 through 20, rings", Fix::one(EM10, 16.0, 20.0, 0.0), vec![15.0, 10.0, 5.0, -1.0]),
        ("D50 through 20, rings", Fix::one(EM10, 50.0, 20.0, 0.0), vec![15.0, 10.0, 5.0, -1.0]),
        ("D11 x 7, D6, rings", Fix::one(EM6, 11.0, 20.0, 13.0), vec![15.0, 13.0]),
        ("2: D16 through 20, helical", Fix { edit: helical, ..Fix::one(EM10, 16.0, 20.0, 0.0) }, vec![-1.0]),
        ("3: D11 x 7, D6, helical", Fix { edit: helical, ..Fix::one(EM6, 11.0, 20.0, 13.0) }, vec![13.0]),
        ("12: stock 5 over the mouth, helical", tall(Fix { edit: helical, ..Fix::one(EM10, 16.0, 20.0, 8.0) }, 25.0), vec![8.0]),
        ("12: stock 5 over the mouth, rings", tall(Fix::one(EM10, 20.0, 20.0, 8.0), 25.0), vec![20.0, 15.0, 10.0, 8.0]),
    ];
    for (name, f, levels) in jobs {
        let holes = holes_of(&f);
        let was = measure_bore(&path_of(under(&f, false).1, name).moves, &holes);
        eprintln!("old | {name} | {:?} {}", was.problems(&holes), was.line());
        let (path, r) = clean(name, under(&f, true), &holes);
        assert_eq!(r.holes[0].0.levels, levels, "{name}");
        assert!(["mark on the wall", "wall mark"].iter().any(|n| was.has(&holes, n)), "{name}: the old path has a corner on the wall or lifts from it");
        eprintln!("TIME | {name} | old {:.1} s, V2 {:.1} s, {} moves", was.time_s, r.time_s, path.moves.len());
    }
}
