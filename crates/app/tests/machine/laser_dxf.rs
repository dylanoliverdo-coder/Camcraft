//! #4081 part 1: a Laser Profile on a placed DXF sketch - the whole
//! profile as the source, no solid model. It generates with the kerf on
//! the waste side of each chain (outside the outline, inside the hole,
//! the hole first), passes the verification gate, posts through the Grbl
//! laser post, and refuses by name a hole too tight for the kerf.
//!
//! Gate map (#4081): covers app::sketch_model (source_problem,
//! generation_problem for LaserProfile), app::operation (laser_op,
//! generate's LaserProfile arm on a sketch source), app::posting (the
//! laser post on a DXF document).
//! Provenance: our own fixtures; DXF geometry uses public Autodesk ASCII
//! DXF group codes, the sheet rules are cited in
//! `crates/motion/src/laser/mod.rs`.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, LoadMachine, MoveSketch, SelectPost, SetStock};
use camcraft_app::operation::OpParams;
use camcraft_app::operation::SrcRef;
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_tools::laser::laser_tool;

use super::laser_profile::{laser_op, path, HEAD};

const MACHINE: &str = "Grbl laser cutter (template)";
const POST: &str = "Grbl 1.1 Laser";
/// Where `MoveSketch` places the profile.
const AT: (f64, f64) = (10.0, 5.0);

/// A closed LWPOLYLINE square on layer `cut`, corners `lo` and `hi`.
fn square(lo: f64, hi: f64) -> String {
    format!("0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n{lo}\n20\n{lo}\n10\n{hi}\n20\n{lo}\n10\n{hi}\n20\n{hi}\n10\n{lo}\n20\n{hi}\n")
}

/// A 40x40 outline (0..40) with one more entity inside it.
fn plate_dxf(inner: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{inner}0\nENDSEC\n0\nEOF\n",
        square(0.0, 40.0)
    )
}

/// The shipped laser cutter, the head, a sheet, the plate with `inner`
/// placed at `AT`, and a Laser Profile on the whole profile.
fn dxf_doc(inner: &str) -> (World, History) {
    let dxf = plate_dxf(inner);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, MACHINE).expect("the shipped laser cutter mounts"));
    h.execute(&world, AddTool::new(&world, HEAD, laser_tool(0.2)).expect("laser head"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 3.0 }, Location::default()).expect("stock"));
    h.execute(&world, ImportDxf::from_bytes(&world, None, "plate.dxf", dxf.as_bytes(), &DxfOptions::default()).expect("import dxf"));
    h.execute(&world, MoveSketch::new(&world, "plate", AT.0, AT.1, 0.0).expect("place the sketch"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Laser1", HEAD, SrcRef::Entity("plate".into()), OpParams::LaserProfile(laser_op()))
            .expect("a laser profile on a DXF profile"),
    );
    (world, h)
}

/// The cutting runs of a path, each as its XY points.
fn cuts(p: &camcraft_app::cl::Toolpath) -> Vec<Vec<(f64, f64)>> {
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut open = false;
    for m in &p.moves {
        if m.kind == MoveKind::Rapid {
            open = false;
            continue;
        }
        if !open {
            out.push(vec![(m.from.x, m.from.y)]);
            open = true;
        }
        if let Some(c) = out.last_mut() {
            c.push((m.to.x, m.to.y));
        }
    }
    out
}

/// The largest and smallest Chebyshev distance of a run from `c`.
fn reach(run: &[(f64, f64)], c: (f64, f64)) -> (f64, f64) {
    run.iter().map(|q| (q.0 - c.0).abs().max((q.1 - c.1).abs())).fold((0.0_f64, f64::INFINITY), |(hi, lo), r| (hi.max(r), lo.min(r)))
}

#[test]
fn a_placed_dxf_plate_cuts_its_hole_first_with_the_kerf_on_the_waste_side() {
    // The hole is 10x10 at the centre (15..25); the kerf 0.2 mm.
    let (world, mut h) = dxf_doc(&square(15.0, 25.0));
    h.execute(&world, GenerateOperation::new(&world, "Laser1").expect("a DXF laser profile generates"));
    let p = path(&world);
    let runs = cuts(&p);
    assert_eq!(runs.len(), 2, "the hole, then the outline: {:?}", p.notes);
    let centre = (20.0 + AT.0, 20.0 + AT.1);
    let (hole_max, _) = reach(&runs[0], centre);
    assert!((hole_max - 4.9).abs() < 1e-6, "the hole's cut stands kerf / 2 inside the hole, around the placed centre: {hole_max}");
    let (_, outline_min) = reach(&runs[1], centre);
    assert!((outline_min - 20.1).abs() < 1e-6, "the outline's cut stands kerf / 2 outside the part: {outline_min}");
    assert!(p.notes.iter().any(|n| n.starts_with("laser: 2 contour(s) cut inner first (1 hole(s)")), "{:?}", p.notes);
}

#[test]
fn a_placed_dxf_plate_passes_the_gate_and_posts_as_a_laser_program() {
    let (world, mut h) = dxf_doc(&square(15.0, 25.0));
    h.execute(&world, GenerateOperation::new(&world, "Laser1").expect("generates"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("select the laser post"));
    let report = posting::verification_report(&world);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    let file = std::env::temp_dir().join(format!("camcraft_laser_dxf_post_{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &file).expect("the gate passes a DXF laser program");
    let _ = std::fs::remove_file(&file);
    let nc = posted.program;
    let words: Vec<&str> = nc.lines().filter(|l| !l.starts_with('(')).collect();
    for l in &words {
        for w in l.split_whitespace() {
            assert!(!w.starts_with('Z') && !w.starts_with('T'), "no Z or T word: {l}");
            assert!(!["M6", "M7", "M8", "M9"].contains(&w), "not a laser word: {l}");
        }
    }
    for w in ["M3 S800", "G4 P0.4", "M4 S800"] {
        assert_eq!(words.iter().filter(|l| **l == w).count(), 2, "{w} once per cut:\n{nc}");
    }
    assert!(nc.ends_with("M5\nM30\n"), "{nc}");
}

#[test]
fn a_hole_too_tight_for_the_kerf_is_refused_by_name() {
    // A 0.1 mm square hole under a 0.2 mm kerf: no cut path fits inside.
    let (world, _h) = dxf_doc(&square(19.95, 20.05));
    let err = GenerateOperation::new(&world, "Laser1").err().expect("a hole tighter than the kerf is refused");
    assert_eq!(
        format!("{err}"),
        "could not generate the toolpath: Laser1: invalid machining parameters: laser profile: contour C0 is a hole of about \
         Ø0.113 mm - smaller than the kerf (0.200 mm); the beam cannot cut it without cutting the part",
        "{err:?}"
    );
}
