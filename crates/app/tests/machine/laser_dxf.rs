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
use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, LoadMachine, MoveSketch, SelectPost, SetOperationGeometry, SetStock};
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_tools::laser::laser_tool;

use super::laser_profile::{laser_op, path, HEAD};

// #9675: a ring beside an open contour.
#[path = "laser_open_contours.rs"]
mod laser_open_contours;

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
    doc_of(&plate_dxf(inner))
}

/// [`dxf_doc`] with the drawing `dxf` as it is.
fn doc_of(dxf: &str) -> (World, History) {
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

/// Lines on layer `edge`, one after the other through `pts`.
fn path_of(pts: &[(f64, f64)]) -> String {
    pts.windows(2)
        .map(|w| format!("0\nLINE\n8\nedge\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", w[0].0, w[0].1, w[1].0, w[1].1))
        .collect()
}

/// #9574: a window (10..30) in the good plate, broken in three ways, with the
/// words of the refusal.
fn broken_windows() -> [(&'static str, String, &'static [&'static str]); 3] {
    let gap = path_of(&[(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0), (10.0, 10.05)]);
    let short = path_of(&[(10.0, 10.0), (29.99, 10.0), (29.9975, 10.0025), (30.0, 10.01), (30.0, 30.0), (10.0, 30.0), (10.0, 10.0)]);
    let branch = path_of(&[(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0), (10.0, 10.0)]) + &path_of(&[(30.0, 30.0), (35.0, 35.0)]);
    [
        ("gap", gap, &["X10.000 Y10.000", "X10.000 Y10.050", "0.050 mm"]),
        ("short", short, &["X29.990 Y10.000", "X30.000 Y10.010", "2 pieces"]),
        ("branch", branch, &["X30.000 Y30.000", "3 curve ends"]),
    ]
}

/// #9574: the whole drawing is cut, so a broken outline in it refuses, with its
/// layer and its place.
#[test]
fn a_broken_outline_is_refused_with_the_place_and_the_gap() {
    for (tag, window, says) in broken_windows() {
        let (world, mut h) = dxf_doc(&window);
        match GenerateOperation::new(&world, "Laser1") {
            Ok(made) => {
                h.execute(&world, made);
                panic!("{tag}: generates {} cuts: {:?}", cuts(&path(&world)).len(), path(&world).notes);
            }
            Err(why) => {
                let why = why.to_string();
                for text in ["laser profile", "'plate'", "layer 'edge'"].iter().chain(says) {
                    assert!(why.contains(text), "{tag}: '{text}' is not in: {why}");
                }
                // An open line can be a cut that the user wants: the text says how to state it.
                assert_eq!(why.contains("pick each such run by itself"), tag == "gap", "{tag}: {why}");
            }
        }
    }
}

/// A pick of the layer `name` of the profile `plate`.
fn layer(name: &str) -> GeoSel {
    GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(name.into()) }
}

/// Each open run of the profile `plate`, picked by itself.
fn open_runs(world: &World) -> Vec<GeoSel> {
    let (_, sketch) = camcraft_app::sketch::find(world, "plate").expect("the profile");
    let pick = |id| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(id) };
    sketch.data.chains().open.iter().map(|c| pick(c.id)).collect()
}

/// Laser1 cuts `picks` in place of the whole profile.
fn cut_picks(world: &World, h: &mut History, picks: Vec<GeoSel>) -> Result<camcraft_app::cl::Toolpath, String> {
    let set = SetOperationGeometry::new(world, "Laser1", picks).map_err(|e| e.to_string())?;
    h.execute(world, set);
    let made = GenerateOperation::new(world, "Laser1").map_err(|e| e.to_string())?;
    h.execute(world, made);
    Ok(path(world))
}

/// Four slits of 10 mm on the layer `edge`.
fn slits() -> String {
    (1..5).map(|i| f64::from(i) * 8.0).map(|x| path_of(&[(x, 15.0), (x, 25.0)])).collect()
}

/// The runs of `p` that stay on one X, as (X, lowest Y, highest Y).
fn upright(p: &camcraft_app::cl::Toolpath) -> Vec<(f64, f64, f64)> {
    let mut out: Vec<_> = cuts(p)
        .iter()
        .filter(|run| run.iter().all(|q| (q.0 - run[0].0).abs() < 1e-6))
        .map(|run| {
            let (lo, hi) = run.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| (lo.min(q.1), hi.max(q.1)));
            (run[0].0, lo, hi)
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Review 1 of #9616: the whole drawing with slits is refused, and the slits that
/// are picked by themselves are cut on their line, with the outline or alone.
#[test]
fn picked_slits_are_cut_on_their_line_with_the_outline_and_alone() {
    for with_outline in [true, false] {
        let (world, mut h) = dxf_doc(&slits());
        let why = GenerateOperation::new(&world, "Laser1").err().expect("the whole drawing has open lines").to_string();
        assert!(why.contains("layer 'edge'") && why.contains("pick each such run by itself"), "{why}");
        let mut picks = open_runs(&world);
        assert_eq!(picks.len(), 4);
        if with_outline {
            picks.push(layer("cut"));
        }
        let p = cut_picks(&world, &mut h, picks).expect("the picked slits");
        let slits = upright(&p);
        assert_eq!(slits.len(), 4, "outline {with_outline}: {:?}", cuts(&p));
        for (i, (x, lo, hi)) in (1..5).zip(slits) {
            let at = f64::from(i) * 8.0 + AT.0;
            let off = (x - at).abs().max((lo - 15.0 - AT.1).abs()).max((hi - 25.0 - AT.1).abs());
            assert!(off < 1e-6, "slit {i} is cut from end to end at X{at}: X{x} Y{lo} to Y{hi}");
        }
        let runs = cuts(&p);
        assert_eq!(runs.len(), if with_outline { 5 } else { 4 });
        if with_outline {
            // The outline frees the part, so it is last; its kerf stands outside.
            let (_, near) = reach(&runs[4], (20.0 + AT.0, 20.0 + AT.1));
            assert!((near - 20.1).abs() < 1e-6, "{near}");
        }
        h.execute(&world, SelectPost::new(&world, PostRef::Named(POST.into())).expect("the laser post"));
        let report = posting::verification_report(&world);
        assert!(report.problems.is_empty(), "{:?}", report.problems);
    }
}

/// The layer of the slits is no statement for one run, and neither is a pick of an
/// outline that import opened or that lost a part.
#[test]
fn picks_do_not_get_a_broken_outline_past_the_refusal() {
    let (world, mut h) = dxf_doc(&slits());
    let why = cut_picks(&world, &mut h, vec![layer("cut"), layer("edge")]).expect_err("a layer with open lines");
    assert!(why.contains("layer 'edge'"), "{why}");
    let short = path_of(&[(10.0, 10.0), (29.99, 10.0), (29.9975, 10.0025), (30.0, 10.01), (30.0, 30.0), (10.0, 30.0), (10.0, 10.0)]);
    let (world, mut h) = dxf_doc(&short);
    let picks = open_runs(&world);
    let why = cut_picks(&world, &mut h, picks).expect_err("import left out two pieces");
    assert!(why.contains("2 pieces"), "{why}");
}

/// A laser reads each side from the rings that it cuts, so the picks must give the
/// side that the drawing has.
#[test]
fn a_picked_ring_is_cut_on_the_side_of_the_drawing_or_refused() {
    let hole = square(15.0, 25.0).replace("cut", "holes");
    let (world, mut h) = dxf_doc(&hole);
    let why = cut_picks(&world, &mut h, vec![layer("holes")]).expect_err("a hole without its outline");
    assert!(why.contains("a hole in the drawing, but the picks make it an outline"), "{why}");
    let runs = cuts(&cut_picks(&world, &mut h, vec![layer("holes"), layer("cut")]).expect("the hole and its outline"));
    let centre = (20.0 + AT.0, 20.0 + AT.1);
    assert!((reach(&runs[0], centre).0 - 4.9).abs() < 1e-6, "inside the hole");
    assert!((reach(&runs[1], centre).1 - 20.1).abs() < 1e-6, "outside the part");
    // The outline alone is an outline.
    let runs = cuts(&cut_picks(&world, &mut h, vec![layer("cut")]).expect("the outline"));
    assert_eq!(runs.len(), 1);
    assert!((reach(&runs[0], centre).1 - 20.1).abs() < 1e-6, "outside the part");
    // An island in the hole, picked with the plate and without the hole.
    let island = hole + &square(18.0, 22.0).replace("cut", "island");
    let (world, mut h) = dxf_doc(&island);
    let why = cut_picks(&world, &mut h, vec![layer("island"), layer("cut")]).expect_err("an island without its hole");
    assert!(why.contains("an outline in the drawing, but the picks make it a hole"), "{why}");
}

/// #9580: a ring in a broken window has no sure side, also when the window is picked as a run.
#[test]
fn a_picked_ring_in_a_broken_outline_is_refused() {
    let gap = path_of(&[(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0), (10.0, 10.05)]);
    let (world, mut h) = dxf_doc(&(gap + &square(15.0, 25.0).replace("cut", "island")));
    let runs = open_runs(&world);
    for more in [Vec::new(), runs] {
        let picks = [vec![layer("cut"), layer("island")], more].concat();
        let why = cut_picks(&world, &mut h, picks).expect_err("a ring in a broken outline");
        assert!(why.contains("cannot determine inside vs outside automatically") && why.contains("layer 'edge'"), "{why}");
    }
}

/// The Geometry tab says what the picks are, or why they are refused.
#[test]
fn the_picks_have_an_account_and_a_preview() {
    let (world, mut h) = dxf_doc(&slits());
    let picks = [open_runs(&world), vec![layer("cut")]].concat();
    let params = OpParams::LaserProfile(laser_op());
    let (notes, refusal) = camcraft_app::operation::selection_account(&world, None, &picks, &params);
    assert_eq!((notes, refusal), (vec!["DXF sketch laser: 1 closed contour(s), 4 open run(s)".to_owned()], None));
    let (_, refusal) = camcraft_app::operation::selection_account(&world, None, &[layer("edge")], &params);
    assert!(refusal.is_some_and(|why| why.contains("not closed")));
    cut_picks(&world, &mut h, picks).expect("generates");
    let op = camcraft_app::model::find_by_name(&world, "Laser1").and_then(|e| camcraft_app::model::operation_of(&world, &e)).expect("op");
    assert_eq!(camcraft_app::operation::chains_of(&world, &op).len(), 4);
    assert!(camcraft_app::operation::region_of(&world, &op).is_some_and(|r| r.loops().len() == 1));
}

/// The branch drawing of `broken_windows`, made and saved on the code of
/// 687645633d, before the refusal. Never record it again.
fn fixture() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken_outline_6876456_laser_whole.camproj")
}

#[test]
fn a_laser_program_cached_before_the_refusal_reads_stale_and_cannot_post() {
    let world = camcraft_app::world::new_world();
    camcraft_app::project::open(&world, &std::fs::read_to_string(fixture()).expect("the recorded project")).expect("opens");
    let op = camcraft_app::model::find_by_name(&world, "Laser1").expect("op");
    assert_eq!(cuts(&path(&world)).len(), 1, "the old cache left the window out");
    assert_eq!(camcraft_app::operation::status_of(&world, &op), camcraft_app::operation::OpStatus::Stale);
    let why = posting::post_setup(&world, &std::env::temp_dir().join("camcraft-9574-laser.nc")).expect_err("never posts");
    assert!(why.contains("regenerate before posting"), "{why}");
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
