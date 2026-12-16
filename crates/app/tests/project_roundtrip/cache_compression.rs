//! Pin compact JSON + gzip-compressed toolpath cache round trip (#5574).

use camcraft_app::cl::{Move, MoveKind, Toolpath as ClToolpath};
use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Toolpath;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn setup_world_with_moves(move_count: usize) -> (World, ClToolpath) {
    setup_world_with_path(move_count, |i| Point3::new((i % 100) as f64 * 0.25, (i / 100) as f64 * 0.25, -1.0))
}

/// The world of [`setup_world_with_moves`], its path through `at(i)`.
fn setup_world_with_path(move_count: usize, at: fn(usize) -> Point3) -> (World, ClToolpath) {
    let world = new_world();
    let mut h = History::default();
    let mesh = cube(Point3::ZERO, Point3::new(40.0, 40.0, 10.0));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog");
    h.execute(&world, AddTool::new(&world, "T1", tool).expect("tool"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Pocket1",
            "T1",
            SrcRef::Entity("part".into()),
            OpParams::Contour {
                tilt: None,
                stock_to_leave: 0.0,
                floor_stock: 0.0,
                clearance_z: Height::fixed(10.0),
                retract_z: Height::fixed(8.0),
                top_z: Height::fixed(5.0),
                bottom_z: Height::fixed(0.0),
                stepdown: 2.5,
                feed: 800.0,
                plunge_feed: 200.0,
                climb: true,
                side: Side::Auto,
                lead: Lead::Perpendicular { length: 6.0 },
                tolerance: 0.01,
                tab_count: 0,
                tab_width: 0.0,
                tab_height: 0.0,
                entry: camcraft_app::machining3d::Entry3D::Plunge,
                helix_radius: 1.0,
                blend_turns: false,
                blend_radius: None,
                links: Links::PLANAR,
                chain_overrides: Vec::new(),
                finish: None,
                finish_feed: None,
                picks: Default::default(),
            },
        )
        .expect("op"),
    );

    let mut moves = Vec::with_capacity(move_count);
    let mut prev = Point3::new(0.0, 0.0, 5.0);
    for i in 1..=move_count {
        let next = at(i);
        moves.push(Move::new(
            if i == 1 { MoveKind::Rapid } else { MoveKind::Feed },
            prev,
            next,
            if i == 1 { None } else { Some(600.0) },
        ));
        prev = next;
    }
    let path = ClToolpath::new(moves);
    let op_e = model::find_by_name(&world, "Pocket1").expect("op");
    op_e.entity_view(&world).set(Toolpath::new(path.clone(), vec![]));
    (world, path)
}

#[test]
fn large_cached_toolpath_compresses_and_round_trips() {
    let (world, path) = setup_world_with_moves(6000);

    let saved = project::save_text(&world).expect("save_text");
    let v: serde_json::Value = serde_json::from_str(&saved).expect("valid json");
    let op_json = v["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Pocket1")
        .unwrap();
    assert!(op_json["operation"]["cache"].is_null(), "large cache moved to cache_gz");
    assert!(op_json["operation"]["cache_gz"].is_string(), "cache_gz present");
    assert!(saved.len() < 250_000, "expected compressed size < 250 KB, got {}", saved.len());

    let loaded = new_world();
    project::open(&loaded, &saved).expect("reload");
    let op_back = model::find_by_name(&loaded, "Pocket1").expect("op back");
    let tp_back = model::toolpath_of(&loaded, &op_back).expect("cached toolpath back");
    assert_eq!(tp_back.path.moves.len(), 6000);
    assert_eq!(tp_back.path.moves[0], path.moves[0]);
    assert_eq!(tp_back.path.moves[5999], path.moves[5999]);
}

#[test]
fn threshold_5000_moves_stays_inline_and_legacy_inline_opens() {
    let (world, path) = setup_world_with_moves(5000);
    let saved = project::save_text(&world).expect("save_text");
    let v: serde_json::Value = serde_json::from_str(&saved).expect("valid json");
    let op_json = v["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Pocket1")
        .unwrap();
    assert!(!op_json["operation"]["cache"].is_null(), "5000 moves stays inline");
    assert!(op_json["operation"]["cache_gz"].is_null(), "5000 moves has no cache_gz");

    let loaded = new_world();
    project::open(&loaded, &saved).expect("reload inline");
    let op_back = model::find_by_name(&loaded, "Pocket1").expect("op back");
    let tp_back = model::toolpath_of(&loaded, &op_back).expect("cached toolpath back");
    assert_eq!(tp_back.path.moves.len(), 5000);
    assert_eq!(tp_back.path.moves[0], path.moves[0]);
    assert_eq!(tp_back.path.moves[4999], path.moves[4999]);
}

#[test]
fn corrupt_cache_gz_variants_are_refused() {
    let (world, _) = setup_world_with_moves(6000);
    let saved = project::save_text(&world).expect("save_text");
    let base: serde_json::Value = serde_json::from_str(&saved).expect("valid json");

    let with_op_patch = |patch: &dyn Fn(&mut serde_json::Map<String, serde_json::Value>)| -> String {
        let mut doc = base.clone();
        let op = doc["entities"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|e| e["name"] == "Pocket1")
            .unwrap()["operation"]
            .as_object_mut()
            .unwrap();
        patch(op);
        serde_json::to_string(&doc).unwrap()
    };

    // 1. Bad base64 (invalid character / non-canonical padding).
    let bad_b64 = with_op_patch(&|op| {
        op.insert("cache_gz".into(), serde_json::Value::String("not!valid!b64".into()));
    });
    assert!(project::open(&new_world(), &bad_b64).is_err(), "bad base64 refused");

    let bad_pad = with_op_patch(&|op| {
        op.insert("cache_gz".into(), serde_json::Value::String("AB=C".into()));
    });
    assert!(project::open(&new_world(), &bad_pad).is_err(), "non-canonical padding refused");

    // 2. Truncated / corrupt gzip.
    let bad_gzip = with_op_patch(&|op| {
        op.insert("cache_gz".into(), serde_json::Value::String("AAAA".into()));
    });
    assert!(project::open(&new_world(), &bad_gzip).is_err(), "bad gzip refused");

    // 3. Both `cache` and `cache_gz` set at once.
    let (small_world, _) = setup_world_with_moves(10);
    let small_saved: serde_json::Value =
        serde_json::from_str(&project::save_text(&small_world).unwrap()).unwrap();
    let small_cache = small_saved["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Pocket1")
        .unwrap()["operation"]["cache"]
        .clone();
    let both_set = with_op_patch(&|op| {
        op.insert("cache".into(), small_cache.clone());
    });
    assert!(project::open(&new_world(), &both_set).is_err(), "both cache and cache_gz refused");

    // 4. Oversized (> 64 MiB) decompressed payload is refused.
    use std::io::Write;
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let zeros = vec![0u8; 64 * 1024];
    for _ in 0..1024 {
        enc.write_all(&zeros).unwrap();
    }
    enc.write_all(&[0u8]).unwrap();
    let gz = enc.finish().unwrap();
    let b64 = to_b64(&gz);
    let bomb = with_op_patch(&|op| {
        op.insert("cache_gz".into(), serde_json::Value::String(b64.clone()));
    });
    let err = project::open(&new_world(), &bomb).unwrap_err().to_string();
    assert!(err.contains("limit"), "oversized cache_gz must fail with size limit error: {err}");
}

/// Save, then open: the reopened cache must be the saved one (#7085).
fn assert_reopens(world: &World, path: &ClToolpath) -> serde_json::Value {
    let saved = project::save_text(world).expect("save_text");
    let loaded = new_world();
    if let Err(e) = project::open(&loaded, &saved) {
        panic!("a project that saved must open: {e}");
    }
    let op_back = model::find_by_name(&loaded, "Pocket1").expect("op back");
    let tp_back = model::toolpath_of(&loaded, &op_back).expect("cached toolpath back");
    assert!(tp_back.path.moves == path.moves, "every move comes back");
    let v: serde_json::Value = serde_json::from_str(&saved).expect("valid json");
    let op = v["entities"].as_array().unwrap().iter().find(|e| e["name"] == "Pocket1").unwrap();
    op["operation"].clone()
}

/// A long 3D finish of a wavy surface: about 560k moves at full float
/// precision, so its cache JSON is above 64 MiB but compresses only a few
/// times, as a generated path does.
fn wavy(i: usize) -> Point3 {
    let x = (i % 2000) as f64 * 0.150_7 + (i as f64 * 0.37).sin() * 1e-3;
    let y = (i / 2000) as f64 * 0.083_3;
    Point3::new(x, y, 10.0 + 2.0 * (x * 0.314_159).sin() * (y * 0.418_879).cos())
}

#[test]
fn cache_over_64_mib_that_saves_also_opens() {
    let (world, path) = setup_world_with_path(560_000, wavy);
    let op = assert_reopens(&world, &path);
    assert!(op["cache_gz"].is_string(), "a cache that compresses well stays in cache_gz");
}

#[test]
fn cache_over_64_mib_that_compresses_past_the_open_limit_saves_inline() {
    // One short move back and forth: the gzip stream is far smaller than
    // any real path, so `open` would read it as a bomb. Save keeps it inline.
    let (world, path) = setup_world_with_path(1_000_000, |i| Point3::new((i % 2) as f64, 0.0, -1.0));
    let op = assert_reopens(&world, &path);
    assert!(op["cache_gz"].is_null() && op["cache"].is_object(), "a bomb-like cache is written inline");
}

fn to_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let (b0, b1, b2) = (chunk[0] as usize, *chunk.get(1).unwrap_or(&0) as usize, *chunk.get(2).unwrap_or(&0) as usize);
        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 { TABLE[((b1 & 0x0f) << 2) | (b2 >> 6)] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[b2 & 0x3f] as char } else { '=' });
    }
    out
}

/// Above 64 MiB, `open` reads a `cache_gz` payload up to exactly 64 times
/// its gzip size, and not one byte more (#7085).
#[test]
fn cache_gz_above_64_mib_opens_at_64_times_its_size_and_not_one_byte_more() {
    use std::io::Write;
    let (world, _) = setup_world_with_moves(5000);
    let saved: serde_json::Value = serde_json::from_str(&project::save_text(&world).unwrap()).unwrap();
    let pocket = |doc: &mut serde_json::Value| -> serde_json::Map<String, serde_json::Value> {
        let ops = doc["entities"].as_array_mut().unwrap();
        ops.iter_mut().find(|e| e["name"] == "Pocket1").unwrap()["operation"].as_object_mut().unwrap().clone()
    };
    let cache = serde_json::to_vec(&pocket(&mut saved.clone())["cache"]).unwrap();
    let gz_len = 3 << 19; // 1.5 MiB of gzip: 64 times it is 96 MiB
    let open_with = |json_len: usize| {
        let mut raw = cache.clone();
        raw.resize(json_len, b' ');
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(&raw).unwrap();
        let mut gz = enc.finish().unwrap();
        assert!(gz.len() <= gz_len);
        gz.resize(gz_len, 0); // the decoder reads one gzip member and ignores the rest
        let mut doc = saved.clone();
        let mut op = pocket(&mut doc);
        op.remove("cache");
        op.insert("cache_gz".into(), to_b64(&gz).into());
        let e = doc["entities"].as_array_mut().unwrap().iter_mut().find(|e| e["name"] == "Pocket1").unwrap();
        e["operation"] = op.into();
        project::open(&new_world(), &serde_json::to_string(&doc).unwrap())
    };
    open_with(64 * gz_len).expect("exactly 64 times its gzip size opens");
    let err = open_with(64 * gz_len + 1).unwrap_err().to_string();
    assert!(err.contains("decompressed size limit"), "{err}");
}
