//! #4773: the post gate's fixture walk against a sinker electrode. The
//! fixture laws spin a coaxial stack; an electrode's stack must reach
//! the farthest corner of its face, not half its X size. Steel under
//! the long side of a 10 x 30 face - outside X/2, inside the face -
//! blocks the post; steel past the corner reach stays clear.
//!
//! Gate map (#4773): covers app::posting (fixture_findings, the post
//! gate), app::fixture_struck (op_hits) and tools::undercut
//! (fixture_geom, the electrode arm).
//! Provenance: our own SYNTHETIC fixtures (`edm/sinker_fixture.rs`); no
//! vendor material consulted. Lane shape (M4.4): all tests run in seconds.

#[path = "edm/sinker_fixture.rs"]
mod sinker_fixture;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock, TagFixture,
};
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{SinkerDatum, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::PostRef;
use camcraft_app::stock::StockShape;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

use sinker_fixture::{block_with_cavity, burn, quad, GAP};

const DIALECT: &str = include_str!("edm/sinker-iso-dialect.mch");
const WIDE: &str = "E-10x30";

/// A closed box of steel.
fn steel(lo: [f64; 3], hi: [f64; 3]) -> Mesh {
    let p = |x: usize, y: usize, z: usize| Point3::new([lo, hi][x][0], [lo, hi][y][1], [lo, hi][z][2]);
    let mut f = Vec::new();
    quad(&mut f, p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0));
    quad(&mut f, p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1));
    quad(&mut f, p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1));
    quad(&mut f, p(1, 1, 0), p(0, 1, 0), p(0, 1, 1), p(1, 1, 1));
    quad(&mut f, p(0, 1, 0), p(0, 0, 0), p(0, 0, 1), p(0, 1, 1));
    quad(&mut f, p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1));
    Mesh::from_facets(f)
}

/// A 10 x 30 electrode burned 6 mm into its cavity at the origin, with
/// one tagged box of steel standing on the work top (Z 20..24).
fn doc_with_steel(lo: [f64; 2], hi: [f64; 2]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", block_with_cavity(5.0 + GAP, 15.0 + GAP, 6.0)));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let m = parse_mch(DIALECT).expect("sinker parses");
    h.execute(&world, LoadMachine::new(&world, "sinker.mch".into(), Some(m)).expect("mount"));
    let wide = camcraft_tools::electrode::electrode_tool(10.0, 30.0, 30.0, 15.0);
    h.execute(&world, AddTool::new(&world, WIDE, wide).expect("an electrode is a tool"));
    h.execute(&world, ImportModel::from_mesh("clamp", steel([lo[0], lo[1], 20.0], [hi[0], hi[1], 24.0])));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("tag the steel"));
    let op = CreateOperation::new(&world, "Burn1", WIDE, SrcRef::Stock, burn(SinkerDatum::WorkTop, 6.0, 14.0));
    h.execute(&world, op.expect("a sinker burn on a sinker"));
    h.execute(&world, GenerateOperation::new(&world, "Burn1").expect("generates"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Sinker EDM (ISO)".into())).expect("a registry post"));
    (world, h)
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-4773-{}-{tag}.nc", std::process::id()));
    let posted = posting::post_setup(world, &out);
    let _ = std::fs::remove_file(&out);
    posted.map(|p| p.program)
}

#[test]
fn steel_under_the_long_side_of_the_face_blocks_the_post() {
    // X -2..2, Y 9..13: 9 mm from the axis at its nearest - outside X/2
    // (5 mm), well inside the 10 x 30 face the electrode pushes down.
    let (world, _h) = doc_with_steel([-2.0, 9.0], [2.0, 13.0]);
    let gate = posting::fixture_findings(&world).expect("judged");
    assert!(gate.unjudged.is_empty(), "{:?}", gate.unjudged);
    assert!(
        gate.hits.iter().any(|(op, w)| op == "Burn1" && matches!(w, Warning::FixtureHit { .. })),
        "the face meets the clamp: {:?}",
        gate.hits
    );
    let err = post(&world, "hit").expect_err("a burn through a clamp never posts");
    assert!(err.contains("Burn1"), "{err}");
}

#[test]
fn steel_past_the_corner_reach_stays_clear() {
    // The face's corner is hypot(5, 15) = 15.81 mm out; this steel
    // starts 20 mm out.
    let (world, _h) = doc_with_steel([20.0, -2.0], [24.0, 2.0]);
    let gate = posting::fixture_findings(&world).expect("judged");
    assert!(gate.hits.is_empty() && gate.unjudged.is_empty(), "{gate:?}");
    post(&world, "clear").expect("clear steel does not block the burn");
}
