//! #9574, #9580: a 2D Contour and a 2D Chamfer on a DXF whose outline is broken.
//! The whole profile, or the layer of the outline, refuses with the layer, the
//! place and the gap. A hole that is picked without its outline has no sure
//! Auto side then: it asks, and an explicit side is the way out.
//!
//! The project fixtures are `branch()` (whole profile) and `gap()` (layer
//! `holes`), generated and saved on the code of 687645633d, before the
//! refusals. Never record them again with the refusals in place.
//! Gate map: covers app::operation (dxf_outline, contour_sketch,
//! contour_sketch_pick, chamfer_sketch, stamp).
//! Provenance: our own tests over our own made-up drawings.

use super::*;
use camcraft_app::cl::Toolpath;

pub(super) const CONE: &str = "CM-0600-90";
/// The four sides of the 100 x 60 plate.
const SIDES: [[f64; 4]; 4] = [[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 100.0, 60.0], [100.0, 60.0, 0.0, 60.0], [0.0, 60.0, 0.0, 0.0]];

fn lines(all: &[[f64; 4]]) -> String {
    all.iter().map(|[x, y, u, v]| format!("0\nLINE\n8\nouter\n10\n{x}\n20\n{y}\n11\n{u}\n21\n{v}\n")).collect()
}

/// A drawing in millimetres: `outline`, and a hole of radius 10 at (50, 30) on
/// the layer `holes`.
fn drawing(outline: &str) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{outline}\
         0\nCIRCLE\n8\nholes\n10\n50\n20\n30\n40\n10\n0\nENDSEC\n0\nEOF\n"
    )
}

/// The plate whose last side stops 0.05 mm before the corner.
fn gap() -> String {
    let mut sides = SIDES;
    sides[3][3] = 0.05;
    drawing(&lines(&sides))
}

/// The plate with two pieces at the corner (100, 0) that are shorter than the join tolerance.
fn short_pieces() -> String {
    drawing(&lines(&[
        [0.0, 0.0, 99.99, 0.0], [99.99, 0.0, 99.9975, 0.0025], [99.9975, 0.0025, 100.0, 0.01], [100.0, 0.01, 100.0, 60.0],
        SIDES[2], SIDES[3],
    ]))
}

/// The plate, and a line that leaves its corner (100, 60).
fn branch() -> String {
    drawing(&(lines(&SIDES) + &lines(&[[100.0, 60.0, 120.0, 60.0]])))
}

/// Four sides that stop 3 mm before each corner.
fn four_gaps() -> String {
    drawing(&lines(&[[3.0, 0.0, 97.0, 0.0], [100.0, 3.0, 100.0, 57.0], [97.0, 60.0, 3.0, 60.0], [0.0, 57.0, 0.0, 3.0]]))
}

fn broken() -> [(&'static str, String); 4] {
    [("gap", gap()), ("short", short_pieces()), ("branch", branch()), ("four", four_gaps())]
}

/// The tip stands 0.6 mm off the edge, so the radius of the ride shows its side.
pub(super) fn chamfer() -> OpParams {
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { width, minimum_cone_radius, clearance_z, top_z, tolerance, .. } = &mut params {
        *width = 0.5;
        *minimum_cone_radius = 0.6;
        *clearance_z = Height::fixed(20.0);
        *top_z = Height::fixed(10.0);
        *tolerance = 0.01;
    }
    params
}

fn whole() -> SrcRef {
    SrcRef::Entity("plate".into())
}

pub(super) fn layer(name: &str) -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(name.into()) }])
}

fn pick(id: ChainId) -> SrcRef {
    SrcRef::Selection(vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(id) }])
}

/// The first chain of `layer`.
fn chain_on(world: &World, layer: &str) -> ChainId {
    sketch::find(world, "plate").expect("plate").1.data.chains().by_layer(layer)[0].id()
}

pub(super) fn sheet(tag: &str, dxf: &str) -> (PathBuf, World, History) {
    let dir = tmp_dir(&format!("broken-{tag}"));
    let world = new_world();
    let mut h = History::default();
    run(&world, &mut h, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 }, Location::default()), "stock");
    for name in [TOOL, CONE] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).expect("catalog tool").1;
        run(&world, &mut h, AddTool::new(&world, name, tool), "tool");
    }
    let path = write_dxf(&dir, "plate.dxf", dxf);
    run(&world, &mut h, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "dxf");
    (dir, world, h)
}

/// What an operation makes of `dxf`; `of` gives its source and its parameters.
pub(super) fn cut(tag: &str, dxf: &str, of: impl FnOnce(&World) -> (SrcRef, OpParams)) -> Result<Toolpath, String> {
    let (dir, world, mut h) = sheet(tag, dxf);
    let (src, params) = of(&world);
    let tool = if matches!(params, OpParams::Chamfer2D { .. }) { CONE } else { TOOL };
    run(&world, &mut h, CreateOperation::new(&world, "Cut", tool, src, params), "operation");
    let made = GenerateOperation::new(&world, "Cut").map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    h.execute(&world, made?);
    Ok(model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("toolpath").path)
}

/// The radius at which the tool goes round the hole.
fn radius(path: &Toolpath) -> f64 {
    let arcs = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_some());
    arcs.map(|m| (m.to.x - 50.0).hypot(m.to.y - 30.0)).fold(0.0, f64::max)
}

pub(super) fn refuses(tag: &str, made: Result<Toolpath, String>, says: &[&str]) {
    match made {
        Ok(path) => panic!("{tag}: generates {} moves, round the hole at radius {:.3}", path.moves.len(), radius(&path)),
        Err(why) => says.iter().for_each(|text| assert!(why.contains(text), "{tag}: '{text}' is not in: {why}")),
    }
}

/// What the text says of the outline of each drawing of `broken`.
fn place(tag: &str) -> &'static [&'static str] {
    match tag {
        "gap" => &["X0.000 Y0.000", "X0.000 Y0.050", "0.050 mm"],
        "short" => &["X99.990 Y0.000", "X100.000 Y0.010", "0.014 mm", "2 pieces"],
        "branch" => &["X100.000 Y60.000", "3 curve ends"],
        _ => &["X3.000 Y0.000", "X0.000 Y3.000", "4.243 mm"],
    }
}

#[test]
fn a_contour_and_a_chamfer_of_a_broken_outline_refuse_with_the_place_and_the_gap() {
    for (kind, params) in [("contour", stock_contour_params()), ("chamfer", chamfer())] {
        for (tag, dxf) in broken() {
            for (how, src) in [("whole", whole()), ("layer", layer("outer"))] {
                let tag2 = format!("{kind}-{tag}-{how}");
                let made = cut(&tag2, &dxf, |_| (src, params.clone()));
                refuses(&tag2, made.clone(), &["'plate'", "outer"]);
                refuses(&tag2, made, place(tag));
            }
        }
    }
}

/// An open run that the user picks by itself, or gives a side to, is cut.
#[test]
fn an_open_run_that_the_user_states_still_generates() {
    let picked = cut("run-picked", &gap(), |world| (pick(chain_on(world, "outer")), stock_contour_params()));
    assert!(picked.is_ok(), "{picked:?}");
    let sided = cut("run-sided", &gap(), |world| {
        let mut params = stock_contour_params();
        if let OpParams::Contour { chain_overrides, .. } = &mut params {
            *chain_overrides = vec![
                ChainOverride { entity: "plate".into(), chain: chain_on(world, "outer"), side: Some(ChainSide::Right), reverse: false },
                ChainOverride { entity: "plate".into(), chain: chain_on(world, "holes"), side: Some(ChainSide::Inside), reverse: false },
            ];
        }
        (whole(), params)
    });
    assert!(sided.is_ok(), "{sided:?}");
}

/// Import left out the pieces between the ends, so the pick does not say that
/// the drawing has an open run there.
#[test]
fn a_picked_run_that_import_opened_refuses() {
    let made = cut("run-short", &short_pieces(), |world| (pick(chain_on(world, "outer")), stock_contour_params()));
    refuses("run-short", made, &["X99.990 Y0.000", "2 pieces"]);
}

/// Short pieces at one end only are no gap: a tail of 0.016 mm is a lost detail,
/// and a tail of 0.4 mm is refused as a lost part.
#[test]
fn a_picked_run_that_lost_its_tail_says_what_it_lost() {
    let run = |n: i32| {
        let tail: Vec<_> = (0..n).map(|i| [-0.008 * f64::from(i), 0.0, -0.008 * f64::from(i + 1), 0.0]).collect();
        drawing(&(lines(&[[0.0, 0.0, 100.0, 0.0]]) + &lines(&tail)))
    };
    let of = |world: &World| (pick(chain_on(world, "outer")), stock_contour_params());
    let short = cut("tail-short", &run(2), of);
    assert!(short.is_ok(), "{short:?}");
    let long = cut("tail-long", &run(50), of);
    refuses("tail-long", long, &["lost a part at its end", "X0.000 Y0.000", "X-0.400 Y0.000", "50 pieces"]);
}

#[test]
fn a_hole_without_its_broken_outline_has_no_auto_side() {
    for (kind, params) in [("contour", stock_contour_params()), ("chamfer", chamfer())] {
        for (tag, dxf) in broken() {
            for by_layer in [true, false] {
                let tag = format!("side-{kind}-{tag}-{by_layer}");
                let made = cut(&tag, &dxf, |world| {
                    (if by_layer { layer("holes") } else { pick(chain_on(world, "holes")) }, params.clone())
                });
                refuses(&tag, made, &["cannot determine inside vs outside automatically", "not closed: on layer 'outer'", "Close the gap in the drawing"]);
            }
        }
    }
}

#[test]
fn a_hole_with_a_stated_side_still_generates_inside() {
    for (tag, dxf) in broken() {
        let made = cut(&format!("row-{tag}"), &dxf, |world| {
            let mut params = stock_contour_params();
            if let OpParams::Contour { chain_overrides, .. } = &mut params {
                *chain_overrides =
                    vec![ChainOverride { entity: "plate".into(), chain: chain_on(world, "holes"), side: Some(ChainSide::Inside), reverse: false }];
            }
            (layer("holes"), params)
        });
        let r = radius(&made.expect("a row with the side Inside"));
        assert!((r - 8.0).abs() < 0.02, "{tag}: 2 mm inside the hole: {r}");
        for mut params in [stock_contour_params(), chamfer()] {
            if let OpParams::Contour { side, .. } | OpParams::Chamfer2D { side, .. } = &mut params {
                *side = Side::Inside;
            }
            let made = cut(&format!("op-side-{tag}"), &dxf, |_| (layer("holes"), params));
            let r = radius(&made.expect("an operation with the side Inside"));
            assert!(r < 10.0, "{tag}: inside the hole: {r}");
        }
    }
}

#[test]
fn a_hole_of_a_good_outline_is_still_inside() {
    let plate = cut("ok-whole", &drawing(&lines(&SIDES)), |_| (whole(), stock_contour_params())).expect("a whole plate");
    // The outside of the plate has arcs at its corners, far from the hole.
    let near_hole = |m: &&camcraft_app::cl::Move| m.kind == MoveKind::Feed && m.arc.is_some() && (m.to.x - 50.0).hypot(m.to.y - 30.0) < 20.0;
    let hole: Vec<_> = plate.moves.iter().filter(near_hole).map(|m| (m.to.x - 50.0).hypot(m.to.y - 30.0)).collect();
    assert!(!hole.is_empty() && hole.iter().all(|r| (r - 8.0).abs() < 0.02), "the hole of the whole plate is inside: {hole:?}");
    for params in [stock_contour_params(), chamfer()] {
        let r = radius(&cut("ok-good", &drawing(&lines(&SIDES)), |_| (layer("holes"), params)).expect("the hole of a good plate"));
        assert!(r > 5.0 && r < 10.0, "inside the hole: {r}");
    }
}

/// Review 1 of #9616: a disc of radius `r` at (50, 30), and two centre lines that end `over` past it.
fn marked_disc(r: f64, over: f64) -> String {
    let half = r + over;
    let marks = lines(&[[50.0 - half, 30.0, 50.0 + half, 30.0], [50.0, 30.0 - half, 50.0, 30.0 + half]]);
    drawing(&marks.replace("outer", "marks")).replace("8\nholes", "8\nouter").replace("40\n10\n", &format!("40\n{r}\n"))
}

/// #9675: the marks are open lines, so the disc asks; with the side Outside it is cut there.
#[test]
fn a_round_part_with_centre_marks_asks_and_is_cut_on_a_stated_side() {
    for (r, over) in [(5.0, 3.0), (12.0, 20.0)] {
        for (kind, params, off) in [("contour", stock_contour_params(), 2.0), ("chamfer", chamfer(), 0.0)] {
            let tag = format!("disc-{kind}-{r}-{over}");
            let auto = cut(&tag, &marked_disc(r, over), |world| (pick(chain_on(world, "outer")), params.clone()));
            refuses(&tag, auto, &["cannot determine inside vs outside automatically", "not closed: on layer 'marks'"]);
            let mut stated = params;
            if let OpParams::Contour { side, .. } | OpParams::Chamfer2D { side, .. } = &mut stated {
                *side = Side::Outside;
            }
            let at = radius(&cut(&tag, &marked_disc(r, over), |_| (layer("outer"), stated)).unwrap_or_else(|e| panic!("{tag}: {e}")));
            // The contour stands the radius of its tool outside; the cone rides outside of the edge.
            assert!(if off > 0.0 { (at - r - off).abs() < 0.02 } else { at > r }, "{tag}: {at}");
        }
    }
}

/// The page shows no Auto side where the operation has none.
#[test]
fn the_chain_rows_show_no_auto_side_in_a_broken_outline() {
    for (tag, dxf, side) in [("good", drawing(&lines(&SIDES)), Some(Side::Inside)), ("gap", gap(), None)] {
        let (dir, world, _) = sheet(&format!("rows-{tag}"), &dxf);
        let infos = operation::sketch_chain_infos(&world, &layer("holes"));
        assert_eq!(infos.iter().map(|i| i.auto_side).collect::<Vec<_>>(), [side], "{tag}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The recorded projects: name, tool kind, drawing and source.
fn recorded() -> [(&'static str, OpParams, String, SrcRef); 4] {
    [
        ("contour_whole", stock_contour_params(), branch(), whole()),
        ("contour_holes", stock_contour_params(), gap(), layer("holes")),
        ("chamfer_whole", chamfer(), branch(), whole()),
        ("chamfer_holes", chamfer(), gap(), layer("holes")),
    ]
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/broken_outline_6876456_{name}.camproj"))
}

#[test]
fn a_program_cached_before_the_refusals_reads_stale_and_cannot_post() {
    for (name, ..) in recorded() {
        let world = new_world();
        project::open(&world, &std::fs::read_to_string(fixture(name)).expect("the recorded project")).expect("opens");
        let op = model::find_by_name(&world, "Cut").expect("op");
        let r = radius(&model::toolpath_of(&world, &op).expect("the old cache").path);
        assert!(name.ends_with("whole") || r > 10.0, "{name}: the old cache cuts the hole as an outside: {r}");
        assert_eq!(operation::status_of(&world, &op), OpStatus::Stale, "{name}");
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        let why = posting::post_setup_unwritten(&world).expect_err("never posts");
        assert!(why.contains("regenerate before posting"), "{name}: {why}");
    }
}
