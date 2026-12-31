//! Open-side kind doors, folded offsets and stock evidence (#4717).
//! Gate map: covers app::commands, app::mcp, app::operation (contour_sketch,
//! contour_sketch_pick, chamfer_sketch), app::stock_sim, app::posting.
//! Provenance: synthetic DXF lines and the existing offset and stock simulators.

use super::*;
use camcraft_app::geo2d::Point2;

#[test]
fn left_and_right_closed_chain_sides_refuse_at_pick_and_generation() {
    for side in ["left", "right"] {
        let (dir, mut server, _) = mcp_fixture(&format!("open-side-closed-{side}"), 0.0);
        let features = mcp_ok(&mut server, "list_features", json!({ "model": "plate" }));
        let chain = features["chains"]
            .as_array()
            .expect("chains")
            .iter()
            .find(|chain| chain["layer"] == json!("cut"))
            .expect("outer closed chain")["id"]
            .clone();
        let (refused, message) = mcp_call(
            &mut server,
            "set_operation_geometry",
            json!({ "operation": "Cut",
            "picks": [{ "model": "plate", "id": chain, "side": side }] }),
        );
        assert!(refused, "a closed chain must not accept {side}: {message}");
        let message = message.as_str().expect("refusal text");
        assert!(
            message.to_lowercase().contains("closed")
                && message.contains("plate")
                && message.to_lowercase().contains(side),
            "{message}"
        );
        let world = save_mcp_world(&dir, &mut server);
        let chain = plate_ids(&world).outer;
        let op = operation_for(
            "plate",
            chain,
            TOOL,
            sided_params("plate", chain, side, false),
        );
        let error = operation::generate(&world, &op, "Wrong closed side")
            .expect_err("generation must enforce chain kind")
            .to_string();
        assert!(
            error.contains(&label(&world, "plate", chain))
                && error.to_lowercase().contains("closed")
                && error.to_lowercase().contains(side),
            "{error}"
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn inside_and_outside_open_chain_sides_still_refuse_at_generation() {
    let (dir, world, _history) = sheet_world("open-side-old-kind-refusal");
    let chain = plate_ids(&world).open_line;
    for side in ["inside", "outside"] {
        let op = operation_for(
            "plate",
            chain,
            TOOL,
            sided_params("plate", chain, side, false),
        );
        let error = operation::generate(&world, &op, "Wrong open side")
            .expect_err("an open chain has no inside or outside")
            .to_string();
        assert!(
            error.contains(&label(&world, "plate", chain))
                && error.contains("open")
                && error.to_lowercase().contains(side),
            "{error}"
        );
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn chamfer_rejects_left_right_overrides_and_keeps_its_open_chain_refusal() {
    for side in ["left", "right"] {
        let (dir, mut server, chain) = mcp_fixture(&format!("open-side-chamfer-{side}"), 0.0);
        mcp_ok(&mut server, "add_tool", json!({ "catalog": "CM-0600-90" }));
        mcp_ok(
            &mut server,
            "add_operation",
            json!({ "name": "Break", "kind": "2D Chamfer", "tool": "CM-0600-90" }),
        );
        let (refused, message) = mcp_call(
            &mut server,
            "set_operation_geometry",
            json!({ "operation": "Break",
            "picks": [{ "model": "plate", "id": chain, "side": side }] }),
        );
        assert!(
            refused,
            "Chamfer must not silently ignore {side}: {message}"
        );
        assert!(
            message
                .as_str()
                .is_some_and(|message| message.contains("Contour")),
            "{message}"
        );
        let world = save_mcp_world(&dir, &mut server);
        let chain = plate_ids(&world).open_line;
        let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
        if let OpParams::Chamfer2D {
            top_z,
            clearance_z,
            width,
            ..
        } = &mut params
        {
            *top_z = Height::fixed(10.0);
            *clearance_z = Height::fixed(20.0);
            *width = 0.5;
        }
        let op = operation_for("plate", chain, "CM-0600-90", params);
        let error = operation::generate(&world, &op, "Open chamfer")
            .expect_err("open sketch chamfers remain unsupported")
            .to_string();
        assert!(
            error.contains(&label(&world, "plate", chain))
                && error.contains("open")
                && error.contains("Chamfer"),
            "{error}"
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}

#[test]
fn a_folded_open_side_offset_refuses_the_chain_by_name() {
    let points = [(0.0, 30.0), (0.0, 0.0), (8.0, 0.0), (8.0, 30.0)];
    let run: Vec<_> = points.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    assert!(
        camcraft_app::machining2d::offset_run_side(&run, 5.0, true)
            .expect("existing offset law")
            .is_none(),
        "the narrow U must lose its inside offset"
    );
    let (dir, world, _history, chain) = edge_world("open-side-fold", &points);
    let op = operation_for(
        "edge",
        chain,
        "EM-1000-4FL",
        sided_params("edge", chain, "left", false),
    );
    let error = operation::generate(&world, &op, "Folded side")
        .expect_err("folded offsets must not produce a partial path")
        .to_string();
    assert!(
        error.contains(&label(&world, "edge", chain))
            && (error.contains("fold") || error.contains("vanish") || error.contains("disconnect")),
        "{error}"
    );
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn stock_preservation_has_an_opposite_side_removal_control() {
    for side in ["left", "right"] {
        let (dir, world, mut history, chain) = edge_world(
            &format!("open-side-stock-{side}"),
            &[(0.0, 0.0), (50.0, 0.0)],
        );
        let mut params = sided_params("edge", chain, side, false);
        if let OpParams::Contour {
            bottom_z, stepdown, ..
        } = &mut params
        {
            *bottom_z = Height::fixed(7.0);
            *stepdown = 3.0;
        }
        run(
            &world,
            &mut history,
            CreateOperation::new(&world, "Cut", "EM-1000-4FL", source("edge", chain), params),
            "side contour",
        );
        run(
            &world,
            &mut history,
            GenerateOperation::new(&world, "Cut"),
            "generate side contour",
        );
        let sim = simulate_document(&world).expect("normal stock simulation");
        assert_eq!(sim.dev.gouge_cells, 0);
        let protected: Vec<_> = sim
            .surface
            .verts
            .iter()
            .filter(|point| point.x > 5.0 && point.x < 45.0 && point.y > -8.5 && point.y < -1.5)
            .collect();
        assert!(
            !protected.is_empty(),
            "the protected-side probe must sample stock"
        );
        if side == "left" {
            assert!(
                protected.iter().all(|point| (point.z - 10.0).abs() < 0.2),
                "opposite stock was cut: {protected:?}"
            );
        } else {
            assert!(
                protected.iter().any(|point| (point.z - 7.0).abs() < 0.2),
                "the same opposite-side cut must remove the protected material"
            );
        }
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        assert!(
            !posting::post_setup_unwritten(&world)
                .expect("normal side-contour post check")
                .program
                .is_empty()
        );
        std::fs::remove_dir_all(dir).expect("remove fixture");
    }
}
