//! The links choices off the generators (M11.2): the project file writes
//! the `links` key only when the choice differs from the kind's earlier
//! shape and round-trips it byte for byte; the stamp tells the choices
//! apart; nonsense links are refused at the door. The last test reads the
//! posted program of a 3D Pocket with a Ramp level transition (#9382).

use super::*;

fn roundtrip(params: OpParams, key: Option<&str>) -> OpParams {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, params).expect("create"));
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    // One file per call: the tests of this suite run in parallel (#6548).
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("camcraft-level-links-{}-{}-{seq}.camproj", key.map_or(String::from("none"), |k| k.chars().filter(char::is_ascii_alphanumeric).collect::<String>()), std::process::id()));
    project::save(&world, &path).expect("save");
    let first = std::fs::read_to_string(&path).expect("read");
    match key {
        None => assert!(!first.contains("\"links\""), "a default links choice writes no key: {first}"),
        Some(k) => assert!(first.contains(k), "{k} missing: {first}"),
    }
    let world2 = new_world();
    project::load(&world2, &path).expect("load");
    project::save(&world2, &path).expect("resave");
    let second = std::fs::read_to_string(&path).expect("reread");
    let _ = std::fs::remove_file(&path);
    assert_eq!(first, second, "round-trips byte for byte");
    let e = model::find_by_name(&world2, "Op1").expect("op");
    model::operation_of(&world2, &e).expect("operation").params
}

#[test]
fn links_round_trip_and_the_defaults_write_no_key() {
    let pocket2d = |links: Links| OpParams::Pocket { floor_stock: 0.0, pass_start: Default::default(),
        rest: None,
        blend_radius: None,
        stepover: 3.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(25.0),
        retract_z: Some(Height::fixed(22.0)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        tilt: None,
        links,
        corner_relief: Default::default(),
        picks: Default::default(),
    };
    let back = roundtrip(pocket2d(Links::PLANAR), None);
    assert!(matches!(back, OpParams::Pocket { rest: None, .. }), "default pocket stays non-rest after loading");
    let picked = Links {
        transition: Some(Entry3D::Helix),
        helix_pitch: 0.75,
        level: Link::KeepDown,
        pass: Link::KeepDown,
        max_stay_down: 12.0,
        ..Links::PLANAR
    };
    let back = roundtrip(pocket2d(picked), Some("\"level\": \"keep_down\""));
    assert_eq!(back.links(), Some(&picked));
    assert!(matches!(back, OpParams::Pocket { rest: None, .. }), "picked links preserve the non-rest pocket");
    // The 3-D ladder's default is its own (pass links keep down): no key.
    let _ = roundtrip(pocket_op(Entry3D::Plunge, Links::ROUGH3D), None);
    let p3 = Links { pass: Link::Retract, ..Links::ROUGH3D };
    let back = roundtrip(pocket_op(Entry3D::Plunge, p3), Some("\"pass\": \"retract\""));
    assert_eq!(back.links(), Some(&p3));
    // The contour's new choices ride the `links` object; the old stay-down
    // ramp still writes the old keys (the previous build reads it right).
    let c = Links { level: Link::Retract, transition: Some(Entry3D::Plunge), ..Links::PLANAR };
    let back = roundtrip(contour_op(c), Some("\"links\""));
    assert_eq!(back.links(), Some(&c));
    let old = Links { level: Link::KeepDown, transition: Some(Entry3D::Ramp), ramp_angle: 4.0, ..Links::PLANAR };
    let back = roundtrip(contour_op(old), Some("\"level_link\": \"stay_down_ramp\""));
    assert_eq!(back.links(), Some(&old));
}

#[test]
fn the_stamp_tells_the_choices_apart() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let stamp = |l: Links| operation::current_stamp(&world, TOOL, &SrcRef::Stock, &pocket_op(Entry3D::Plunge, l), "X", None);
    let base = stamp(Links::ROUGH3D);
    assert!(base.is_some());
    for other in [
        Links { level: Link::Retract, ..Links::ROUGH3D },
        Links { pass: Link::Retract, ..Links::ROUGH3D },
        Links { transition: Some(Entry3D::Ramp), ..Links::ROUGH3D },
        Links { max_stay_down: 3.0, ..Links::ROUGH3D },
    ] {
        assert_ne!(stamp(other), base, "{other:?}");
    }
}

#[test]
fn nonsense_links_are_refused_at_the_door() {
    for bad in [
        Links { transition: Some(Entry3D::Ramp), ramp_angle: 0.0, ..Links::PLANAR },
        Links { helix_pitch: f64::NAN, ..Links::PLANAR },
        Links { max_stay_down: -1.0, ..Links::PLANAR },
    ] {
        assert!(!contour_op(bad).is_sane(), "{bad:?}");
        assert!(!pocket_op(Entry3D::Plunge, bad).is_sane(), "{bad:?}");
    }
}

/// #6548: the Contour's level link Auto. A new Contour carries it, the file
/// writes the word `auto`, a file that states no link keeps Clearance (every
/// earlier program posts as before), and no other kind or link slot takes it.
#[test]
fn the_contour_level_link_auto_is_the_new_default_and_the_file_says_so() {
    let seeded = operation::seed_params(operation::OpType::Contour.ordinal());
    assert_eq!(seeded.links().map(|l| l.level), Some(Link::Auto), "a new Contour steps down where proved");
    let auto = Links { level: Link::Auto, ..Links::PLANAR };
    let back = roundtrip(contour_op(auto), Some("\"level\": \"auto\""));
    assert_eq!(back.links(), Some(&auto));
    let old = roundtrip(contour_op(Links::PLANAR), None);
    assert_eq!(old.links().map(|l| l.level), Some(Link::Clearance), "no stated link reads as Clearance");
    assert!(contour_op(auto).is_sane());
    assert!(!pocket_op(Entry3D::Plunge, auto).is_sane(), "Auto is a 2D Contour link only");
    assert!(!contour_op(Links { pass: Link::Auto, ..Links::PLANAR }).is_sane(), "Auto is a level link only");
}

/// #9382: a Ramp level transition of a 3D Pocket. Each posted rapid down
/// stops at the plunge height (2 mm) or more over the lowest floor that the
/// program cut before it.
#[test]
fn a_3d_ramp_transition_posts_no_rapid_to_the_floor_of_the_level_above() {
    let links = Links { transition: Some(Entry3D::Ramp), ramp_angle: 5.0, ..Links::ROUGH3D };
    let (world, _h, t, warns) = user_job(pocket_op(Entry3D::Plunge, links));
    assert!(warns.is_empty(), "{warns:?} / {:?}", t.notes);
    let program = posting::post_setup_unwritten(&world).expect("posts").program;
    let (mut rapid, mut at, mut floor, mut low) = (true, f64::INFINITY, f64::INFINITY, Vec::new());
    for line in program.lines().filter(|l| !l.contains("G53") && !l.contains("G28")) {
        for w in line.split_whitespace() {
            match w {
                "G0" | "G00" => rapid = true,
                "G1" | "G01" | "G2" | "G02" | "G3" | "G03" => rapid = false,
                _ => {}
            }
        }
        let Some(z) = line.split_whitespace().find_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok()) else { continue };
        if !rapid {
            floor = floor.min(z);
        } else if z < at && floor.is_finite() && z < 22.0 - 1e-6 {
            assert!(z >= floor + 2.0 - 2e-3, "`{line}` stops {:.3} mm over the floor {floor:.3}", z - floor);
            low.push(z);
        }
        at = z;
    }
    assert!(low.len() >= 7, "one rapid down for each lower level (stepdown 2.5, Z 20 to 0): {low:?}");
}
