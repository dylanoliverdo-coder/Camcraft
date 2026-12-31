//! #3331: the selected turning points in the real MCP and Fanuc program.
//! Provenance: the document suite's original turning jobs.

use super::*;
use camcraft_app::mcp::Server;
use serde_json::{Value, json};

fn call(s: &mut Server, name: &str, args: Value) -> Value {
    let msg = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    let result = s.handle(&msg).expect("MCP response")["result"].clone();
    assert_ne!(result["isError"], json!(true), "{name}: {result}");
    result
}

fn bushing_project() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/catalog/turning/bushing/bushing.camproj")
}

#[test]
fn mcp_edits_undoes_redoes_and_posts_each_final_turning_pick() {
    let dir = tempfile::tempdir().unwrap();
    for ty in KINDS {
        let (file, name, a, b) = if ty == OpType::BoringTurning {
            // The shipped hollow blank already has clearance for the centred
            // bar. Its bar rides toward the chuck (#8351): the native
            // approach is Z70 to the window's top (Z60 below), the retract
            // Z42 to Z70. Main's walk away from the chuck approaches Z70 to
            // Z42 and retracts Z60 to Z70, and its refusal stands, so the
            // picks lie on both walks.
            (
                bushing_project(),
                "Bore finish",
                pick(66.0, 4.8),
                pick(63.0, 4.8),
            )
        } else {
            let (w, mut h, p, tool) = fixture(ty);
            create(&w, &mut h, p, tool);
            let (a, b) = endpoints(ty, &generate(&w, &mut h));
            let file = dir.path().join("turn.camproj");
            camcraft_app::project::save(&w, &file).unwrap();
            (file, "Op", a, b)
        };
        let mut s = Server::new();
        call(&mut s, "open_project", json!({"path":file}));
        if ty == OpType::BoringTurning {
            // Finish up to the mouth at Z60 so the head clears the blank on withdrawal.
            call(
                &mut s,
                "edit_operation",
                json!({"name":name,"params":{"top_z":{"reference":"fixed","offset":60.0}}}),
            );
        }
        call(&mut s, "generate", json!({}));
        let nc = dir.path().join("turn.nc");
        let post = json!({"output":nc,"post":"Fanuc Lathe"});
        call(&mut s, "post", post.clone());
        let automatic = std::fs::read(&nc).unwrap();
        let pts = json!({"start":[[a.xy.x,0.0,a.z]],"exit":[[b.xy.x,0.0,b.z]]});
        call(
            &mut s,
            "edit_operation",
            json!({"name":name,"params":{"picks":pts}}),
        );
        call(&mut s, "undo", json!({}));
        call(&mut s, "post", post.clone());
        assert_eq!(
            std::fs::read(&nc).unwrap(),
            automatic,
            "{ty:?}: undo restores the program"
        );
        call(&mut s, "redo", json!({}));
        call(&mut s, "generate", json!({}));
        call(&mut s, "post", post);
        let picked = std::fs::read_to_string(&nc).unwrap();
        let (dr, dz) = match ty {
            OpType::Part => (0.0, -1.5),          // GT-0300, blade corner 2
            OpType::BoringTurning => (0.4, -0.4), // BR-1000, nose orientation 3
            _ => (0.0, 0.0),                      // form gauge tip
        };
        let word = |v: f64| format!("{v:.3}").trim_end_matches('0').to_string();
        for (code, point) in [("G00", a), ("G01", b)] {
            let block = format!(
                "{code} X{} Z{}",
                word(2.0 * (point.xy.x + dr)),
                word(point.z.unwrap() + dz)
            );
            assert!(
                picked
                    .lines()
                    .any(|line| line == block || line.starts_with(&format!("{block} "))),
                "{ty:?} lacks {block}: {picked}"
            );
        }
        assert_ne!(
            picked.as_bytes(),
            automatic,
            "{ty:?}: the post uses the picked path"
        );
    }
}

#[test]
fn a_boring_start_at_home_positions_the_turret_before_the_axial_air_feed() {
    let w = camcraft_app::world::new_world();
    let mut h = History::default();
    camcraft_app::project::load(&w, &bushing_project()).unwrap();
    for name in ["Bore finish", "Form groove"] {
        h.execute(&w, GenerateOperation::new(&w, name).unwrap());
    }
    let plain = cache(&w, "Bore finish").unwrap().path;
    let home = plain.moves.first().unwrap().from;
    let start = pick(home.z, rho(home));
    let entity = camcraft_app::model::find_by_name(&w, "Bore finish").unwrap();
    let mut params = camcraft_app::model::operation_of(&w, &entity)
        .unwrap()
        .params;
    params.path_picks_mut().unwrap().start = vec![start];
    h.execute(
        &w,
        EditOperationParams::new(&w, "Bore finish", params).unwrap(),
    );
    for name in ["Bore finish", "Form groove"] {
        h.execute(&w, GenerateOperation::new(&w, name).unwrap());
    }
    let path = cache(&w, "Bore finish").unwrap().path.moves;
    assert_eq!(path[0].kind, MoveKind::Rapid);
    assert!(matches(path[0].to, start));
    assert_eq!(path[1].kind, MoveKind::Feed);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("home.nc");
    camcraft_app::posting::post_setup(&w, &file).unwrap();
    let nc = std::fs::read_to_string(file).unwrap();
    let rapid = nc
        .find("G00 X10.4 Z69.6")
        .expect("position at the compensated pick");
    let feed = nc[rapid..].lines().nth(1).unwrap();
    // #8351: the bar rides toward the chuck, so the axial air feed ends
    // at the window's top, where the automatic approach rapid ended.
    let top = plain.moves[0].to.z - 0.4;
    let top = format!("{top:.3}").trim_end_matches('0').trim_end_matches('.').to_string();
    assert!(feed.starts_with(&format!("G01 X10.4 Z{top} ")), "{feed}");
}
