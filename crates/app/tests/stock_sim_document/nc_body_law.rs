//! #5883: the external NC simulation's target-model body law judges the
//! INSTALLED assembly of a document tool (its holder body bands and its
//! drawn neck), as the CAM keep law does, not the stored holder and shank
//! cylinders. One face op, the same moves and the same part go through
//! both paths: a collar wider than the holder cylinder strikes the part
//! (CAM: the move; NC: the source line of that move), a stepped nose
//! clears in both, and a drawn neck clears in both what the stated shank
//! strikes in both. Provenance: our own composition of the CAM and NC
//! laws; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, SetToolBody, SetToolCutter, ToolBodySpec,
};
use camcraft_app::geometry::{cube, Point3, Triangle};
use camcraft_app::model;
use camcraft_app::nc_sim::{simulate_nc_text, NcFindingKind, NcSimOptions};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::spun::SpunPoint;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_gcode::ParseOptions;

/// Ø4 end mill: the holder cylinder is 11 mm in radius.
const COLLARED: &str = "EM-0400-2FL";
/// Ø10 x 22 flutes, Ø10 x 40 shank: drawn with a Ø8 neck over 22..30.
const NECKED: &str = "EM-1000-4FL";
const CUT_Z: f64 = 19.5;
/// Lines before the first NC move of [`nc_text`] (CAM move k is line HEADER + k).
const HEADER: usize = 3;

fn stored(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog entry")
}

fn shank_top(name: &str) -> f64 {
    let t = stored(name);
    t.flute_len + t.shank_len
}

fn prism(r: f64, z0: f64, z1: f64, n: usize) -> Vec<Triangle> {
    let q = |k: usize, z: f64| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut v = Vec::new();
    for k in 0..n {
        let (a0, a1, b0, b1) = (q(k, z0), q(k + 1, z0), q(k, z1), q(k + 1, z1));
        v.push(Triangle::new(a0, a1, b1));
        v.push(Triangle::new(a0, b1, b0));
        v.push(Triangle::new(Point3::new(0.0, 0.0, z0), a1, a0));
        v.push(Triangle::new(Point3::new(0.0, 0.0, z1), b0, b1));
    }
    v
}

/// A 40 mm-radius collar over the holder band.
fn collar() -> ToolBodySpec {
    let z0 = shank_top(COLLARED);
    ToolBodySpec { source: "collar.stl".into(), facets: prism(40.0, z0, z0 + 35.0, 32), axis: [0.0, 0.0, 1.0], offset: 0.0 }
}

/// A 15 mm nose over the first 20 mm of the holder band, a 40 mm flange above.
fn stepped() -> ToolBodySpec {
    let z0 = shank_top(COLLARED);
    let mut facets = prism(15.0, z0, z0 + 20.0, 24);
    facets.extend(prism(40.0, z0 + 20.0, z0 + 35.0, 24));
    ToolBodySpec { source: "stepped.step".into(), facets, axis: [0.0, 0.0, 1.0], offset: 0.0 }
}

/// [`NECKED`] drawn with a Ø8 neck from the flute top (22) to 30.
fn necked() -> Vec<SpunPoint> {
    let pt = SpunPoint::line;
    vec![pt(0.0, 0.0), pt(0.0, 5.0), pt(22.0, 5.0), pt(22.0, 4.0), pt(30.0, 4.0), pt(30.0, 5.0), pt(62.0, 5.0), pt(62.0, 0.0)]
}

fn face_world(tool: &str) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, tool, stored(tool)).expect("tool"));
    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(CUT_Z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", tool, SrcRef::Stock, params).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    (world, h)
}

/// A part `gap` mm beyond the outermost cutting pass (+Y), from `z0` to
/// `z1`, over that pass's middle (10 mm in from each end, so the lifts at
/// the pass ends stand away from it).
fn plant_part(world: &World, h: &mut History, gap: f64, z0: f64, z1: f64) {
    let op = model::find_by_name(world, "Face1").expect("Face1");
    let cache = model::toolpath_of(world, &op).expect("generated");
    let cuts: Vec<_> = cache.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.from.z == CUT_Z && m.to.z == CUT_Z).collect();
    let y = cuts.iter().filter(|m| m.from.y == m.to.y).map(|m| m.to.y).fold(f64::NEG_INFINITY, f64::max);
    let along: Vec<f64> = cuts.iter().filter(|m| m.from.y == y && m.to.y == y).flat_map(|m| [m.from.x, m.to.x]).collect();
    let (x0, x1) = along.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(x1 - x0 > 30.0, "an outermost pass along X at y {y}: {x0}..{x1}");
    let (min, max) = (Point3::new(x0 + 10.0, y + gap, z0), Point3::new(x1 - 10.0, y + gap + 4.0, z1));
    h.execute(world, ImportModel::from_mesh("Post", cube(min, max)));
}

/// The CAM verdict: the regenerated op's body-hit moves as the NC lines
/// that carry them.
fn cam(world: &World, h: &mut History) -> Vec<usize> {
    h.execute(world, GenerateOperation::new(world, "Face1").expect("regenerate"));
    let op = model::find_by_name(world, "Face1").expect("Face1");
    let cache = model::toolpath_of(world, &op).expect("generated");
    let mut at: Vec<usize> = cache
        .warnings
        .iter()
        .filter_map(|w| match w {
            Warning::ShankHit { at, .. } | Warning::HolderHit { at, .. } | Warning::SweepHit { at, .. } => Some(HEADER + at),
            _ => None,
        })
        .collect();
    at.sort_unstable();
    at.dedup();
    at
}

/// The op's own moves as an RS-274 program: one line per move, after [`HEADER`].
fn nc_text(world: &World) -> (String, Point3) {
    let op = model::find_by_name(world, "Face1").expect("Face1");
    let cache = model::toolpath_of(world, &op).expect("generated");
    let mut l = vec!["G21 G90 G54".to_string(), "T1 M6".into(), "S8000 M3".into()];
    // The path opens with a rapid that stands still on its start: the NC
    // program starts there instead, so CAM move k is NC line HEADER + k.
    let first = cache.path.moves[0];
    assert_eq!(first.from, first.to, "a zero-length opening rapid");
    for m in &cache.path.moves[1..] {
        assert!(m.arc.is_none(), "the face path is straight");
        let (to, g) = (m.to, if m.kind == MoveKind::Rapid { "G0" } else { "G1" });
        let f = m.feed.map_or(String::new(), |f| format!(" F{f:.0}"));
        l.push(format!("{g} X{:.4} Y{:.4} Z{:.4}{f}", to.x, to.y, to.z));
    }
    l.push("M30".into());
    (l.join("\n"), first.to)
}

/// The NC verdict for the same moves against the same part: the lines of
/// its `Body` findings.
fn nc(world: &World) -> Vec<usize> {
    let (text, start) = nc_text(world);
    let mut parse = ParseOptions::default();
    parse.dialect.initial_position = start;
    let part = camcraft_app::setup_align::parts_facets_in(world, None);
    assert!(!part.is_empty(), "the part the CAM keep law reads");
    let opts = NcSimOptions { initial_position_known: true, target: Some(part), ..NcSimOptions::default() };
    let r = simulate_nc_text(world, &text, &parse, &opts).expect("simulates");
    let mut v: Vec<usize> = r.findings.iter().filter(|f| f.kind == NcFindingKind::Body).map(|f| f.line).collect();
    v.dedup();
    v
}

#[test]
fn a_collar_strike_is_found_by_cam_and_by_the_nc_body_law_on_the_same_lines() {
    let (world, mut h) = face_world(COLLARED);
    let top = CUT_Z + shank_top(COLLARED);
    plant_part(&world, &mut h, 30.0, top + 10.0, top + 20.0);
    assert!(cam(&world, &mut h).is_empty(), "CAM: the holder cylinder passes the part");
    assert!(nc(&world).is_empty(), "NC: no body, the plain cylinder");

    h.execute(&world, SetToolBody::new(&world, COLLARED, Some(collar())).expect("a sane body"));
    let want = cam(&world, &mut h);
    assert!(!want.is_empty(), "CAM: the collar strikes the part");
    assert_eq!(nc(&world), want, "NC names the line of each move that CAM names");
}

#[test]
fn a_stepped_nose_clears_in_both_where_its_flange_would_strike() {
    let (world, mut h) = face_world(COLLARED);
    let top = CUT_Z + shank_top(COLLARED);
    plant_part(&world, &mut h, 30.0, top + 2.0, top + 8.0);
    h.execute(&world, SetToolBody::new(&world, COLLARED, Some(stepped())).expect("a sane body"));
    assert!(cam(&world, &mut h).is_empty(), "CAM: the 15 mm nose passes the part");
    assert!(nc(&world).is_empty(), "NC: the bands, not the 40 mm enclosing cylinder");

    // The control: a 40 mm collar over the same part strikes it in both.
    h.execute(&world, SetToolBody::new(&world, COLLARED, Some(collar())).expect("a sane body"));
    let want = cam(&world, &mut h);
    assert!(!want.is_empty(), "CAM: the collar strikes the part");
    assert_eq!(nc(&world), want);
}

#[test]
fn a_drawn_neck_clears_in_both_what_the_stated_shank_strikes_in_both() {
    let (world, mut h) = face_world(NECKED);
    // 4.5 mm off the pass: inside the Ø10 shank, outside the Ø8 neck,
    // over 23..28 above the cutting tip (the neck spans 22..30).
    plant_part(&world, &mut h, 4.5, CUT_Z + 23.0, CUT_Z + 28.0);
    let want = cam(&world, &mut h);
    assert!(!want.is_empty(), "CAM: the stated shank strikes the part");
    assert_eq!(nc(&world), want, "NC: the same lines");

    h.execute(&world, SetToolCutter::new(&world, NECKED, Some(necked())).expect("drawn cutter"));
    assert!(cam(&world, &mut h).is_empty(), "CAM: the drawn neck passes 0.5 mm clear");
    assert!(nc(&world).is_empty(), "NC: the drawn neck, not the stated shank");
}
