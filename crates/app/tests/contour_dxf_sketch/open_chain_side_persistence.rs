//! Open side persistence and operation-local cache invalidation (#4717).
//! Gate map: covers app::mcp, app::commands, app::operation::stamp, app::project.
//! Provenance: synthetic DXF fixtures and existing undoable parameter edits.

use super::*;

fn add_other_contour(server: &mut Server) {
    let features = mcp_ok(server, "list_features", json!({ "model": "plate" }));
    let closed = features["chains"]
        .as_array()
        .expect("chains")
        .iter()
        .find(|chain| chain["layer"] == json!("cut"))
        .expect("outer closed chain")["id"]
        .clone();
    mcp_ok(
        server,
        "add_operation",
        json!({ "name": "Other", "kind": "2D Contour", "tool": TOOL,
        "params": &project::params_to_json(&stock_contour_params())["contour"] }),
    );
    mcp_ok(
        server,
        "set_operation_geometry",
        json!({ "operation": "Other",
        "picks": [{ "model": "plate", "id": closed, "side": "outside" }] }),
    );
    mcp_ok(server, "generate", json!({ "name": "Other" }));
}

fn override_rows(world: &World) -> Value {
    let entity = model::find_by_name(world, "Cut").expect("Cut operation");
    let params = model::operation_of(world, &entity)
        .expect("operation")
        .params;
    project::params_to_json(&params)["contour"]["chain_overrides"].clone()
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("operation"))
}

#[test]
fn open_sides_round_trip_and_edit_only_stales_the_changed_operation() {
    let (dir, mut server, chain) = mcp_fixture("open-side-roundtrip-edit", 0.0);
    mcp_ok(
        &mut server,
        "set_operation_geometry",
        json!({ "operation": "Cut",
        "picks": [{ "model": "plate", "id": chain, "side": "left" }] }),
    );
    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
    add_other_contour(&mut server);
    let before = save_mcp_world(&dir, &mut server);
    assert_eq!(override_rows(&before)[0]["side"], json!("left"));
    assert_eq!(status(&before, "Cut"), OpStatus::Ok);
    assert_eq!(status(&before, "Other"), OpStatus::Ok);
    let other = cached_path(&before, "Other").moves;
    let mut rows = override_rows(&before);
    rows[0]["side"] = json!("right");
    mcp_ok(
        &mut server,
        "edit_operation",
        json!({ "name": "Cut", "params": { "chain_overrides": rows } }),
    );
    let changed = save_mcp_world(&dir, &mut server);
    assert_eq!(override_rows(&changed)[0]["side"], json!("right"));
    assert_eq!(
        status(&changed, "Cut"),
        OpStatus::Stale,
        "the changed side invalidates its own cached motion"
    );
    assert_eq!(
        status(&changed, "Other"),
        OpStatus::Ok,
        "side editing must not stale another operation"
    );
    assert_eq!(cached_path(&changed, "Other").moves, other);
    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
    let right = save_mcp_world(&dir, &mut server);
    mcp_ok(
        &mut server,
        "open_project",
        json!({ "path": dir.join("side.camproj").to_string_lossy() }),
    );
    let reopened = save_mcp_world(&dir, &mut server);
    assert_eq!(status(&reopened, "Cut"), OpStatus::Ok);
    assert_eq!(override_rows(&reopened)[0]["side"], json!("right"));
    assert_eq!(
        cached_path(&reopened, "Cut").moves,
        cached_path(&right, "Cut").moves
    );
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn clearing_an_open_side_restores_centerline_without_staling_other_operations() {
    let (dir, mut server, chain) = mcp_fixture("open-side-clear", 0.0);
    mcp_ok(
        &mut server,
        "set_operation_geometry",
        json!({ "operation": "Cut",
        "picks": [{ "model": "plate", "id": chain, "side": "right", "reverse": true }] }),
    );
    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
    add_other_contour(&mut server);
    let before = save_mcp_world(&dir, &mut server);
    let mut rows = override_rows(&before);
    rows[0]["side"] = Value::Null;
    rows[0]["reverse"] = json!(false);
    mcp_ok(
        &mut server,
        "edit_operation",
        json!({ "name": "Cut", "params": { "chain_overrides": rows } }),
    );
    let cleared = save_mcp_world(&dir, &mut server);
    assert_eq!(status(&cleared, "Cut"), OpStatus::Stale);
    assert_eq!(status(&cleared, "Other"), OpStatus::Ok);
    assert!(
        override_rows(&cleared)[0].get("side").is_none(),
        "None keeps the old omitted representation"
    );
    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
    // Regenerating an earlier operation changes the stock history used by Other.
    // Refresh it before measuring invalidation from the next parameter-only edit.
    mcp_ok(&mut server, "generate", json!({ "name": "Other" }));
    let centerline = save_mcp_world(&dir, &mut server);
    let path = cached_path(&centerline, "Cut");
    let feeds: Vec<_> = path
        .moves
        .iter()
        .filter(|motion| motion.kind == MoveKind::Feed)
        .collect();
    assert!(!feeds.is_empty());
    assert!(
        feeds
            .iter()
            .all(|motion| motion.from.y == 10.0 && motion.to.y == 10.0)
    );
    let other = cached_path(&centerline, "Other").moves;
    mcp_ok(
        &mut server,
        "edit_operation",
        json!({ "name": "Cut", "params": { "chain_overrides": [] } }),
    );
    let no_overrides = save_mcp_world(&dir, &mut server);
    let rows = override_rows(&no_overrides);
    assert!(
        rows.is_null() || rows.as_array().is_some_and(Vec::is_empty),
        "empty overrides keep the omitted or empty representation: {rows}"
    );
    assert_eq!(status(&no_overrides, "Other"), OpStatus::Ok);
    assert_eq!(cached_path(&no_overrides, "Other").moves, other);
    mcp_ok(&mut server, "generate", json!({ "name": "Cut" }));
    let regenerated = save_mcp_world(&dir, &mut server);
    assert_eq!(
        cached_path(&regenerated, "Cut").moves,
        path.moves,
        "removing the cleared override must preserve the legacy centerline program"
    );
    std::fs::remove_dir_all(dir).expect("remove fixture");
}
