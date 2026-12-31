//! #5433: Control and wear cutter compensation (G41/G42) on sided open
//! DXF sketch chains, including a narrow 3-sided open U-slot entered on
//! tangent arcs with straight extensions, verified through posting,
//! `.camproj` round-trip, and `camcraft_gcode` expansion under zero and
//! signed wear offsets.
//!
//! Gate map: covers app::operation (contour_sketch, contour_sketch_open,
//! generate), motion::machining2d (contour_chain, contour_comp_open),
//! post::post, app::posting, app::project, gcode::comp.
//! Provenance: synthetic ASCII DXF geometry; RS-274 / ISO 6983 G41/G42.

use super::*;
use camcraft_app::cl::CompSide;
use camcraft_app::geometry::Point3;
use camcraft_app::post::engine;
use camcraft_gcode::{CutterRadii, ParseOptions, parse_with};

fn post_text(stem: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/posts/{stem}.cps"));
    std::fs::read_to_string(path).expect("post script")
}

/// 3-sided open U-slot (8 mm wide: top Y=44, back X=95, bottom Y=36,
/// open mouth at X=131), matching the open-slot benchmark geometry.
fn u_slot_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n\
     0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\n0\n90\n4\n70\n0\n\
     10\n131\n20\n44\n\
     10\n95\n20\n44\n\
     10\n95\n20\n36\n\
     10\n131\n20\n36\n\
     0\nENDSEC\n0\nEOF\n"
}

fn u_slot_world(tag: &str, comp: Compensation) -> (PathBuf, World, ChainId) {
    let dir = tmp_dir(tag);
    let world = new_world();
    let mut history = History::default();
    let shape = StockShape::Box { dx: 160.0, dy: 100.0, dz: 20.0 };
    run(
        &world,
        &mut history,
        SetStock::new(&world, shape, Location::default()),
        "stock",
    );
    let mut tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("6 mm catalog tool");
    tool.diameter = 6.35; // 1/4" end mill (r = 3.175 mm)
    run(&world, &mut history, AddTool::new(&world, "QTR-EM", tool), "tool");
    let dxf = write_dxf(&dir, "slot_open_wall.dxf", u_slot_dxf());
    run(&world, &mut history, ImportDxf::new(&world, None, &dxf, &DxfOptions::default()), "import slot dxf");
    let (_, sk) = sketch::find(&world, "slot_open_wall").expect("sketch");
    let chain = sk.data.chains().all().next().expect("open chain").id();

    let mut params = stock_contour_params();
    if let OpParams::Contour {
        top_z,
        bottom_z,
        stepdown,
        lead,
        links,
        chain_overrides,
        ..
    } = &mut params
    {
        *top_z = Height::fixed(20.0);
        *bottom_z = Height::fixed(16.0);
        *stepdown = 2.0;
        *lead = Lead::Linear { length: 4.0 };
        links.approach.compensation = comp;
        *chain_overrides = vec![ChainOverride {
            entity: "slot_open_wall".into(),
            chain,
            side: Some(ChainSide::Left),
            reverse: false,
        }];
    }
    let picks = vec![GeoSel { entity: "slot_open_wall".into(), feature: FeatureSel::SketchChain(chain) }];
    run(
        &world,
        &mut history,
        CreateOperation::new(&world, "OpenSlot", "QTR-EM", SrcRef::Selection(picks), params),
        "create open slot op",
    );
    run(&world, &mut history, GenerateOperation::new(&world, "OpenSlot"), "generate open slot op");
    (dir, world, chain)
}

fn expand_fanuc(program: &str, d_radius: f64) -> Vec<camcraft_app::cl::Move> {
    let mut opts = ParseOptions {
        cutter_radii: CutterRadii { d_registers: vec![(1, d_radius)], tool_radii: Vec::new() },
        ..Default::default()
    };
    opts.dialect.initial_position = Point3::new(0.0, 0.0, 30.0);
    opts.references = camcraft_gcode::ReferencePositions::zero();
    let parsed = parse_with(program, &opts).expect("open-chain G41 program parses cleanly");
    parsed.sections.into_iter().flat_map(|s| s.toolpath.moves).collect()
}

#[test]
fn open_u_slot_wear_comp_posts_g41_and_shifts_all_three_walls_under_signed_wear() {
    let (dir, world, _) = u_slot_world("u-slot-wear", Compensation::Wear);
    let op_e = model::find_by_name(&world, "OpenSlot").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    assert!(cache.warnings.is_empty(), "zero verify warnings: {:?}", cache.warnings);
    assert_eq!(cache.path.comps.len(), 2, "one wear span per Z level");
    for c in &cache.path.comps {
        assert!(c.wear && c.side == CompSide::Left && (c.radius - 3.175).abs() < 1e-6);
        assert!(c.is_sane(&cache.path.moves));
        assert_eq!(c.programmed.as_slice(), &cache.path.moves[c.first..=c.last]);
    }

    // Post through Haas, Fanuc, and Tormach and confirm clean G41 / G40 + wear note.
    for (stem, engage, cancel) in [
        ("haas", "G1 G41 ", "G1 G40 "),
        ("fanuc", "G41 ", "G01 G40 "),
        ("tormach", "G1 G41 ", "G1 G40 "),
    ] {
        let nc = dir.join(format!("slot_wear_{stem}.nc"));
        let posted = posting::post_script(&world, &nc, &post_text(stem)).expect("post releases wear open slot");
        assert_eq!(posted.program.matches(engage).count(), 2, "{stem}: {}", posted.program);
        assert_eq!(posted.program.matches(cancel).count(), 2, "{stem}: {}", posted.program);
        assert!(posted.program.contains("WEAR COMP"), "{stem}: {}", posted.program);
    }

    // Expand Fanuc NC with D1 = 0.0 (nominal) and D1 = +0.20 mm (positive wear):
    // all three slot walls (Y=44 top, X=95 back, Y=36 bottom) must shift +0.20 mm
    // further into the slot interior (away from every wall).
    let fanuc_nc = std::fs::read_to_string(dir.join("slot_wear_fanuc.nc")).expect("fanuc nc");
    let at_zero = expand_fanuc(&fanuc_nc, 0.0);
    let at_wear = expand_fanuc(&fanuc_nc, 0.20);
    let wall_y_top = |moves: &[camcraft_app::cl::Move]| {
        moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.from.z - 18.0).abs() < 1e-3 && (m.from.x - m.to.x).abs() > 20.0 && m.from.y > 40.0)
            .map(|m| m.from.y)
            .next()
            .expect("top wall pass")
    };
    let wall_y_bot = |moves: &[camcraft_app::cl::Move]| {
        moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.from.z - 18.0).abs() < 1e-3 && (m.from.x - m.to.x).abs() > 20.0 && m.from.y < 40.0)
            .map(|m| m.from.y)
            .next()
            .expect("bottom wall pass")
    };
    let wall_x_back = |moves: &[camcraft_app::cl::Move]| {
        moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.from.z - 18.0).abs() < 1e-3 && (m.from.x - m.to.x).abs() < 1e-3 && m.from.x < 105.0)
            .map(|m| m.from.x)
            .next()
            .expect("back wall pass")
    };
    assert!((wall_y_top(&at_zero) - (44.0 - 3.175)).abs() < 0.005);
    assert!((wall_y_bot(&at_zero) - (36.0 + 3.175)).abs() < 0.005);
    assert!((wall_x_back(&at_zero) - (95.0 + 3.175)).abs() < 0.005);

    assert!((wall_y_top(&at_wear) - (44.0 - 3.375)).abs() < 0.005, "top wall shifted inward by wear");
    assert!((wall_y_bot(&at_wear) - (36.0 + 3.375)).abs() < 0.005, "bottom wall shifted inward by wear");
    assert!((wall_x_back(&at_wear) - (95.0 + 3.375)).abs() < 0.005, "back wall shifted inward by wear");

    // Larger positive wear (+0.40 mm) shifts all three slot walls proportionally.
    let at_wear_2 = expand_fanuc(&fanuc_nc, 0.40);
    assert!((wall_y_top(&at_wear_2) - (44.0 - 3.575)).abs() < 0.005, "top wall shifted inward by 0.40 mm wear");
    assert!((wall_y_bot(&at_wear_2) - (36.0 + 3.575)).abs() < 0.005, "bottom wall shifted inward by 0.40 mm wear");
    assert!((wall_x_back(&at_wear_2) - (95.0 + 3.575)).abs() < 0.005, "back wall shifted inward by 0.40 mm wear");

    // Round-trip through .camproj preserves wear spans verbatim.
    let proj = dir.join("u_slot_wear.camproj");
    project::save(&world, &proj).expect("save");
    let first = std::fs::read_to_string(&proj).expect("read");
    let reloaded = new_world();
    project::load(&reloaded, &proj).expect("reload");
    let proj2 = dir.join("u_slot_wear_2.camproj");
    project::save(&reloaded, &proj2).expect("resave");
    assert_eq!(first, std::fs::read_to_string(&proj2).expect("reread"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_u_slot_control_comp_programs_part_walls_and_expands_back_to_centre_path() {
    let (dir, world, _) = u_slot_world("u-slot-control", Compensation::Control);
    let op_e = model::find_by_name(&world, "OpenSlot").expect("op");
    let cache = model::toolpath_of(&world, &op_e).expect("cache");
    assert!(cache.warnings.is_empty(), "{:?}", cache.warnings);
    assert_eq!(cache.path.comps.len(), 2);
    assert!(cache.path.comps.iter().all(|c| !c.wear && c.side == CompSide::Left));

    let nc = dir.join("slot_control_fanuc.nc");
    let posted = posting::post_script(&world, &nc, &post_text("fanuc")).expect("post control open slot");
    assert_eq!(posted.program.matches("G41 ").count(), 2, "{}", posted.program);
    assert_eq!(posted.program.matches("G01 G40 ").count(), 2, "{}", posted.program);
    assert!(posted.program.contains("X95. Y44.") || posted.program.contains("X95. Y36."), "part corners programmed: {}", posted.program);

    // Expanding Control G41 with full cutter radius D1 = 3.175 mm recovers the exact centre cuts.
    let expanded = expand_fanuc(&posted.program, 3.175);
    let back_x = expanded
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.from.z - 18.0).abs() < 1e-3 && (m.from.x - m.to.x).abs() < 1e-3 && m.from.x < 105.0)
        .map(|m| m.from.x)
        .next()
        .expect("expanded back wall");
    assert!((back_x - (95.0 + 3.175)).abs() < 0.005, "expanded back_x={back_x}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sided_straight_open_sketch_posts_g41_climb_and_g42_conventional_with_perpendicular_leads() {
    for (climb, want_word) in [(true, "G41 "), (false, "G42 ")] {
        let (dir, world, mut history) = sheet_world(&format!("open-perp-comp-{climb}"));
        let chain = plate_ids(&world).open_line;
        let mut params = stock_contour_params();
        if let OpParams::Contour {
            lead,
            climb: c,
            links,
            chain_overrides,
            ..
        } = &mut params
        {
            *lead = Lead::Perpendicular { length: 4.0 };
            *c = climb;
            links.approach.compensation = Compensation::Wear;
            *chain_overrides = vec![ChainOverride {
                entity: "plate".into(),
                chain,
                side: Some(ChainSide::Left),
                reverse: false,
            }];
        }
        let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(chain) }];
        run(&world, &mut history, CreateOperation::new(&world, "Wall", TOOL, SrcRef::Selection(picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "Wall"), "gen");
        let stream = camcraft_app::post::cnc::serialize(&posting::stream_records(&world).expect("records"));
        let out = engine::run(&post_text("fanuc"), &posting::machine_value(&world), &stream).expect("post");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert_eq!(out.program.matches(want_word).count(), 1, "{}", out.program);
        assert_eq!(out.program.matches("G01 G40 ").count(), 1, "{}", out.program);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn open_wall_with_tangent_arc_leads_and_straight_extensions_posts_and_expands_cleanly() {
    for comp in [Compensation::Wear, Compensation::Control] {
        let (dir, world, mut history) = sheet_world(&format!("open-arc-ext-comp-{comp:?}"));
        let chain = plate_ids(&world).open_line;
        let mut params = stock_contour_params();
        if let OpParams::Contour {
            lead,
            links,
            chain_overrides,
            ..
        } = &mut params
        {
            *lead = Lead::Arc { radius: 4.0 };
            links.approach.ext_in = 4.0;
            links.approach.ext_out = 4.0;
            links.approach.compensation = comp;
            *chain_overrides = vec![ChainOverride {
                entity: "plate".into(),
                chain,
                side: Some(ChainSide::Left),
                reverse: false,
            }];
        }
        let picks = vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(chain) }];
        run(&world, &mut history, CreateOperation::new(&world, "ArcWall", TOOL, SrcRef::Selection(picks), params), "create");
        run(&world, &mut history, GenerateOperation::new(&world, "ArcWall"), "gen");
        let op_e = model::find_by_name(&world, "ArcWall").expect("op");
        let cache = model::toolpath_of(&world, &op_e).expect("cache");
        assert!(cache.warnings.is_empty(), "{comp:?}: {:?}", cache.warnings);
        let nc = dir.join(format!("arc_wall_{comp:?}.nc"));
        let posted = posting::post_script(&world, &nc, &post_text("fanuc")).expect("post releases");
        assert_eq!(posted.program.matches("G41 ").count(), 1, "{}", posted.program);
        assert_eq!(posted.program.matches("G01 G40 ").count(), 1, "{}", posted.program);
        let d_reg = if comp == Compensation::Control { 2.0 } else { 0.0 };
        let expanded = expand_fanuc(&posted.program, d_reg);
        let main_y = expanded
            .iter()
            .filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && (m.to.x - m.from.x).abs() > 70.0)
            .map(|m| m.from.y)
            .next()
            .expect("expanded main wall pass");
        assert!((main_y - 12.0).abs() < 0.005, "{comp:?}: expected y=12.0, got {main_y}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
