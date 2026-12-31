//! #5854: the external NC simulation judges the INSTALLED assembly of a
//! document tool (its holder body bands and drawn neck), exactly as the
//! CAM post gate does, not a single holder cylinder. One supported end
//! mill, the same moves and the same clamp go through both paths: a collar
//! wider than the holder cylinder strikes the clamp (CAM: the operation
//! and the move; NC: the source line), a stepped nose clears in both, a
//! tool with no body keeps the plain cylinder, and a library row carries
//! no body. #5903: the machine check of the NC program reads the same
//! installed length for the Z span and the tool table. Provenance: our own composition of the CAM and NC laws; no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, SetStock, SetToolBody, TagFixture, ToolBodySpec,
};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::model;
use camcraft_app::nc_sim::{simulate_nc_text, NcFindingKind, NcSimOptions, NcSimReport};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_library::LibraryTool;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_gcode::ParseOptions;
use camcraft_sim::fixture::FixtureBox;

const TOOL: &str = "EM-0400-2FL";
const CUT_Z: f64 = 19.5;
/// Lines before the first NC move of [`nc_text`] (CAM move k is line HEADER + k).
const HEADER: usize = 3;

fn tool() -> camcraft_app::tools::Tool {
    catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry")
}

fn shank_top() -> f64 {
    let t = tool();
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

/// A 40 mm-radius collar over the holder band (the holder cylinder is 11 mm).
fn collar() -> ToolBodySpec {
    let z0 = shank_top();
    ToolBodySpec { source: "collar.stl".into(), facets: prism(40.0, z0, z0 + 35.0, 32), axis: [0.0, 0.0, 1.0], offset: 0.0 }
}

/// A 15 mm nose over the first 20 mm of the holder band, a 40 mm flange above.
fn stepped() -> ToolBodySpec {
    let z0 = shank_top();
    let mut facets = prism(15.0, z0, z0 + 20.0, 24);
    facets.extend(prism(40.0, z0 + 20.0, z0 + 35.0, 24));
    ToolBodySpec { source: "stepped.step".into(), facets, axis: [0.0, 0.0, 1.0], offset: 0.0 }
}

fn face_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, tool()).expect("tool"));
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
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, params).expect("face op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    (world, h)
}

/// A post `gap` mm off the path's +X edge, `zb` up, `h` tall.
fn plant_post(world: &World, h: &mut History, zb: f64, height: f64, gap: f64) {
    let op = model::find_by_name(world, "Face1").expect("Face1");
    let cache = model::toolpath_of(world, &op).expect("generated");
    let mv = &cache.path.moves;
    let xmax = mv.iter().flat_map(|m| [m.from.x, m.to.x]).fold(f64::NEG_INFINITY, f64::max);
    let (y0, y1) = mv.iter().flat_map(|m| [m.from.y, m.to.y]).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
    let (min, max) = (Point3::new(xmax + gap, y0, zb), Point3::new(xmax + gap + 4.0, y1, zb + height));
    let e = model::spawn(world, "Post1");
    model::set_facets(world, &e, vec![Triangle::new(min, max, Point3::new(min.x, max.y, max.z))].into());
    model::set_rev(world, &e, 1);
    h.execute(world, TagFixture::new(world, "Post1", None).expect("tagged"));
}

/// The CAM verdict: the generated op's cached `FixtureHit` move indices,
/// and the gate's sentence for the op.
fn cam(world: &World, h: &mut History) -> (Vec<usize>, Vec<String>) {
    h.execute(world, GenerateOperation::new(world, "Face1").expect("regenerate"));
    let op = model::find_by_name(world, "Face1").expect("Face1");
    let cache = model::toolpath_of(world, &op).expect("generated");
    let at = cache.warnings.iter().filter_map(|w| if let Warning::FixtureHit { at, .. } = w { Some(*at) } else { None }).collect();
    (at, posting::verification_gate(world))
}

/// The op's own moves as an RS-274 program: one line per move, after [`HEADER`].
fn nc_text(world: &World) -> (String, Point3, usize) {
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
    (l.join("\n"), first.to, cache.path.moves.len() - 1)
}

/// The NC verdict for the same moves and the same clamp as the document's.
fn nc(world: &World, opts: &NcSimOptions) -> (NcSimReport, usize) {
    let (text, start, moves) = nc_text(world);
    let mut parse = ParseOptions::default();
    parse.dialect.initial_position = start;
    let clamp: Vec<FixtureBox> = camcraft_app::fixture::boxes_for(world, None);
    let opts = NcSimOptions { initial_position_known: true, target: Some(Vec::new()), fixtures: Some(clamp), ..opts.clone() };
    (simulate_nc_text(world, &text, &parse, &opts).expect("simulates"), moves)
}

fn fixture_lines(r: &NcSimReport) -> Vec<usize> {
    let mut v: Vec<usize> = r.findings.iter().filter(|f| f.kind == NcFindingKind::Fixture).map(|f| f.line).collect();
    v.dedup();
    v
}

#[test]
fn a_collar_strike_is_found_by_cam_and_by_the_nc_simulation_on_the_same_move() {
    let (world, mut h) = face_world();
    plant_post(&world, &mut h, CUT_Z + shank_top() + 10.0, 10.0, 30.0);
    let (cam_at, _) = cam(&world, &mut h);
    assert!(cam_at.is_empty(), "the holder cylinder passes the post");
    let (r, _) = nc(&world, &NcSimOptions::default());
    assert!(fixture_lines(&r).is_empty(), "no body, the plain cylinder: {:?}", r.findings);

    h.execute(&world, SetToolBody::new(&world, TOOL, Some(collar())).expect("a sane body"));
    let (cam_at, gate) = cam(&world, &mut h);
    assert!(!cam_at.is_empty(), "CAM: the collar strikes the post");
    assert!(gate.iter().any(|s| s.starts_with("Face1:") && s.contains("holder") && s.contains("strikes a fixture")), "{gate:?}");
    let (r, moves) = nc(&world, &NcSimOptions::default());
    assert_eq!(r.sections[0].moves, moves, "one NC line per move");
    let want: Vec<usize> = cam_at.iter().map(|at| HEADER + at).collect();
    assert_eq!(fixture_lines(&r), want, "NC names the line of each move that CAM names: {:?}", r.findings);
}

#[test]
fn a_stepped_nose_clears_in_both_and_a_library_row_carries_no_body() {
    let (world, mut h) = face_world();
    plant_post(&world, &mut h, CUT_Z + shank_top() + 2.0, 6.0, 30.0);
    h.execute(&world, SetToolBody::new(&world, TOOL, Some(stepped())).expect("a sane body"));
    let (cam_at, _) = cam(&world, &mut h);
    assert!(cam_at.is_empty(), "CAM: the nose band passes the post");
    let (r, _) = nc(&world, &NcSimOptions::default());
    assert!(fixture_lines(&r).is_empty(), "NC: the bands, not the 40 mm enclosing cylinder: {:?}", r.findings);

    // The collar over the same post, with the T number mapped to a library row.
    let (world, mut h) = face_world();
    plant_post(&world, &mut h, CUT_Z + shank_top() + 10.0, 10.0, 30.0);
    h.execute(&world, SetToolBody::new(&world, TOOL, Some(collar())).expect("a sane body"));
    let bare = LibraryTool::bare("LIB-EM", tool());
    let lib = NcSimOptions { library: vec![bare], tool_map: vec![(1, "LIB-EM".into())], ..Default::default() };
    let (r, _) = nc(&world, &lib);
    assert!(fixture_lines(&r).is_empty(), "a library row with no body is the plain cylinder: {:?}", r.findings);
}

#[test]
fn a_library_row_that_carries_a_collar_is_judged_as_installed() {
    let (world, mut h) = face_world();
    plant_post(&world, &mut h, CUT_Z + shank_top() + 10.0, 10.0, 30.0);
    // The document's own tool has no body; the row stores the collar.
    let (donor, mut dh) = face_world();
    dh.execute(&donor, SetToolBody::new(&donor, TOOL, Some(collar())).expect("a sane body"));
    let body = camcraft_app::tool_body::body_of(&donor, &model::find_by_name(&donor, TOOL).expect("tool"));
    let row = LibraryTool { body, ..LibraryTool::bare("LIB-EM", tool()) };
    let lib = NcSimOptions { library: vec![row], tool_map: vec![(1, "LIB-EM".into())], ..Default::default() };
    let (r, _) = nc(&world, &lib);
    assert!(!fixture_lines(&r).is_empty(), "the row's collar strikes the post: {:?}", r.findings);
}

#[test]
fn a_holder_body_past_the_z_slide_is_refused_by_the_nc_machine_check() {
    // #5903: T1 is the document's bare tool, 12 + 40 + 35 = 87 mm. T2 is the
    // same stored record in a library row whose holder body is 185 mm tall:
    // installed, it is 237 mm. Both tips stay in Z 25..30, so the gauge line
    // spans 155 mm, past the 147 mm slide. The stored record alone spans 5 mm.
    let (world, _h) = face_world();
    let (donor, mut dh) = face_world();
    let z0 = shank_top();
    let tall = ToolBodySpec { source: "tall.stl".into(), facets: prism(20.0, z0, z0 + 185.0, 24), axis: [0.0, 0.0, 1.0], offset: 0.0 };
    dh.execute(&donor, SetToolBody::new(&donor, TOOL, Some(tall)).expect("a sane body"));
    let body = camcraft_app::tool_body::body_of(&donor, &model::find_by_name(&donor, TOOL).expect("tool"));
    assert!(body.is_some(), "the donor tool carries the body");
    let axis = |name: &str, stroke| AxisLimits { name: name.into(), stroke, ..Default::default() };
    let mill = |max_tool_length| Machine {
        model: "NC Z span mill".into(),
        axes: vec![axis("X", None), axis("Y", None), axis("Z", Some(147.0))],
        max_tool_length,
        ..Default::default()
    };
    let text = "G21 G90 G54\nT1 M6\nS8000 M3\nG0 X0 Y0 Z30\nG1 Z25 F300\nT2 M6\nS8000 M3\nG0 X0 Y0 Z30\nG1 Z25 F300\nM30";
    let machine = |body: Option<camcraft_app::schema::ToolBody>, m: Machine| {
        let row = LibraryTool { body, ..LibraryTool::bare("LIB-LONG", tool()) };
        let mut parse = ParseOptions::default();
        parse.dialect.initial_position = Point3::new(0.0, 0.0, 30.0);
        let opts = NcSimOptions {
            initial_position_known: true,
            target: Some(Vec::new()),
            fixtures: Some(Vec::new()),
            library: vec![row],
            tool_map: vec![(2, "LIB-LONG".into())],
            machine: Some(m),
            ..Default::default()
        };
        let r = simulate_nc_text(&world, text, &parse, &opts).expect("simulates");
        assert_eq!(r.sections.len(), 2, "one section for each tool");
        r.findings.into_iter().filter(|f| f.kind == NcFindingKind::Machine).map(|f| f.message).collect::<Vec<_>>()
    };
    let found = machine(body.clone(), mill(None));
    assert!(
        found.iter().any(|m| m.contains("spans 155.000 mm in Z (tip plus tool length)") && m.contains("the slide is 147.000 mm long")),
        "the installed length moves the Z slide: {found:?}"
    );
    let bare = machine(None, mill(None));
    assert!(bare.is_empty(), "one tool length, a 5 mm span: {bare:?}");
    // #368: the tool table reads the same installed length.
    let found = machine(body, mill(Some(150.0)));
    assert!(found.iter().any(|m| m.contains("tool LIB-LONG is 237.0 mm long, the machine takes 150.0")), "{found:?}");
    let bare = machine(None, mill(Some(150.0)));
    assert!(!bare.iter().any(|m| m.contains("mm long, the machine takes")), "87 mm fits: {bare:?}");
}
