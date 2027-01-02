//! #9556: a Plasma Profile on a DXF whose outline is broken refuses, and
//! names the place and the gap. It never cuts the outline on its line and
//! never leaves it out. A run that the user picks as an open run is still cut,
//! and a drawing that lost nothing (#5610, a line drawn twice) still generates.
//!
//! The project fixture is the plate of `gap()`, generated and saved with
//! `camcraft-cli mcp` of main 39d1f311ecb916529169f468ba1dcb3718362bde, before
//! the refusal. Never record it again with the refusal in place.
//! Provenance: our own tests over our own made-up drawings (public ASCII DXF
//! group codes); no drawing of another person is used.

use super::dxf_sketch::{setup_sketch_plasma_world, stock_plasma_op, TORCH};
use super::dxf_sketch::open_contours::{beside_a_large_sheet, broken, good_with_lines, hatch_only, met_corners, Job, FRAME};

use flecs_ecs::prelude::World;

use camcraft_app::cl::ContourRole;
use camcraft_app::commands::{CreateOperation, GenerateOperation, History};
use camcraft_app::geometry::sketch_chains::ChainId;
use camcraft_app::model;
use camcraft_app::operation::{self, ChainOverride, ChainSide, FeatureSel, GeoSel, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::sketch;
use camcraft_app::world::new_world;
use std::path::{Path, PathBuf};

/// The hole of each plate: centre (2, 1.5), radius 0.5.
const HOLE: &str = "0\nCIRCLE\n8\n0\n10\n2\n20\n1.5\n40\n0.5\n";
/// The four sides of the 4 x 3 plate.
const SIDES: [[f64; 4]; 4] = [[0.0, 0.0, 4.0, 0.0], [4.0, 0.0, 4.0, 3.0], [4.0, 3.0, 0.0, 3.0], [0.0, 3.0, 0.0, 0.0]];

/// One drawing in inches with `entities`.
fn inches(entities: &str) -> String {
    format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n1\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n")
}

fn line([x0, y0, x1, y1]: [f64; 4]) -> String {
    format!("0\nLINE\n8\n0\n10\n{x0}\n20\n{y0}\n11\n{x1}\n21\n{y1}\n")
}

fn lines(all: &[[f64; 4]]) -> String {
    all.iter().copied().map(line).collect()
}

/// A closed LWPOLYLINE through `pts`.
fn ring(pts: &[(f64, f64)]) -> String {
    let body: String = pts.iter().map(|(x, y)| format!("10\n{x}\n20\n{y}\n")).collect();
    format!("0\nLWPOLYLINE\n8\n0\n90\n{}\n70\n1\n{body}", pts.len())
}

/// A closed cubic SPLINE from the control points of its Bezier spans.
fn spline(ctrl: &[(f64, f64)]) -> String {
    let spans = (ctrl.len() - 1) / 3;
    let mut knots = vec![0; 4];
    knots.extend((1..spans).flat_map(|i| [i; 3]));
    knots.extend([spans; 4]);
    let knots_text: String = knots.iter().map(|k| format!("40\n{k}\n")).collect();
    let points: String = ctrl.iter().map(|(x, y)| format!("10\n{x:.6}\n20\n{y:.6}\n30\n0\n")).collect();
    format!("0\nSPLINE\n8\n0\n70\n9\n71\n3\n72\n{}\n73\n{}\n74\n0\n{knots_text}{points}", knots.len(), ctrl.len())
}

/// The plate of four lines whose last line stops 0.002 in before the corner.
fn gap() -> String {
    let mut sides = SIDES;
    sides[3][3] = 0.002;
    inches(&(lines(&sides) + HOLE))
}

/// A closed polyline with two sides that are shorter than the join tolerance.
fn short_pieces() -> String {
    inches(&(ring(&[(0.0, 0.0), (3.9996, 0.0), (3.9999, 0.0001), (4.0, 0.0004), (4.0, 3.0), (0.0, 3.0)]) + HOLE))
}

/// A closed spline whose corner at (4, 0) is one span with a size of 0.0004 in.
fn tiny_fillet() -> String {
    let e = 0.0004;
    let ctrl = [
        (0.0, 0.0), (1.0, 0.0), (3.0, 0.0), (4.0 - e, 0.0), (4.0 - e / 2.0, 0.0), (4.0, e / 2.0), (4.0, e), (4.0, 1.0),
        (4.0, 2.0), (4.0, 3.0), (3.0, 3.0), (1.0, 3.0), (0.0, 3.0), (0.0, 2.0), (0.0, 1.0), (0.0, 0.0),
    ];
    inches(&(spline(&ctrl) + HOLE))
}

/// The plate, and a line that leaves its corner (4, 3).
fn branch() -> String {
    inches(&(lines(&SIDES) + &line([4.0, 3.0, 5.0, 3.0]) + HOLE))
}

/// Two plates that share the side (4, 0)-(4, 3).
fn shared_edge() -> String {
    inches(&(lines(&SIDES) + &lines(&[[4.0, 0.0, 6.0, 0.0], [6.0, 0.0, 6.0, 3.0], [6.0, 3.0, 4.0, 3.0]]) + HOLE))
}

fn whole() -> SrcRef {
    SrcRef::Entity("plate".into())
}

fn layer() -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("0".into()) }])
}

fn pick(id: ChainId) -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(id) }])
}

fn create(world: &World, h: &mut History, src: SrcRef) {
    h.execute(world, CreateOperation::new(world, "Cut", TORCH, src, OpParams::PlasmaProfile(stock_plasma_op())).expect("op"));
}

/// The roles that a Plasma Profile on `src` of `dxf` cuts, or why it refuses.
fn cut(tag: &str, dxf: &str, src: impl FnOnce(&World) -> SrcRef) -> Result<Vec<ContourRole>, String> {
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("9556-{tag}"), dxf);
    let src = src(&world);
    create(&world, &mut h, src);
    let made = GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    h.execute(&world, made?);
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath");
    Ok(tp.path.plasma.as_ref().expect("plasma record").torches.iter().map(|t| t.role).collect())
}

/// The whole profile and its layer both refuse `dxf`, and the text has each of `says`.
fn refuses(tag: &str, dxf: &str, says: &[&str]) {
    for (how, src) in [("whole", whole()), ("layer", layer())] {
        match cut(&format!("{tag}-{how}"), dxf, |_| src) {
            Ok(roles) => panic!("{tag} ({how}): a broken outline generates and cuts {roles:?}"),
            Err(why) => {
                for text in says {
                    assert!(why.contains(text), "{tag} ({how}): '{text}' is not in: {why}");
                }
            }
        }
    }
}

fn open_chain(world: &World) -> ChainId {
    let (_, sk) = sketch::find(world, "plate").expect("plate sketch");
    let [open] = sk.data.chains().open.as_slice() else { panic!("one open run: {:?}", sk.data.chains()) };
    open.id
}

#[test]
fn an_outline_with_a_gap_refuses_with_the_place_and_the_gap() {
    refuses("gap", &gap(), &["'plate'", "layer '0'", "X0.0000 Y0.0000", "X0.0000 Y0.0020", "0.0020 in"]);
}

#[test]
fn an_outline_that_lost_short_pieces_refuses_with_the_place_and_the_gap() {
    refuses("short", &short_pieces(), &["layer '0'", "X3.9996 Y0.0000", "X4.0000 Y0.0004", "0.0006 in", "2 pieces"]);
}

#[test]
fn a_spline_outline_with_a_tiny_fillet_refuses_with_the_place_and_the_gap() {
    refuses("fillet", &tiny_fillet(), &["layer '0'", "X3.9996 Y0.0000", "X4.0000 Y0.0004", "0.0006 in"]);
}

#[test]
fn an_outline_with_a_branch_refuses_with_the_place() {
    refuses("branch", &branch(), &["layer '0'", "X4.0000 Y3.0000", "3 curve ends"]);
}

#[test]
fn two_outlines_that_share_an_edge_refuse_with_the_place() {
    refuses("shared", &shared_edge(), &["layer '0'", "X4.0000 Y0.0000", "3 curve ends"]);
}

/// The exact plate, the plate with a side drawn twice, and the #5610 plate (one
/// side of 0.0001 in, whose loop import keeps) lost nothing: hole, then outline.
#[test]
fn a_drawing_that_lost_nothing_still_generates() {
    let good = inches(&(lines(&SIDES) + HOLE));
    let twice = inches(&(lines(&SIDES) + &line(SIDES[0]) + HOLE));
    let short_side = inches(&(ring(&[(0.0, 0.0), (4.0, 0.0), (4.0, 0.0001), (4.0, 3.0), (0.0, 3.0)]) + HOLE));
    for (tag, dxf) in [("good", good), ("twice", twice), ("short-side", short_side)] {
        for (how, src) in [("whole", whole()), ("layer", layer())] {
            let roles = cut(&format!("{tag}-{how}"), &dxf, |_| src);
            assert_eq!(roles, Ok(vec![ContourRole::Inner, ContourRole::Outer]), "{tag} ({how})");
        }
    }
}

/// #1870: an open run that is picked by itself is cut on its centre line.
#[test]
fn an_open_run_that_is_picked_as_a_run_still_generates() {
    let open = inches(&(lines(&SIDES[..3]) + HOLE));
    for (tag, dxf) in [("picked-gap", gap()), ("picked-open", open)] {
        let roles = cut(tag, &dxf, |world| pick(open_chain(world)));
        assert_eq!(roles, Ok(vec![ContourRole::Open]), "{tag}");
    }
}

/// The run is open only because import left out the pieces between its ends, so
/// the pick of it is no statement that the drawing has an open run there.
#[test]
fn a_picked_run_that_import_opened_refuses() {
    let why = cut("picked-short", &short_pieces(), |world| pick(open_chain(world))).expect_err("a run that lost pieces");
    assert!(why.contains("2 pieces") && why.contains("X3.9996 Y0.0000"), "{why}");
}

/// `dxf` with its hole on the layer `holes`.
fn hole_layer(dxf: &str) -> String {
    dxf.replace("0\nCIRCLE\n8\n0\n", "0\nCIRCLE\n8\nholes\n")
}

fn holes() -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer("holes".into()) }])
}

fn hole_chain(world: &World) -> ChainId {
    let (_, sk) = sketch::find(world, "plate").expect("plate sketch");
    sk.data.chains().closed.iter().find(|c| c.segments.len() == 1).expect("the circle").id
}

/// #9580: the outline of a picked hole is broken, so its Auto side is not sure:
/// the hole on its own layer, by itself on the layer of the outline, and beside
/// the open run that is picked as one.
#[test]
fn a_picked_hole_in_a_broken_outline_refuses_and_names_the_way_out() {
    for (tag, dxf) in [("gap", gap()), ("short", short_pieces()), ("fillet", tiny_fillet()), ("branch", branch()), ("shared", shared_edge())] {
        let by_layer = cut(&format!("holes-{tag}"), &hole_layer(&dxf), |_| holes());
        let by_itself = cut(&format!("hole-{tag}"), &dxf, |world| pick(hole_chain(world)));
        for (how, made) in [("layer", by_layer), ("itself", by_itself)] {
            let why = made.expect_err(&format!("{tag} ({how}): the hole is cut on a side that is not sure"));
            for text in ["cannot determine inside vs outside automatically", "layer '0'", "Close the gap in the drawing", "each closed contour of the part in one operation"] {
                assert!(why.contains(text), "{tag} ({how}): '{text}' is not in: {why}");
            }
        }
    }
    let both = cut("holes-run", &hole_layer(&gap()), |world| {
        let (SrcRef::Selection(mut a), SrcRef::Selection(b)) = (holes(), pick(open_chain(world))) else { unreachable!() };
        a.extend(b);
        SrcRef::Selection(a)
    });
    assert!(both.is_err(), "the run and the hole: {both:?}");
}

/// The ring of `job` in its open or its closed drawing, with a stated side or on Auto.
fn ring_of(job: &Job, dxf: &str, side: Option<ChainSide>) -> Result<Vec<ContourRole>, String> {
    let (dir, world, mut h) = setup_sketch_plasma_world(&format!("9675-{}", job.tag), dxf);
    let _ = std::fs::remove_dir_all(&dir);
    let ring = sketch::find(&world, "plate").expect("plate").1.data.chains().by_layer("ring")[0].id();
    let mut op = stock_plasma_op();
    (op.lead_in, op.lead_out) = (1.0, 1.0);
    op.chain_overrides = side.map(|_| ChainOverride { entity: "plate".into(), chain: ring, side, reverse: false }).into_iter().collect();
    h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, pick(ring), OpParams::PlasmaProfile(op)).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string())?);
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath");
    Ok(tp.path.plasma.as_ref().expect("plasma record").torches.iter().map(|t| t.role).collect())
}

/// #9675, #9642: each job of the two issues and of the reviews of #9707 asks on Auto. Its closed
/// drawing, and a stated side, cut the ring on its side.
#[test]
fn a_ring_beside_an_open_contour_asks_and_a_stated_side_is_cut() {
    let jobs = broken().into_iter().chain(met_corners()).chain(good_with_lines()).chain([beside_a_large_sheet("sheet-900", 4.0, 30, 1000)]);
    for job in jobs {
        let why = ring_of(&job, &job.open, None).expect_err(job.tag);
        for text in ["cannot determine inside vs outside automatically", "a contour that is not closed", "is no safe way out"] {
            assert!(why.contains(text), "{}: '{text}' is not in: {why}", job.tag);
        }
        let (role, side) = if job.hole { (ContourRole::Inner, ChainSide::Inside) } else { (ContourRole::Outer, ChainSide::Outside) };
        assert_eq!(ring_of(&job, &job.closed, None), Ok(vec![role]), "{}: closed", job.tag);
        assert_eq!(ring_of(&job, &job.open, Some(side)), Ok(vec![role]), "{}: stated", job.tag);
    }
}

/// #10168: the outline is only a HATCH. The plate in lines, with the same HATCH as its fill, and a
/// stated side cut the hole inside.
#[test]
fn a_hole_in_an_outline_that_is_only_a_hatch_asks_and_a_stated_side_is_cut() {
    let job = hatch_only();
    let why = ring_of(&job, &job.open, None).expect_err("asks");
    for text in ["cannot determine inside vs outside automatically", "a HATCH on layer 'fill'", "delete the HATCH. Then pick each closed contour", "no safe way out", FRAME] {
        assert!(why.contains(text), "'{text}' is not in: {why}");
    }
    assert_eq!(ring_of(&job, &job.closed, None), Ok(vec![ContourRole::Inner]));
    assert_eq!(ring_of(&job, &job.open, Some(ChainSide::Inside)), Ok(vec![ContourRole::Inner]));
}

/// The same picks with the side Inside, and with a good outline, cut the hole inside.
#[test]
fn a_picked_hole_with_a_side_or_a_good_outline_is_cut_inside() {
    let good = inches(&(lines(&SIDES) + HOLE));
    for (tag, dxf, stated) in [("gap", gap(), true), ("branch", branch(), true), ("good", good, false)] {
        let (dir, world, mut h) = setup_sketch_plasma_world(&format!("9580-side-{tag}"), &hole_layer(&dxf));
        let mut op = stock_plasma_op();
        if stated {
            let row = ChainOverride { entity: "plate".into(), chain: hole_chain(&world), side: Some(ChainSide::Inside), reverse: false };
            op.chain_overrides = vec![row];
        }
        h.execute(&world, CreateOperation::new(&world, "Cut", TORCH, holes(), OpParams::PlasmaProfile(op)).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, "Cut").unwrap_or_else(|e| panic!("{tag}: {e}")));
        let tp = model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath");
        let roles: Vec<_> = tp.path.plasma.as_ref().expect("plasma record").torches.iter().map(|t| t.role).collect();
        assert_eq!(roles, [ContourRole::Inner], "{tag}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plasma_broken_outline_39d1f31.camproj")
}

#[test]
fn a_program_cached_before_the_refusal_reads_stale_and_cannot_post() {
    let text = std::fs::read_to_string(fixture()).expect("the recorded project");
    let world = new_world();
    project::open(&world, &text).expect("opens");
    let op = model::find_by_name(&world, "Cut").expect("op");
    let cached = model::toolpath_of(&world, &op).expect("the old cache");
    let roles: Vec<_> = cached.path.plasma.as_ref().expect("plasma record").torches.iter().map(|t| t.role).collect();
    assert!(roles.contains(&ContourRole::Open), "the old cache cuts the outline on its line: {roles:?}");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Stale);
    let why = posting::post_setup(&world, &std::env::temp_dir().join("camcraft-9556-stale.nc")).expect_err("never posts");
    assert!(why.contains("regenerate before posting"), "{why}");
}

/// #9580: `gap()` with the hole on the layer `holes`, which is the pick; made
/// and saved on the code of 687645633d. Never record it again.
fn holes_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/broken_outline_6876456_plasma_holes.camproj")
}

#[test]
fn a_hole_cached_as_an_outside_reads_stale_and_cannot_post() {
    let world = new_world();
    project::open(&world, &std::fs::read_to_string(holes_fixture()).expect("the recorded project")).expect("opens");
    let op = model::find_by_name(&world, "Cut").expect("op");
    let cached = model::toolpath_of(&world, &op).expect("the old cache");
    let roles: Vec<_> = cached.path.plasma.as_ref().expect("plasma record").torches.iter().map(|t| t.role).collect();
    assert_eq!(roles, [ContourRole::Outer], "the old cache cuts the hole as an outside");
    assert_eq!(operation::status_of(&world, &op), OpStatus::Stale);
    let why = posting::post_setup(&world, &std::env::temp_dir().join("camcraft-9580-stale.nc")).expect_err("never posts");
    assert!(why.contains("regenerate before posting"), "{why}");
}
