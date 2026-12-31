//! Dormant override rows and undoable pick reconciliation (#4717).
//! Gate map: app::commands, app::operation (job, contour_sketch), app::project.
//! Provenance: synthetic plate profiles and existing project DTO mutation.

use super::*;
use camcraft_app::commands::{EditOperationLinks, SetOperationGeometry};
use super::review_direction::{entity_lines, four_mm_tool, replace_drawing};

fn op(world: &World) -> camcraft_app::schema::Operation {
    model::operation_of(world, &model::find_by_name(world, "Cut").expect("Cut")).expect("operation")
}

fn rows(params: &OpParams) -> &[ChainOverride] {
    match params { OpParams::Contour { chain_overrides, .. } => chain_overrides, _ => panic!("contour") }
}

fn install_rows(world: &World, values: Vec<ChainOverride>) {
    let entity = model::find_by_name(world, "Cut").expect("Cut");
    let mut loaded = op(world);
    if let OpParams::Contour { chain_overrides, .. } = &mut loaded.params { *chain_overrides = values; }
    entity.entity_view(world).set(loaded);
}

fn row(chain: ChainId, side: Option<ChainSide>, reverse: bool) -> ChainOverride {
    ChainOverride { entity: "plate".into(), chain, side, reverse }
}

#[test]
fn gui_repick_a_and_b_to_b_drops_only_unpicked_sided_rows_and_undo_restores_them() {
    let (dir, world, mut history) = sheet_world("review-gui-repick");
    let ids = plate_ids(&world);
    let mut params = sided_params("plate", ids.open_line, "left", false);
    if let OpParams::Contour { chain_overrides, .. } = &mut params {
        chain_overrides.push(row(ids.big_circle, Some(ChainSide::Inside), true));
    }
    let a = GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.open_line) };
    let b = GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) };
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
        SrcRef::Selection(vec![a.clone(), b.clone()]), params), "create two picks");
    let before = op(&world);
    run(&world, &mut history, SetOperationGeometry::new(&world, "Cut", vec![b.clone()]), "GUI re-pick B");
    let after = op(&world);
    assert_eq!(after.src, SrcRef::Selection(vec![b]));
    assert_eq!(rows(&after.params), &[row(ids.big_circle, Some(ChainSide::Inside), true)]);
    assert!(history.undo(&world));
    assert_eq!(op(&world), before, "one undo restores both picks and rows");
    assert!(history.redo(&world));
    assert_eq!(op(&world), after);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn retarget_to_non_dxf_drops_dormant_sides_in_the_same_undoable_command() {
    let (dir, world, mut history) = sheet_world("review-retarget-stock");
    let ids = plate_ids(&world);
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
        source("plate", ids.open_line), sided_params("plate", ids.open_line, "right", false)), "create");
    let before = op(&world);
    run(&world, &mut history, EditOperationLinks::new(&world, "Cut", None, Some(SrcRef::Stock)), "retarget to stock");
    assert_eq!(op(&world).src, SrcRef::Stock);
    assert!(rows(&op(&world).params).is_empty());
    let (path, _) = operation::generate(&world, &op(&world), "Retargeted stock").expect("normal stock contour");
    assert!(!path.moves.is_empty());
    assert!(history.undo(&world));
    assert_eq!(op(&world), before);
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn legacy_inside_and_reverse_leftovers_survive_load_edit_repick_and_generation_without_effect() {
    let (dir, world, mut history) = sheet_world("review-legacy-dormant");
    let ids = plate_ids(&world);
    // #9675: the drawing has an open line, so the side of the cut circle is stated.
    let stated = row(ids.small_circle, Some(ChainSide::Inside), false);
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, .. } = &mut params { chain_overrides.push(stated.clone()); }
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
        source("plate", ids.small_circle), params), "legacy contour");
    let baseline = operation::generate(&world, &op(&world), "baseline").expect("baseline motion").0.moves;
    assert!(!baseline.is_empty());
    install_rows(&world, vec![stated, row(ids.big_circle, Some(ChainSide::Inside), false), row(ids.open_line, None, true)]);
    let file = dir.join("legacy-rows.camproj");
    project::save(&world, &file).expect("save base-format rows");
    let fresh = new_world();
    project::load(&fresh, &file).expect("open base-format project");
    assert_eq!(operation::generate(&fresh, &op(&fresh), "legacy rows").expect("dormant legacy rows have no effect").0.moves, baseline);
    let mut h = History::default();
    let mut edited = op(&fresh).params;
    if let OpParams::Contour { tolerance, .. } = &mut edited { *tolerance *= 0.5; }
    run(&fresh, &mut h, EditOperationParams::new(&fresh, "Cut", edited), "unrelated parameter edit");
    run(&fresh, &mut h, SetOperationGeometry::new(&fresh, "Cut", vec![GeoSel {
        entity: "plate".into(), feature: FeatureSel::SketchChain(ids.outer),
    }]), "legacy row must not block GUI re-pick");
    run(&fresh, &mut h, EditOperationLinks::new(&fresh, "Cut", None, Some(SrcRef::Stock)), "legacy row must not block retarget");
    let (path, _) = operation::generate(&fresh, &op(&fresh), "legacy stock retarget").expect("legacy leftovers remain dormant");
    assert!(!path.moves.is_empty());
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn unchanged_loaded_sided_rows_do_not_block_unrelated_parameter_edits_but_new_rows_are_checked() {
    let (dir, world, mut history) = sheet_world("review-row-edit-policy");
    let ids = plate_ids(&world);
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
        source("plate", ids.big_circle), stock_contour_params()), "create");
    install_rows(&world, vec![row(ids.open_line, Some(ChainSide::Left), false)]);
    let mut edited = op(&world).params;
    if let OpParams::Contour { tolerance, .. } = &mut edited { *tolerance *= 0.5; }
    run(&world, &mut history, EditOperationParams::new(&world, "Cut", edited), "unchanged stale row must not block another field");
    let mut changed = op(&world).params;
    if let OpParams::Contour { chain_overrides, .. } = &mut changed { chain_overrides[0].side = Some(ChainSide::Right); }
    let error = EditOperationParams::new(&world, "Cut", changed).err().expect("changed unpicked side row must refuse").to_string();
    assert!(error.contains(&label(&world, "plate", ids.open_line)), "{error}");
    assert!(error.contains("not in this operation's selected chains") && error.contains("re-pick"), "{error}");
    let error = SetOperationGeometry::with_chain_overrides(&world, "Cut",
        vec![GeoSel { entity: "plate".into(), feature: FeatureSel::SketchChain(ids.big_circle) }],
        vec![row(ids.open_line, Some(ChainSide::Left), false)])
        .err().expect("explicit MCP row set must be checked in full").to_string();
    assert!(error.contains(&label(&world, "plate", ids.open_line)), "{error}");
    assert!(error.contains("not in this operation's selected chains") && error.contains("re-pick"), "{error}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn layer_and_whole_profile_replacement_refuse_unpicked_sided_row_by_name() {
    for whole in [false, true] {
      let mut refusals = Vec::new();
      for old_row in [0, 1] {
        let (dir, world, mut history, _) = edge_world(&format!("review-layer-replace-{whole}-{old_row}"), &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &entity_lines(&[
            ((0.0, 0.0), (40.0, 0.0)), ((0.0, 20.0), (40.0, 20.0)),
        ]));
        let (_, profile) = sketch::find(&world, "edge").expect("profile");
        let mut old_chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
        old_chains.sort_by_key(|chain| chain.to_string());
        assert_eq!(old_chains.len(), 2);
        assert_ne!(old_chains[0], old_chains[1]);
        let chain = old_chains[old_row];
        let src = if whole { SrcRef::Entity("edge".into()) } else {
            SrcRef::Selection(vec![GeoSel { entity: "edge".into(), feature: FeatureSel::SketchLayer("edge".into()) }])
        };
        run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
            src, sided_params("edge", chain, "left", false)), "create layer source");
        replace_drawing(&world, &entity_lines(&[
            ((0.0, 1.0), (40.0, 1.0)), ((0.0, 21.0), (40.0, 21.0)),
        ]));
        let (_, replacement) = sketch::find(&world, "edge").expect("replacement");
        assert!(replacement.data.chains().find(chain).is_none(), "the diagnostic must identify a genuinely missing stored ID");
        let error = GenerateOperation::new(&world, "Cut").err().expect("replaced sided row must never silently become centerline").to_string();
        assert!(error.contains("edge") && error.contains(&chain.to_string())
            && error.to_lowercase().contains("re-pick"), "a vanished friendly label cannot replace stored identity: {error}");
        refusals.push(error);
        assert!(model::toolpath_of(&world, &model::find_by_name(&world, "Cut").expect("op")).is_none());
        std::fs::remove_dir_all(dir).expect("remove fixture");
      }
      assert_ne!(refusals[0], refusals[1], "two missing rows from one profile must have distinguishable diagnostics");
    }
}

#[test]
fn loaded_left_on_a_solid_ring_refuses_by_chain_name_instead_of_ordinary_contour() {
    use camcraft_app::commands::{ClearToolpath, ImportModel};
    use camcraft_app::geometry::{cylinder, feature};
    let (dir, world, mut history) = sheet_world("review-loaded-solid-side");
    history.execute(&world, ImportModel::from_mesh("body", cylinder(40.0, 10.0, 64)));
    let body = model::find_by_name(&world, "body").expect("body");
    let features = model::features_of(&world, &body).expect("features");
    let ring = feature::chains(&features).into_iter().find(|chain| chain.closed
        && feature::chain_points(&features, chain).iter().all(|point| (point[2] - 10.0).abs() < 1e-6))
        .expect("closed top solid ring").id;
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
        SrcRef::Selection(vec![GeoSel { entity: "body".into(), feature: FeatureSel::Chain(ring) }]), stock_contour_params()), "ordinary solid ring control");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "ordinary ring generates");
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    assert!(!posting::post_setup_unwritten(&world).expect("ordinary ring posts").program.is_empty());
    let chain = plate_ids(&world).open_line;
    install_rows(&world, vec![row(chain, Some(ChainSide::Left), false)]);
    // Model the loaded DTO rather than the command door, including no cached path.
    run(&world, &mut history, ClearToolpath::new(&world, "Cut"), "clear loaded cache");
    let file = dir.join("loaded-solid-row.camproj");
    project::save(&world, &file).expect("save loaded combination");
    let fresh = new_world();
    project::load(&fresh, &file).expect("load new side DTO");
    let error = GenerateOperation::new(&fresh, "Cut").err().expect("a sided instruction cannot disappear in solid dispatch").to_string();
    assert!(error.contains(&label(&fresh, "plate", chain)) && error.to_lowercase().contains("re-pick"), "{error}");
    let refusal = posting::post_setup_unwritten(&fresh).expect_err("no postable ordinary fallback");
    assert!(refusal.contains("Cut: no toolpath yet - generate it first"), "{refusal}");
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn partial_source_read_preserves_all_sided_rows_and_reports_the_unreadable_pick() {
    for reverse_order in [false, true] {
      for fault_first in [false, true] {
        let (dir, world, mut history, _) = edge_world(&format!("review-partial-source-{reverse_order}-{fault_first}"),
            &[(0.0, 0.0), (40.0, 0.0)]);
        four_mm_tool(&world, &mut history);
        replace_drawing(&world, &entity_lines(&[
            ((0.0, 0.0), (40.0, 0.0)), ((0.0, 20.0), (40.0, 20.0)),
        ]));
        let (_, profile) = sketch::find(&world, "edge").expect("profile");
        let mut chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
        chains.sort_by_key(|chain| chain.to_string());
        assert_eq!(chains.len(), 2);
        if reverse_order { chains.reverse(); }
        let mut params = sided_params("edge", chains[0], "left", false);
        if let OpParams::Contour { chain_overrides, .. } = &mut params {
            chain_overrides.push(ChainOverride { entity: "edge".into(), chain: chains[1],
                side: Some(ChainSide::Right), reverse: false });
        }
        let pick = |chain| GeoSel { entity: "edge".into(), feature: FeatureSel::SketchChain(chain) };
        run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL,
            SrcRef::Selection(vec![pick(chains[0]), pick(chains[1])]), params), "valid sided source");
        run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "nonempty valid sided control");
        assert!(!cached_path(&world, "Cut").moves.is_empty());
        let before = op(&world);
        let missing = GeoSel { entity: "edge".into(), feature: FeatureSel::SketchLayer("missing-layer".into()) };
        let mut loaded = before.clone();
        if let OpParams::Contour { chain_overrides, .. } = &mut loaded.params {
            chain_overrides.push(ChainOverride { entity: "retired-profile".into(), chain: chains[0],
                side: Some(ChainSide::Inside), reverse: true });
        }
        let bad_picks = if fault_first { vec![missing.clone(), pick(chains[0]), pick(chains[1])] }
            else { vec![pick(chains[0]), missing.clone(), pick(chains[1])] };
        loaded.src = SrcRef::Selection(bad_picks.clone());
        let entity = model::find_by_name(&world, "Cut").expect("Cut");
        entity.entity_view(&world).set(loaded);
        let saved_rows = rows(&op(&world).params).to_vec();
        let mut edited = op(&world).params;
        if let OpParams::Contour { tolerance, .. } = &mut edited { *tolerance *= 0.5; }
        run(&world, &mut history, EditOperationParams::new(&world, "Cut", edited), "unrelated edit preserves rows on partial source");
        assert_eq!(rows(&op(&world).params), saved_rows);
        let sided_operation = op(&world);
        let mut baseline = sided_operation.clone();
        if let OpParams::Contour { chain_overrides, .. } = &mut baseline.params { chain_overrides.clear(); }
        let baseline_error = operation::generate(&world, &baseline, "Unreadable source without rows")
            .expect_err("baseline unreadable pick must refuse").to_string();
        assert!(baseline_error.contains("missing-layer") && baseline_error.contains("edge")
            && baseline_error.contains("no longer in DXF profile"), "{baseline_error}");
        let mut legacy = sided_operation.clone();
        if let OpParams::Contour { chain_overrides, .. } = &mut legacy.params {
            *chain_overrides = vec![
                ChainOverride { entity: "retired-profile".into(), chain: chains[1], side: None, reverse: true },
                ChainOverride { entity: "retired-profile".into(), chain: chains[0],
                    side: Some(ChainSide::Inside), reverse: false },
            ];
        }
        let error = operation::generate(&world, &legacy, "Legacy rows with unreadable source")
            .expect_err("legacy rows must defer to the base source-read failure").to_string();
        assert_eq!(error, baseline_error, "dormant base-format rows must preserve the exact source refusal");
        entity.entity_view(&world).set(legacy);
        let legacy_rows = rows(&op(&world).params).to_vec();
        let mut legacy_edit = op(&world).params;
        if let OpParams::Contour { tolerance, .. } = &mut legacy_edit { *tolerance *= 0.5; }
        run(&world, &mut history, EditOperationParams::new(&world, "Cut", legacy_edit),
            "unrelated edit accepts dormant base-format rows beside failed source");
        assert_eq!(rows(&op(&world).params), legacy_rows);
        entity.entity_view(&world).set(sided_operation);
        let error = EditOperationLinks::new(&world, "Cut", None, Some(op(&world).src))
            .err().expect("retarget must not treat a partial source read as a complete selection").to_string();
        assert!(error.contains("missing-layer") && error.contains("edge")
            && error.contains("no longer in DXF profile"), "{error}");
        assert!(!error.contains("not in this operation's selected chains"), "{error}");
        assert_eq!(rows(&op(&world).params), saved_rows,
            "a failed source retarget must preserve rows on either side of the unreadable item");
        // An invalid GUI re-pick must neither execute nor silently reconcile the
        // partially enumerated set. The valid row appears on both sides of failure.
        let attempted = SetOperationGeometry::new(&world, "Cut", bad_picks);
        let error = attempted.err().expect("unreadable re-pick must refuse").to_string();
        assert!(error.contains("missing-layer") && error.contains("edge")
            && error.contains("not in DXF profile"), "{error}");
        assert_eq!(rows(&op(&world).params), saved_rows);
        let error = GenerateOperation::new(&world, "Cut").err()
            .expect("generation must report the actual failed source read").to_string();
        assert!(error.contains("missing-layer") && error.contains("edge")
            && error.contains("no longer in DXF profile"), "{error}");
        assert!(!error.contains("not in this operation's selected chains"),
            "a partial read must not masquerade as an unselected sided instruction: {error}");
        assert_eq!(rows(&op(&world).params), saved_rows);
        std::fs::remove_dir_all(dir).expect("remove fixture");
      }
    }
}
