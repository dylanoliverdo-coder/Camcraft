//! #7667: every finding of the radial field law stands beside the flute
//! pass, on the machine whose posted words turn another way than the pose
//! letters. An earlier form of the PR took a finding away where the posted
//! words read clear. The jobs here are the ones that showed it: main holds
//! each program for a turn that is not posted, and a shank or a rapid does
//! strike on another move, which no law names.
//!
//! - `F 226`: the shank 0.3 mm in standing stock; held for a rapid.
//! - `C 560`: the first positioning goes through the bar; held for a shank.
//! - `O 5355`: the shank 0.1 mm in standing stock, on a lone A.
//! - `D 516` (a lone A), `D 125`, `E 575`: held either way, but findings at
//!   moves with a real contact were lost.
//! - `E 462`: the flute 0.28 mm in a keyway's edge, which the field law does
//!   not judge: the flute pass alone holds it.
//!
//! Provenance: our own bars, tools and machine files; no vendor material.

use std::f64::consts::{FRAC_PI_2, TAU};

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupWcsFromPivot, SetStock};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::{kind_and_move, rotary_hits, Cutter, RotaryAxis, RotaryLaw, Warning};

use super::rotary_parallel_non_round::MICROARC;

const HORIZONTAL: &str = "Horizontal 5-axis A/B (G550-style, MMS2)";

type Outline = Vec<(f64, f64)>;

/// The outline turned by `a`, radians.
fn turned(o: &[(f64, f64)], a: f64) -> Outline {
    let (s, c) = a.sin_cos();
    o.iter().map(|&(y, z)| (c * y - s * z, s * y + c * z)).collect()
}

/// An oval of `n` chords, half axes `r` and `q r`.
fn oval(n: u32, r: f64, q: f64) -> Outline {
    (0..n).map(|i| (TAU * f64::from(i) / f64::from(n)).sin_cos()).map(|(s, c)| (r * c, q * r * s)).collect()
}

/// A round bar with a keyway `w` wide, `d` deep from its rims.
fn keyway(r: f64, w: f64, d: f64) -> Outline {
    let a = (0.5 * w / r).asin();
    let floor = (r * r - 0.25 * w * w).sqrt() - d;
    let mut o: Outline = (0..=64).map(|i| (FRAC_PI_2 + a + (TAU - 2.0 * a) * f64::from(i) / 64.0).sin_cos()).map(|(s, c)| (r * c, r * s)).collect();
    o.extend([(0.5 * w, floor), (-0.5 * w, floor)]);
    o
}

/// A round bar of radius `b` with two thin fins, `w` wide, out to `r`.
fn finned(r: f64, b: f64, w: f64) -> Outline {
    let a = (0.5 * w / b).asin();
    let half = |c: f64| {
        let fin = turned(&[(r, -0.5 * w), (r, 0.5 * w)], c);
        let span = 0.5 * TAU - 2.0 * a;
        fin.into_iter().chain((0..=24).map(move |i| (c + a + span * f64::from(i) / 24.0).sin_cos()).map(move |(s, k)| (b * k, b * s)))
    };
    half(0.0).chain(half(0.5 * TAU)).collect()
}

/// The outline from `a` to `b` along X, closed ends.
fn prism(o: &[(f64, f64)], a: f64, b: f64) -> Vec<Triangle> {
    let at = |x: f64, (y, z): (f64, f64)| Point3::new(x, y, z);
    let sides = o
        .iter()
        .zip(o.iter().cycle().skip(1))
        .flat_map(|(&p, &q)| {
            [
                Triangle::new(at(a, p), at(a, q), at(b, q)),
                Triangle::new(at(a, p), at(b, q), at(b, p)),
            ]
        });
    sides.chain(ears(o).into_iter().flat_map(|[p, q, r]| [Triangle::new(at(b, p), at(b, q), at(b, r)), Triangle::new(at(a, p), at(a, r), at(a, q))])).collect()
}

/// The outline (counter-clockwise) cut into triangles, ear by ear.
fn ears(o: &[(f64, f64)]) -> Vec<[(f64, f64); 3]> {
    let turn = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut left = o.to_vec();
    let mut cut = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let at = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        let ear = |i: &usize| {
            let [a, b, c] = at(*i);
            let inside = |&q: &(f64, f64)| ![a, b, c].contains(&q) && turn(a, b, q) >= -1e-10 && turn(b, c, q) >= -1e-10 && turn(c, a, q) >= -1e-10;
            turn(a, b, c) > 1e-10 && !left.iter().any(inside)
        };
        let i = (0..n).find(ear).expect("a simple outline has an ear");
        cut.push(at(i));
        left.remove(i);
    }
    cut.push([left[0], left[1], left[2]]);
    cut
}

/// One job: a bar with its axis on X (`along_y`: on Y), its stock, a ball.
struct Job {
    machine: &'static str,
    along_y: bool,
    part: Vec<Triangle>,
    stock: Vec<Triangle>,
    /// Diameter, flute, shank diameter, shank length, holder diameter.
    ball: [f64; 5],
    tolerance: f64,
    clearance: f64,
    top: f64,
    climb: bool,
    lead: Option<f64>,
    /// Stepover and retract of a Rotary Parallel; else Rotary Contour.
    parallel: Option<(f64, f64)>,
}

/// A round blank of diameter `d` from `a` to `b`.
fn blank(d: f64, a: f64, b: f64) -> Vec<Triangle> {
    prism(&oval(32, 0.5 * d, 1.0), a, b)
}

fn on_y(f: &[Triangle]) -> Vec<Triangle> {
    let y = |p: Point3| Point3::new(p.z, p.x, p.y);
    f.iter().map(|t| Triangle::new(y(t.a), y(t.b), y(t.c))).collect()
}

/// The blocking findings of the generated job, and the ones that the field
/// law gives on the same path, part and stock.
fn found(job: Job) -> (Vec<Warning>, Vec<Warning>) {
    let world: World = camcraft_app::world::new_world();
    let mut h = History::default();
    let turn = |f: Vec<Triangle>| if job.along_y { on_y(&f) } else { f };
    let (part, stock) = (turn(job.part), turn(job.stock));
    let [diameter, flute_len, shank_d, shank_len, holder_d] = job.ball;
    let base = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    let tool = Tool { diameter, corner_r: 0.5 * diameter, flute_len, shank_d, shank_len, holder_d, holder_len: 30.0, ..base };
    h.execute(&world, LoadMachine::builtin(&world, job.machine).expect("machine"));
    for (name, mesh) in [("bar", &part), ("raw", &stock)] {
        h.execute(&world, ImportModel::from_mesh(name, Mesh::from_facets(mesh.clone())));
    }
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "raw".into() }, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, AddTool::new(&world, "ball", tool.clone()).expect("tool"));
    let line = if job.along_y { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let pass_lead = job.lead.map_or_else(Default::default, |radius| RotaryLead::Tangential { radius });
    let (tolerance, clearance_z, top_z, bottom_z) = (job.tolerance, Height::fixed(job.clearance), Height::fixed(job.top), Height::fixed(1.0));
    let params = match job.parallel {
        Some((stepover, retract)) => OpParams::RotaryParallel {
            tolerance, clearance_z, top_z, bottom_z, pass_lead,
            stepover: Some(stepover),
            chord_tolerance: None,
            retract_z: Some(Height::fixed(retract)),
            clearance_r: None, retract_r: None, top_r: None, bottom_r: None,
            feed: 250.0, plunge_feed: 100.0, climb: job.climb,
            lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 180.0,
            stated_axis: Some(line),
            picks: Default::default(),
            stock_to_leave: 0.0,
            stepdown: None,
            max_passes: None,
        },
        None => OpParams::RotaryContour {
            tolerance, clearance_z, top_z, bottom_z, pass_lead,
            chord_tolerance: None,
            retract_z: None,
            clearance_r: None, retract_r: None, top_r: None, bottom_r: None,
            feed: 250.0, plunge_feed: 100.0, climb: job.climb,
            lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: 180.0,
            stated_axis: Some(line),
            picks: Default::default(),
        },
    };
    h.execute(&world, CreateOperation::new(&world, "R", "ball", SrcRef::Entity("bar".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "R").expect("generate"));
    let op = model::find_by_name(&world, "R").expect("op");
    let cached = model::toolpath_of(&world, &op).expect("a cached path");
    let path: Toolpath = cached.path;
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: tolerance };
    let field = rotary_hits(&path, &RotaryAxis { origin: Point3::ZERO, dir: line }, Some(&stock), &part, &Cutter::of(&tool), &law);
    (cached.warnings.into_iter().filter(Warning::blocks_post).collect(), field)
}

/// The job is held, and `least` or more findings of the field law are all
/// among the ones that hold it: the same kind at the same move.
fn all_stand(name: &str, job: Job, least: usize) {
    let (held, field) = found(job);
    assert!(field.len() >= least, "{name}: the field law gives {} findings", field.len());
    let gone: Vec<_> = field.iter().filter(|w| !held.iter().any(|o| kind_and_move(o) == kind_and_move(w))).collect();
    assert!(gone.is_empty(), "{name}: {} of {} findings are gone, {:?}", gone.len(), field.len(), gone[0]);
}

#[test]
fn f_226_a_rapid_finding_stands_that_no_posted_word_turns() {
    let part = prism(&turned(&oval(72, 152.32007, 0.507_341_919), 1.508_139_357), -3.294_151, 3.294_151);
    let job = Job { machine: HORIZONTAL, along_y: true, part, stock: blank(304.74, -3.2942, 3.2942), ball: [16.0, 74.713, 16.2, 62.0, 21.29], tolerance: 0.02, clearance: 164.37, top: 152.32, climb: true, lead: None, parallel: Some((6.4, 161.37)) };
    all_stand("F 226", job, 1);
}

#[test]
fn c_560_the_shank_findings_stand() {
    let o = turned(&oval(72, 96.227_324, 0.731_776_416), 4.870_933_169);
    let grown: Outline = o.iter().map(|&(y, z)| (1.08 * y, 1.08 * z)).collect();
    let job = Job { machine: HORIZONTAL, along_y: true, part: prism(&o, -1.781_511, 1.781_511), stock: prism(&grown, -3.7815, 1.7815), ball: [10.0, 32.945, 10.0, 12.0, 21.498], tolerance: 0.02, clearance: 118.926, top: 96.227, climb: false, lead: Some(2.212), parallel: None };
    all_stand("C 560", job, 20);
}

#[test]
fn o_5355_the_shank_findings_stand_on_a_lone_a() {
    let part = prism(&oval(64, 9.343_455, 0.876_285_806), -7.312_942, 7.312_942);
    let job = Job { machine: MICROARC, along_y: false, part, stock: blank(19.687, -7.3129, 7.3129), ball: [6.0, 3.15, 6.0, 60.0, 20.0], tolerance: 0.05, clearance: 22.843, top: 9.343, climb: true, lead: None, parallel: None };
    all_stand("O 5355", job, 2);
}

#[test]
fn d_516_each_finding_stands_on_a_lone_a() {
    let bar = prism(&turned(&finned(11.199_259, 0.695_223_624 * 11.199_259, 0.12), 2.731_768_403), -6.963_943, 6.963_943);
    let collar = prism(&turned(&oval(72, 16.956, 1.0), 0.02), 6.963_943, 9.013_9);
    let part = bar.into_iter().chain(collar).collect();
    let job = Job { machine: MICROARC, along_y: false, part, stock: blank(35.912, -6.9639, 11.0142), ball: [6.0, 10.012, 6.0, 42.0, 14.724], tolerance: 0.1, clearance: 27.956, top: 16.956, climb: false, lead: None, parallel: Some((5.7, 24.956)) };
    all_stand("D 516", job, 200);
}

#[test]
fn d_125_each_finding_stands() {
    let bar = prism(&turned(&oval(72, 9.470_227, 0.714_039_116), 4.970_141_138), -4.910_845, 4.910_845);
    let collar = prism(&turned(&oval(72, 14.538, 1.0), 0.02), -7.916, -4.910_845);
    let part = bar.into_iter().chain(collar).collect();
    let job = Job { machine: HORIZONTAL, along_y: true, part, stock: blank(29.477, -7.916, 6.9108), ball: [6.0, 7.739, 6.5, 42.0, 17.076], tolerance: 0.05, clearance: 41.738, top: 14.538, climb: true, lead: Some(2.983), parallel: None };
    all_stand("D 125", job, 200);
}

#[test]
fn e_575_each_finding_stands() {
    let r = 10.013_757;
    let part = prism(&turned(&keyway(r, 0.780_077_149 * r, 0.133_171_177 * r), 1.877_541_798), -4.819_991, 4.819_991);
    let job = Job { machine: HORIZONTAL, along_y: true, part, stock: blank(20.128, -4.82, 6.82), ball: [2.0, 14.177, 2.0, 42.0, 12.373], tolerance: 0.05, clearance: 31.364, top: 10.014, climb: true, lead: Some(1.398), parallel: None };
    all_stand("E 575", job, 20);
}

#[test]
fn e_462_a_flute_in_the_keyways_edge_is_held_by_the_flute_pass_alone() {
    let r = 7.491_887;
    let o = turned(&keyway(r, 0.722_519_393 * r, 0.380_316_861 * r), 1.583_945_83);
    let grown: Outline = o.iter().map(|&(y, z)| (1.08 * y, 1.08 * z)).collect();
    let job = Job { machine: HORIZONTAL, along_y: true, part: prism(&o, -3.239_095, 3.239_095), stock: prism(&grown, -5.2391, 3.2391), ball: [3.0, 15.955, 3.0, 40.0, 12.921], tolerance: 0.1, clearance: 30.591, top: 7.492, climb: true, lead: Some(2.31), parallel: None };
    let (held, field) = found(job);
    assert_eq!(field, vec![], "the field law does not judge the flute");
    assert!(!held.is_empty() && held.iter().all(|w| matches!(w, Warning::Gouge { .. })), "{held:?}");
}
