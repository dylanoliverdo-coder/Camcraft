//! Existing open contour motion controls remain active with a side (#4717).
//! Gate map: covers app::operation (contour_sketch, contour_sketch_pick,
//! material_region), app::commands.
//! Provenance: synthetic straight DXF runs and the existing open-contour kernel.

use super::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::path_picks::PathPick;

#[test]
fn sided_leads_depths_and_entry_link_fallbacks_use_the_existing_open_kernel() {
    for side in ["left", "right"] {
        for climb in [false, true] {
            let (dir, world, _history) = sheet_world(&format!("open-side-links-{side}-{climb}"));
            let chain = plate_ids(&world).open_line;
            let mut params = sided_params("plate", chain, side, false);
            if let OpParams::Contour {
                lead,
                bottom_z,
                stepdown,
                climb: c,
                entry,
                links,
                ..
            } = &mut params
            {
                *lead = Lead::Perpendicular { length: 3.0 };
                *bottom_z = Height::fixed(6.0);
                *stepdown = 2.0;
                *c = climb;
                *entry = Entry3D::Helix;
                links.level = camcraft_app::links::Link::KeepDown;
            }
            let op = operation_for("plate", chain, TOOL, params);
            let (path, warnings) = operation::generate(&world, &op, "Sided links")
                .expect("existing open kernel controls");
            assert!(
                !warnings.iter().any(|warning| warning.blocks_post()),
                "{warnings:?}"
            );
            let y = if side == "left" { 12.0 } else { 8.0 };
            for z in [8.0, 6.0] {
                assert!(
                    path.moves.iter().any(|motion| motion.kind == MoveKind::Feed
                        && (motion.from.z - z).abs() < 1e-6
                        && (motion.to.z - z).abs() < 1e-6
                        && (motion.from.y - y).abs() < 1e-6
                        && (motion.to.y - y).abs() < 1e-6
                        && (motion.to.x - motion.from.x).abs() > 70.0),
                    "the main ride at Z{z} is missing"
                );
                assert!(
                    path.moves.iter().any(|motion| motion.kind == MoveKind::Feed
                        && (motion.to.z - z).abs() < 1e-6
                        && (motion.from.y - motion.to.y).abs() > 2.9),
                    "the perpendicular lead at Z{z} is missing"
                );
            }
            assert!(
                path.notes
                    .iter()
                    .any(|note| note.contains("helix") && note.contains("run start")),
                "{:?}",
                path.notes
            );
            assert!(
                path.notes
                    .iter()
                    .any(|note| note.contains("keep-down") && note.contains("retract")),
                "{:?}",
                path.notes
            );
            std::fs::remove_dir_all(dir).expect("remove fixture");
        }
    }
}

#[test]
fn sided_tabs_and_control_compensation_refuse_the_named_open_chain() {
    for feature in ["tabs", "control", "wear"] {
        let (dir, world, _history) = sheet_world(&format!("open-side-refuse-{feature}"));
        let chain = plate_ids(&world).open_line;
        let mut params = sided_params("plate", chain, "left", false);
        if let OpParams::Contour {
            tab_count,
            tab_width,
            tab_height,
            links,
            ..
        } = &mut params
        {
            if feature == "tabs" {
                *tab_count = 2;
                *tab_width = 4.0;
                *tab_height = 1.0;
            } else {
                links.approach.compensation = if feature == "control" {
                    Compensation::Control
                } else {
                    Compensation::Wear
                };
            }
        }
        let op = operation_for("plate", chain, TOOL, params);
        let message = operation::generate(&world, &op, "Unsupported sided setting")
            .expect_err("unsupported open settings must not disappear")
            .to_string();
        assert!(
            message.contains(&label(&world, "plate", chain)),
            "{message}"
        );
        assert!(
            message.to_lowercase().contains(if feature == "tabs" {
                "tab"
            } else {
                "compensation"
            }),
            "{message}"
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn sided_source_start_and_exit_picks_refuse_the_named_open_chain() {
    for role in ["start", "exit"] {
        let (dir, world, _history) = sheet_world(&format!("open-side-{role}-pick"));
        let chain = plate_ids(&world).open_line;
        let mut params = sided_params("plate", chain, "left", false);
        if let OpParams::Contour { picks, .. } = &mut params {
            let point = PathPick::xy(Point2::new(
                if role == "start" { 20.0 } else { 100.0 },
                10.0,
            ));
            if role == "start" {
                picks.start = vec![point];
            } else {
                picks.exit = vec![point];
            }
        }
        let op = operation_for("plate", chain, TOOL, params);
        let message = operation::generate(&world, &op, "Unproved source pick")
            .expect_err("sided source picks need a proved mapping")
            .to_string();
        assert!(
            message.contains(&label(&world, "plate", chain)) && message.contains(role),
            "{message}"
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn sided_preview_and_generation_show_the_same_offset() {
    let (dir, world, mut history) = sheet_world("open-side-preview");
    let chain = plate_ids(&world).open_line;
    let larger = catalog()
        .into_iter()
        .find(|(name, _)| *name == "EM-1000-4FL")
        .expect("larger catalog end mill")
        .1;
    run(
        &world,
        &mut history,
        AddTool::new(&world, "Larger", larger),
        "larger tool",
    );
    for side in ["left", "right"] {
        for reverse in [false, true] {
            let mut params = sided_params("plate", chain, side, reverse);
            if let OpParams::Contour { stock_to_leave, .. } = &mut params {
                *stock_to_leave = 0.5;
            }
            let op = operation_for("plate", chain, TOOL, params);
            let preview = operation::chains_of(&world, &op);
            assert_eq!(preview.len(), 1);
            let y = 10.0
                + if (side == "left") ^ reverse {
                    2.5
                } else {
                    -2.5
                };
            assert!(
                preview[0].iter().all(|point| (point.y - y).abs() < 1e-6),
                "{preview:?}"
            );
            let (path, _) =
                operation::generate(&world, &op, "Preview side").expect("generate previewed side");
            assert!(
                path.moves
                    .iter()
                    .filter(|motion| motion.kind == MoveKind::Feed)
                    .all(
                        |motion| (motion.from.y - y).abs() < 1e-6 && (motion.to.y - y).abs() < 1e-6
                    )
            );
            let mut larger_op = op.clone();
            larger_op.tool = "Larger".into();
            let larger_y = 10.0
                + if (side == "left") ^ reverse {
                    5.5
                } else {
                    -5.5
                };
            let larger_preview = operation::chains_of(&world, &larger_op);
            assert_eq!(larger_preview.len(), 1);
            assert!(
                larger_preview[0]
                    .iter()
                    .all(|point| (point.y - larger_y).abs() < 1e-6),
                "the preview must read the selected tool's diameter: {larger_preview:?}"
            );
            let (larger_path, _) = operation::generate(&world, &larger_op, "Larger preview side")
                .expect("generate the larger tool's previewed side");
            assert!(
                larger_path
                    .moves
                    .iter()
                    .filter(|motion| motion.kind == MoveKind::Feed)
                    .all(|motion| (motion.from.y - larger_y).abs() < 1e-6
                        && (motion.to.y - larger_y).abs() < 1e-6)
            );
        }
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn sided_open_contours_keep_the_non_center_cutting_plunge_refusal() {
    let (dir, world, mut history) = sheet_world("open-side-plunge-law");
    let chain = plate_ids(&world).open_line;
    let mut tool = catalog()
        .into_iter()
        .find(|(name, _)| *name == TOOL)
        .expect("tool")
        .1;
    tool.center_cutting = false;
    run(
        &world,
        &mut history,
        AddTool::new(&world, "NonCenter", tool),
        "non-center-cutting tool",
    );
    let op = operation_for(
        "plate",
        chain,
        "NonCenter",
        sided_params("plate", chain, "left", false),
    );
    let message = operation::generate(&world, &op, "Unproved plunge")
        .expect_err("offset sides do not prove air for a plunge")
        .to_string();
    assert!(
        message.contains(&label(&world, "plate", chain))
            && message.to_lowercase().contains("plunge"),
        "{message}"
    );
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn explicit_open_sides_override_global_closed_material_side() {
    let (dir, world, _history) = sheet_world("open-side-global-material-side");
    let chain = plate_ids(&world).open_line;
    for side in ["left", "right"] {
        for global in [Side::Inside, Side::Outside] {
            let mut params = sided_params("plate", chain, side, false);
            if let OpParams::Contour {
                side: operation_side,
                ..
            } = &mut params
            {
                *operation_side = global;
            }
            let op = operation_for("plate", chain, TOOL, params);
            let (path, warnings) = operation::generate(&world, &op, "Explicit open side")
                .expect("the per-chain open side overrides the closed material side");
            assert!(
                !warnings.iter().any(|warning| warning.blocks_post()),
                "{warnings:?}"
            );
            let y = if side == "left" { 12.0 } else { 8.0 };
            let feeds: Vec<_> = path
                .moves
                .iter()
                .filter(|motion| motion.kind == MoveKind::Feed)
                .collect();
            assert!(!feeds.is_empty());
            assert!(
                feeds.iter().all(
                    |motion| (motion.from.y - y).abs() < 1e-6 && (motion.to.y - y).abs() < 1e-6
                ),
                "{side}: {feeds:?}"
            );
        }
    }
    let mut params = stock_contour_params();
    if let OpParams::Contour { side, .. } = &mut params {
        *side = Side::Outside;
    }
    let op = operation_for("plate", chain, TOOL, params);
    let message = operation::generate(&world, &op, "Unset open side")
        .expect_err("an unset open side cannot interpret Outside")
        .to_string();
    assert!(
        message.contains(&label(&world, "plate", chain)),
        "{message}"
    );
    let lower = message.to_lowercase();
    assert!(
        lower.contains("open") && lower.contains("outside"),
        "{message}"
    );
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
