//! Open-chain side choices through the real operation page (#4717).
//! Provenance: synthetic DXF and the existing egui AccessKit command harness.

use super::*;
use camcraft_app::operation::{self, GeoSel};

#[test]
fn open_chain_side_choices_apply_undo_and_generate() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(2400.0, 1200.0))
        .build_ui_state(frame, sketch_shell());
    harness.run_steps(2);
    harness.get_by_label("open (1)").click();
    harness.run_steps(3);

    let choice = harness
        .query_all_by(|node| {
            node.role() == egui::accesskit::Role::ComboBox
                && node.value().as_deref() == Some("Centerline")
        })
        .next()
        .expect("open chain must offer a Centerline/Left/Right choice");
    choice.click();
    harness.run_steps(2);
    harness.get_by_label("Left").click();
    harness.run_steps(2);
    let target = harness.state().state.op_ui.name.clone();
    let edited = harness.state().state.op_ui.params.clone();
    let json = camcraft_app::project::params_to_json(&edited);
    assert_eq!(json["contour"]["chain_overrides"][0]["side"], "left");
    harness
        .query_all_by(|node| {
            node.role() == egui::accesskit::Role::ComboBox
                && node.value().as_deref() == Some("Left")
        })
        .next()
        .expect("Left choice")
        .click();
    harness.run_steps(2);
    harness.get_by_label("Right").click();
    harness.run_steps(2);
    let json = camcraft_app::project::params_to_json(&harness.state().state.op_ui.params);
    assert_eq!(json["contour"]["chain_overrides"][0]["side"], "right");
    harness.get_by_label("Reverse").click();
    harness.run_steps(2);

    let params = harness.state().state.op_ui.params.clone();
    let state = &mut harness.state_mut().state;
    state.pending.push_back(CommandKind::EditOperationParams {
        name: target.clone(),
        params,
    });
    state
        .pending
        .push_back(CommandKind::GenerateOperation(target.clone()));
    state.drain_actions();
    let entity = model::find_by_name(&state.world, &target).expect("operation");
    assert_eq!(
        camcraft_app::operation::status_of(&state.world, &entity),
        camcraft_app::operation::OpStatus::Ok
    );
    state.pending.push_back(CommandKind::Undo);
    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    state.sync_ops_ui();
    let params = model::operation_of(&state.world, &entity)
        .expect("operation")
        .params;
    let json = camcraft_app::project::params_to_json(&params);
    assert!(
        json["contour"].get("chain_overrides").is_none(),
        "undo restores unset side"
    );
}


#[test]
fn open_chain_side_preview_reuses_the_frame_memo_and_tracks_tool_and_side() {
    let mut shell = sketch_shell();
    let state = &mut shell.state;
    let source = SrcRef::Entity("plate".into());
    let chain = camcraft_app::operation::sketch_chain_infos_fresh(&state.world, &source)
        .into_iter().find(|chain| !chain.closed).expect("open chain").chain;
    let mut params = contour_params();
    if let OpParams::Contour { chain_overrides, stock_to_leave, .. } = &mut params {
        *stock_to_leave = 0.125;
        *chain_overrides = vec![camcraft_app::operation::ChainOverride {
            entity: "plate".into(), chain,
            side: Some(camcraft_app::operation::ChainSide::Left), reverse: false,
        }];
        // #9675: beside the open line Auto asks, so the closed chains state their sides.
        let data = camcraft_app::sketch::find(&state.world, "plate").expect("plate").1.data.clone();
        chain_overrides.extend([("cut", operation::ChainSide::Outside), ("holes", operation::ChainSide::Inside)].map(|(layer, side)| {
            operation::ChainOverride { entity: "plate".into(), chain: data.chains().by_layer(layer)[0].id(), side: Some(side), reverse: false }
        }));
    }
    state.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    state.drain_actions();
    let entity = model::find_by_name(&state.world, "Contour1").expect("operation");
    let mut op = model::operation_of(&state.world, &entity).expect("operation");
    let builds = crate::frame_memo::chain_builds();
    let stamps = crate::frame_memo::stamp_reads();
    let scene_chains = |world: &flecs_ecs::prelude::World, op: &camcraft_app::schema::Operation| crate::frame_memo::scene_scope(|| {
        let _ = crate::frame_memo::region_with_id(world, "Contour1", op);
        let chains = crate::frame_memo::chains_of(world, "Contour1", op);
        assert_eq!(crate::frame_memo::chains_of(world, "Contour1", op), chains);
        chains
    });
    let first = scene_chains(&state.world, &op);
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 1,
        "outline, fill and chain lookup share one full stamp per scene");
    assert_eq!(crate::frame_memo::chain_builds() - builds, 1);
    assert_eq!(first.len(), 1);
    assert!(first[0].len() >= 2, "preview needs a real ride");
    assert!(first[0].iter().all(|point| (point.y - 12.125).abs() < 1e-6));
    for _ in 0..4 {
        let same = scene_chains(&state.world, &op);
        assert_eq!(same, first);
    }
    assert_eq!(crate::frame_memo::chain_builds() - builds, 1, "still frames build no offset");
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 5, "one stamp per still scene");

    let tool = camcraft_app::tools::catalog().into_iter()
        .find(|(name, _)| *name == "EM-1000-4FL").expect("large tool").1;
    state.pending.push_back(CommandKind::AddTool { name: "Wide".into(), tool });
    state.drain_actions();
    let narrow = std::mem::replace(&mut op.tool, "Wide".into());
    let wider = crate::frame_memo::scene_scope(|| crate::frame_memo::chains_of(&state.world, "Contour1", &op));
    assert_eq!(crate::frame_memo::chain_builds() - builds, 2, "a changed radius rebuilds once");
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 6, "one stamp for a changed tool");
    assert_eq!(wider.len(), 1);
    assert!(wider[0].len() >= 2, "wider tool preview needs a real ride");
    assert!(wider[0].iter().all(|point| (point.y - 15.125).abs() < 1e-6));
    if let OpParams::Contour { chain_overrides, .. } = &mut op.params {
        chain_overrides[0].side = Some(camcraft_app::operation::ChainSide::Right);
    }
    let other = crate::frame_memo::scene_scope(|| crate::frame_memo::chains_of(&state.world, "Contour1", &op));
    assert_eq!(crate::frame_memo::chain_builds() - builds, 3, "a changed side rebuilds once");
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 7, "one stamp for a changed side");
    // The whole plate is selected. Right would ride 4.875 mm from its Y0
    // edge and needs 5.115 mm, so there is no ride to show.
    assert!(other.is_empty(), "a ride too close to the plate's edge must not show: {other:?}");
    // Without the plate's edge selected, the same tool and side do ride there.
    let whole = std::mem::replace(&mut op.src, SrcRef::Selection(vec![GeoSel {
        entity: "plate".into(), feature: operation::FeatureSel::SketchChain(chain),
    }]));
    let alone = crate::frame_memo::scene_scope(|| crate::frame_memo::chains_of(&state.world, "Contour1", &op));
    assert_eq!(crate::frame_memo::chain_builds() - builds, 4, "a changed selection rebuilds once");
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 8, "one stamp for a changed selection");
    assert_eq!(alone.len(), 1);
    assert!(alone[0].len() >= 2, "the edge-free preview needs a real ride");
    assert!(alone[0].iter().all(|point| (point.y - 4.875).abs() < 1e-6));
    // The narrow tool rides on Right with the whole plate selected.
    op.src = whole;
    op.tool = narrow;
    let other = crate::frame_memo::scene_scope(|| crate::frame_memo::chains_of(&state.world, "Contour1", &op));
    assert_eq!(crate::frame_memo::chain_builds() - builds, 5, "a changed tool and selection rebuild once");
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 9, "one stamp for a changed tool and selection");
    assert_eq!(other.len(), 1);
    assert!(other[0].len() >= 2, "other side preview needs a real ride");
    assert!(other[0].iter().all(|point| (point.y - 7.875).abs() < 1e-6));
}

#[test]
fn open_chain_preview_same_scene_changed_params_do_not_reuse_or_poison_first_ride() {
    let shell = sketch_shell();
    let world = &shell.state.world;
    let entity = model::find_by_name(world, "Contour1").expect("operation");
    let mut first_op = model::operation_of(world, &entity).expect("operation");
    let chain = operation::sketch_chain_infos_fresh(world, &first_op.src)
        .into_iter().find(|chain| !chain.closed).expect("open chain").chain;
    first_op.src = SrcRef::Selection(vec![GeoSel {
        entity: "plate".into(), feature: operation::FeatureSel::SketchChain(chain),
    }]);
    if let OpParams::Contour { chain_overrides, stock_to_leave, .. } = &mut first_op.params {
        *stock_to_leave = 0.0;
        *chain_overrides = vec![operation::ChainOverride {
            entity: "plate".into(), chain, side: Some(operation::ChainSide::Left), reverse: false,
        }];
    }
    let mut changed_op = first_op.clone();
    if let OpParams::Contour { chain_overrides, .. } = &mut changed_op.params {
        chain_overrides[0].side = Some(operation::ChainSide::Right);
    }
    let stamps = crate::frame_memo::stamp_reads();
    let builds = crate::frame_memo::chain_builds();
    let first = crate::frame_memo::scene_scope(|| {
        let _ = crate::frame_memo::region_with_id(world, "Contour1", &first_op);
        let first = crate::frame_memo::chains_of(world, "Contour1", &first_op);
        assert_eq!(first.len(), 1);
        assert!(first[0].len() >= 2, "first side needs a real ride");
        assert!(first[0].iter().all(|point| (point.y - 12.0).abs() < 1e-6));
        let changed = crate::frame_memo::chains_of(world, "Contour1", &changed_op);
        assert_eq!(changed.len(), 1);
        assert!(changed[0].len() >= 2, "changed side needs a real ride");
        assert!(changed[0].iter().all(|point| (point.y - 8.0).abs() < 1e-6),
            "same-name changed parameters must not return the first operation's ride: {changed:?}");
        assert_eq!(crate::frame_memo::chains_of(world, "Contour1", &first_op), first,
            "an uncached changed operation must not poison the kept first ride");
        first
    });
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 1,
        "same-scene mismatch uses the ordinary uncached chain path without another stamp read");
    assert_eq!(crate::frame_memo::chain_builds() - builds, 2);
    let kept = crate::frame_memo::scene_scope(|| crate::frame_memo::chains_of(world, "Contour1", &first_op));
    assert_eq!(kept.len(), 1);
    assert!(kept[0].len() >= 2, "cached side needs a real ride");
    assert_eq!(kept, first);
    assert_eq!(crate::frame_memo::stamp_reads() - stamps, 2);
    assert_eq!(crate::frame_memo::chain_builds() - builds, 2, "the original entry remains cached");
}
