//! #10168: an outline that is only a HATCH is no contour, so its hole reads as an outside. A 2D
//! Contour and a 2D Chamfer on side Auto ask, and name the HATCH and its layer. A fill in an outline
//! that is drawn asks nothing. A saved project keeps the answer.
//! Gate map: covers app::operation (dxf_hatch, dxf_outline, contour_sketch_pick, chamfer_sketch),
//! app::project (sketch_dto, skipped_hatch_version).
//! Provenance: our own tests over our own made-up drawings.

use super::broken_outline::{chamfer, cut, layer, refuses};
use super::broken_outline_far::cuts_right;
use super::layouts::{faults, layouts, Form, Shape, PART};
use super::open_contours::{Job, circle, drawing, hatch, hatch_only, lines, sides, FRAME};
use super::*;
use serde_json::{json, Value};

const ASKS: [&str; 4] = [
    "cannot determine inside vs outside automatically", "a HATCH on layer 'fill' from X0.000 Y0.000 to X100.000 Y60.000",
    "no contour is drawn on that boundary", "Draw each outline of the part as lines and delete the HATCH",
];

fn whole() -> SrcRef {
    SrcRef::Entity("plate".into())
}

fn both() -> [(&'static str, OpParams); 2] {
    [("contour", stock_contour_params()), ("chamfer", chamfer())]
}

#[test]
fn a_hole_in_an_outline_that_is_only_a_hatch_asks_for_its_side() {
    for (kind, params) in both() {
        for (how, src) in [("layer", layer("ring")), ("whole", whole())] {
            let tag = format!("hatch-{kind}-{how}");
            refuses(&tag, cut(&tag, &hatch_only().open, |_| (src, params.clone())), &ASKS);
        }
    }
}

/// The ways out follow the rule of #9675. A contour knows no outline that is only a HATCH, so its text
/// says that a side of one's own is not safe. A chamfer has no lead, so it can take two operations.
#[test]
fn each_way_out_is_the_drawing_or_a_safe_job() {
    let words = |params| cut("hatch-words", &hatch_only().open, |_| (layer("ring"), params)).expect_err("asks");
    let contour = words(stock_contour_params());
    let not_safe = "A side that you choose is no safe way out while an outline is only a HATCH";
    assert!(contour.contains(not_safe) && contour.contains("in one operation, with the side on Auto") && contour.ends_with(FRAME), "{contour}");
    let two = "in two operations (Outside for the outlines and the islands that stay, Inside for the holes)";
    let chamfer = words(chamfer());
    assert!(chamfer.contains(two) && !chamfer.contains(not_safe) && !chamfer.contains("on Auto") && chamfer.ends_with(FRAME), "{chamfer}");
}

/// The control: a plate in lines with a section fill. The stated side in the drawing with the
/// HATCH only is the way out.
#[test]
fn a_fill_in_a_drawn_plate_and_a_stated_side_are_cut_as_before() {
    cuts_right(&hatch_only());
}

/// A boundary that is not understood does not stop the import, and it is not silent.
#[test]
fn a_hatch_without_a_boundary_that_can_be_read_asks() {
    let dxf = drawing(&("0\nHATCH\n8\nfill\n".to_owned() + &circle("ring", [50.0, 30.0, 8.0])));
    for (kind, params) in both() {
        let tag = format!("unread-{kind}");
        refuses(&tag, cut(&tag, &dxf, |_| (layer("ring"), params)), &["a HATCH on layer 'fill' whose boundary cannot be read"]);
    }
}

/// A HATCH beside the part, or in it, changes no side.
#[test]
fn a_hatch_that_is_not_round_the_contour_asks_nothing() {
    for (tag, at) in [("beside", [150.0, 0.0, 180.0, 60.0]), ("in-it", [48.0, 28.0, 52.0, 32.0])] {
        let dxf = drawing(&(hatch("fill", at) + &circle("ring", [50.0, 30.0, 8.0])));
        for (kind, params) in both() {
            let made = cut(&format!("{tag}-{kind}"), &dxf, |_| (layer("ring"), params));
            assert!(made.is_ok(), "{tag} {kind}: {made:?}");
        }
    }
}

/// A HATCH on the layer `fill` with one boundary path of the vertices (x, y, bulge).
fn fill(all: &[(f64, f64, f64)]) -> String {
    let path: String = all.iter().map(|(x, y, b)| format!("10\n{x}\n20\n{y}\n42\n{b}\n")).collect();
    format!("0\nHATCH\n8\nfill\n91\n1\n92\n3\n72\n1\n73\n1\n93\n{}\n{path}97\n0\n75\n0\n76\n1\n98\n0\n", all.len())
}

/// The boundary goes round the hole and does not hold it: one path with a slit to the hole, or two
/// halves that meet at it. With the plate in lines, the same fills change nothing.
#[test]
fn a_hole_that_the_fill_goes_round_asks_for_its_side() {
    let slit = fill(&[
        (0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0), (0.0, 30.0, 0.0),
        (42.0, 30.0, -1.0), (58.0, 30.0, -1.0), (42.0, 30.0, 0.0), (0.0, 30.0, 0.0),
    ]);
    let halves = fill(&[(0.0, 0.0, 0.0), (100.0, 0.0, 0.0), (100.0, 30.0, 0.0), (58.0, 30.0, -1.0), (42.0, 30.0, 0.0), (0.0, 30.0, 0.0)])
        + &fill(&[(0.0, 30.0, 0.0), (42.0, 30.0, -1.0), (58.0, 30.0, 0.0), (100.0, 30.0, 0.0), (100.0, 60.0, 0.0), (0.0, 60.0, 0.0)]);
    let ring = [50.0, 30.0, 8.0];
    for (tag, fills) in [("slit", slit), ("halves", halves)] {
        let part = fills + &circle("ring", ring);
        let job = Job { tag, open: drawing(&part), closed: drawing(&(part + &sides("outer", [0.0, 0.0, 100.0, 60.0], 0.0))), ring, hole: true };
        for (kind, params) in both() {
            for (how, src) in [("layer", layer("ring")), ("whole", whole())] {
                let tag = format!("{tag}-{kind}-{how}");
                refuses(&tag, cut(&tag, &job.open, |_| (src, params.clone())), &[
                    ASKS[0], ASKS[3], "a HATCH on layer 'fill', the fill from X0.000 Y0.000 to X100.000 Y60.000", "goes round this contour",
                ]);
            }
        }
        cuts_right(&job);
    }
}

/// The plates with holes, islands and parts of #9675, each with a section fill in its outlines. The
/// cut is the same, move by move, as in the drawing with no fill.
#[test]
fn a_section_fill_in_drawn_outlines_changes_no_move() {
    let path = |s: &Shape| match s.form {
        Form::Ring([x, y, r]) => fill(&[(x - r, y, 1.0), (x + r, y, 1.0)]),
        Form::Rect(r) => hatch("fill", r),
    };
    for l in layouts() {
        let fills: String = l.shapes.iter().map(path).collect();
        let with = l.dxf(false, 0).replacen("ENTITIES\n", &format!("ENTITIES\n{fills}"), 1);
        let picks = SrcRef::Selection(l.layers(&PART).into_iter().map(|n| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(n.into()) }).collect());
        for (kind, params) in both() {
            let moves = |dxf: &str| cut(&format!("fills-{kind}-{}", l.tag), dxf, |_| (picks.clone(), params.clone())).unwrap_or_else(|e| panic!("{kind} {}: {e}", l.tag)).moves;
            assert_eq!(moves(&with), moves(&l.dxf(false, 0)), "{kind} {}", l.tag);
        }
    }
}

/// A part in a window that only a fill shows. It asks, for the fill in one path for each outline and
/// in two halves. With a stated side the lead goes through the wall of the window: the text says so.
#[test]
fn a_part_in_a_window_that_only_a_fill_shows_asks_and_no_side_is_offered() {
    let (outer, window, part) = ([20.0, 20.0, 180.0, 140.0], [50.0, 40.0, 150.0, 120.0], [53.0, 43.0, 147.0, 117.0]);
    let half = |y: f64, end: f64| {
        fill(&[(20.0, 80.0, 0.0), (20.0, end, 0.0), (180.0, end, 0.0), (180.0, 80.0, 0.0), (150.0, 80.0, 0.0), (150.0, y, 0.0), (50.0, y, 0.0), (50.0, 80.0, 0.0)])
    };
    let lines_of = sides("outer", outer, 0.0) + &sides("ring", part, 0.0);
    for (tag, fills) in [("paths", hatch("fill", outer) + &hatch("fill", window)), ("halves", half(40.0, 20.0) + &half(120.0, 140.0))] {
        let dxf = drawing(&(fills + &lines_of));
        let made = |side: Side| {
            let mut params = stock_contour_params();
            if let OpParams::Contour { side: s, lead, .. } = &mut params {
                (*s, *lead) = (side, Lead::Linear { length: 8.0 });
            }
            cut(&format!("window-{tag}"), &dxf, |_| (layer("ring"), params))
        };
        let text = made(Side::Auto).expect_err("asks");
        assert!(text.contains(ASKS[0]) && text.contains("is no safe way out while an outline is only a HATCH"), "{tag}: {text}");
        let wall = Shape { layer: "window", form: Form::Rect(window) };
        let wrong = faults(&made(Side::Outside).expect("a stated side is cut").moves, &[wall], &[], 2.0, 2.0);
        assert_eq!(wrong.len(), 1, "{tag}: when this is empty, the text can offer the side");
    }
}

/// A drawn loop through the same corners as the boundary, in another order, is not its outline.
#[test]
fn a_loop_through_the_corners_of_the_boundary_does_not_draw_it() {
    let path = fill(&[(0.0, 0.0, 0.0), (50.0, 30.0, 0.0), (100.0, 0.0, 0.0), (0.0, 100.0, 0.0)]);
    let outline = lines("outer", &[[0.0, 0.0, 100.0, 0.0], [100.0, 0.0, 50.0, 30.0], [50.0, 30.0, 0.0, 100.0], [0.0, 100.0, 0.0, 0.0]]);
    let dxf = drawing(&(path + &outline + &circle("ring", [40.0, 50.0, 3.0])));
    for (kind, params) in both() {
        let tag = format!("corners-{kind}");
        refuses(&tag, cut(&tag, &dxf, |_| (layer("ring"), params)), &[ASKS[0], "a HATCH on layer 'fill' from X0.000 Y0.000 to X100.000 Y100.000", ASKS[2]]);
    }
}

/// A document with the 2D Contour `Cut` on the layer `ring` of `dxf`.
fn job(tag: &str, dxf: &str) -> (World, History) {
    let dir = tmp_dir(&format!("hatch-{tag}"));
    let world = new_world();
    let mut h = History::default();
    run(&world, &mut h, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 }, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    run(&world, &mut h, AddTool::new(&world, TOOL, tool), "tool");
    let path = write_dxf(&dir, "plate.dxf", dxf);
    run(&world, &mut h, ImportDxf::new(&world, None, &path, &DxfOptions::default()), "dxf");
    run(&world, &mut h, CreateOperation::new(&world, "Cut", TOOL, layer("ring"), stock_contour_params()), "operation");
    let _ = std::fs::remove_dir_all(&dir);
    (world, h)
}

fn opened(file: &Value) -> World {
    let world = new_world();
    project::open(&world, &file.to_string()).unwrap_or_else(|e| panic!("opens: {e}"));
    world
}

fn saved(world: &World) -> Value {
    serde_json::from_str(&project::save_text(world).expect("saves")).expect("json")
}

fn profile(file: &mut Value) -> &mut Value {
    let rows = file["entities"].as_array_mut().expect("entities");
    &mut rows.iter_mut().find(|e| e["kind"] == json!("sketch")).expect("the profile")["sketch"]
}

#[test]
fn a_saved_project_keeps_the_answer_and_an_older_reader_refuses_the_file() {
    let step = json!(project::SKIPPED_HATCH_PROJECT_VERSION);
    for (tag, more) in [("hatch", hatch("fill", [0.0, 0.0, 100.0, 60.0])), ("unread", "0\nHATCH\n8\nfill\n".to_owned())] {
        let (world, _) = job(tag, &drawing(&(more + &circle("ring", [50.0, 30.0, 8.0]))));
        let asks = |world: &World| GenerateOperation::new(world, "Cut").err().unwrap_or_else(|| panic!("{tag}: asks")).to_string();
        let before = asks(&world);
        assert!(before.contains("a HATCH on layer 'fill'"), "{before}");
        let file = saved(&world);
        assert_eq!(file["version"], step, "{tag}: a build that does not know the key must refuse the file");
        let again = opened(&file);
        assert_eq!(asks(&again), before, "{tag}");
        assert_eq!(saved(&again), file, "{tag}");
        assert_eq!(sketch::find(&again, "plate").expect("plate").1, sketch::find(&world, "plate").expect("plate").1);
    }
    let (plain, _) = job("plain", &drawing(&circle("ring", [50.0, 30.0, 8.0])));
    let mut file = saved(&plain);
    assert_eq!(file["version"], json!(project::PROJECT_VERSION), "no hatch, no step");
    assert!(profile(&mut file).get("hatches").is_none());
}

#[test]
fn a_damaged_boundary_in_a_file_refuses_the_file() {
    let (world, _) = job("damaged", &hatch_only().open);
    let file = saved(&world);
    for path in [json!([]), json!([[0.0, 0.0, 0.0]]), json!([[0.0, 0.0, 0.0], [1e300, 0.0, 0.0]]), json!([[1.0, 1.0, 0.0], [1.0, 1.0, 0.0]])] {
        let mut bad = file.clone();
        profile(&mut bad)["hatches"][0]["paths"][0] = path.clone();
        let world = new_world();
        let why = project::open(&world, &bad.to_string()).expect_err("a damaged boundary").to_string();
        assert!(why.contains("DXF profile 'plate'") && why.contains("invalid DXF import summary"), "{path}: {why}");
        assert!(model::named_entities(&world).is_empty(), "no half-loaded document");
    }
}

/// The cut from before knew no HATCH. With the boundary in the drawing it reads Stale and does
/// not post. The other drawing has the fill in a drawn plate, and its good cut stays.
#[test]
fn a_cut_from_before_reads_stale_and_a_good_one_does_not() {
    let ring = circle("ring", [50.0, 30.0, 8.0]);
    let outline = sides("outer", [0.0, 0.0, 100.0, 60.0], 0.0);
    let mut with = saved(&job("with", &hatch_only().open).0);
    let hatches = profile(&mut with)["hatches"].clone();
    for (tag, dxf, status) in [("old", drawing(&ring), OpStatus::Stale), ("good", drawing(&(outline + &ring)), OpStatus::Ok)] {
        let (world, mut h) = job(tag, &dxf);
        run(&world, &mut h, GenerateOperation::new(&world, "Cut"), "generate");
        let mut file = saved(&world);
        profile(&mut file)["hatches"] = hatches.clone();
        file["version"] = json!(project::SKIPPED_HATCH_PROJECT_VERSION);
        let world = opened(&file);
        assert_eq!(operation::status_of(&world, &model::find_by_name(&world, "Cut").expect("op")), status, "{tag}");
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        assert_eq!(posting::post_setup_unwritten(&world).is_ok(), status == OpStatus::Ok, "{tag}");
    }
}

/// The page shows no Auto side where the operation has none.
#[test]
fn the_chain_rows_show_no_auto_side_in_a_hatch() {
    let job_of = hatch_only();
    for (dxf, side) in [(&job_of.open, None), (&job_of.closed, Some(Side::Inside))] {
        let (world, _) = job("rows", dxf);
        let infos = operation::sketch_chain_infos(&world, &layer("ring"));
        assert_eq!(infos.iter().map(|i| i.auto_side).collect::<Vec<_>>(), [side]);
    }
}
