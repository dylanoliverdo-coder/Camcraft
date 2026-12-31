//! #5680: two 3D Pockets in one setup. The first roughs a tower with a
//! stock to leave on its walls; the second keeps no stock - it takes the
//! floor to size at one level (its Top far below the tower's top), or it
//! runs the whole height after the rough (its rest mask then skips the
//! levels beside the wall). At its pass ends beside the tower the second's
//! cutter edge stands inside the skin the first left, above what its own
//! flutes cleared. Before the fix each lift there was a rapid straight up
//! through that skin and verify passed it. Now each such link feeds
//! through the skin, and verify's skin law convicts a rapid that does not.
//!
//! Gate map (#5680): covers camcraft_app::operation (generate),
//! camcraft_app::rest (PriorPlan::leave), camcraft_motion::machining3d
//! (skin_lift), camcraft_sim::verify (prior_leave).
//!
//! Provenance: the issue's own made-up part and cutter; the shop rule
//! never to rapid through stock. No vendor material.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::machining2d::{AdaptiveMethod, PassStart, PocketStrategy};
use camcraft_app::machining3d::{Entry3D, SKIN_FED};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, ToolKind};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "FACE D50 R4";
const R: f64 = 25.0;
const FLUTE: f64 = 14.0;
const TOWER: (f64, f64, f64, f64, f64) = (-30.0, 30.0, -20.0, 20.0, 75.0);

/// A 160 x 160 x 15 base with a 60 x 40 tower on it to Z75.
fn part() -> Mesh {
    let (x0, x1, y0, y1, zt) = TOWER;
    let mut facets = Vec::new();
    let base = cube(Point3::new(-80.0, -80.0, 0.0), Point3::new(80.0, 80.0, 15.0));
    facets.extend(base.facets[0..2].iter().cloned());
    facets.extend(base.facets[4..12].iter().cloned());
    let tower = cube(Point3::new(x0, y0, 15.0), Point3::new(x1, y1, zt));
    facets.extend(tower.facets[2..12].iter().cloned());
    let o = [(-80.0, -80.0), (80.0, -80.0), (80.0, 80.0), (-80.0, 80.0)].map(|(x, y)| Point3::new(x, y, 15.0));
    let i = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point3::new(x, y, 15.0));
    for k in 0..4 {
        let (a, b, c, d) = (o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]);
        facets.push(Triangle::new(a, b, c));
        facets.push(Triangle::new(a, c, d));
    }
    Mesh::from_facets(facets)
}

/// The issue's face mill: a bull nose D50 R4, 14 mm flutes, not centre cutting.
fn face_mill() -> camcraft_app::tools::Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog entry");
    t.kind = ToolKind::BullNose;
    t.diameter = 2.0 * R;
    t.corner_r = 4.0;
    t.flute_len = FLUTE;
    t.shank_d = 40.0;
    t.shank_len = 60.0;
    t.holder_d = 63.0;
    t.holder_len = 70.0;
    t.flutes = Some(4);
    t.center_cutting = false;
    t
}

fn pocket(top: f64, bottom: f64, stepdown: f64, leave: f64, entry: Entry3D, rest_rough: bool) -> OpParams {
    OpParams::Pocket3D {
        pass_start: PassStart::Outside,
        links: camcraft_app::links::Links::ROUGH3D,
        stepover: 34.0,
        stock_to_leave: leave,
        clearance_z: Height::fixed(100.0),
        retract_z: None,
        top_z: Height::fixed(top),
        bottom_z: Height::fixed(bottom),
        stepdown,
        feed: 3600.0,
        plunge_feed: 1200.0,
        climb: true,
        strategy: PocketStrategy::OffsetRings,
        entry,
        helix_radius: 10.0,
        rest_rough,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The rough leaving `leave` down to `rough_bottom`, then the floor pass;
/// the floor's cached path and verdict.
fn rough_then_floor(leave: f64, rough_bottom: f64, floor: OpParams) -> (World, Toolpath, Vec<Warning>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, AddTool::new(&world, TOOL, face_mill()).expect("the face mill"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 170.0, dy: 170.0, dz: 80.0 }, Location::default());
    h.execute(&world, stock.expect("box stock"));
    h.execute(&world, ImportModel::from_mesh("PART", part()));
    for (name, params) in [
        ("rough", pocket(80.0, rough_bottom, 6.0, leave, Entry3D::Helix, false)),
        ("floor", floor),
    ] {
        let cmd = CreateOperation::new(&world, name, TOOL, SrcRef::Entity("PART".into()), params);
        h.execute(&world, cmd.expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let e = model::find_by_name(&world, "floor").expect("the floor op");
    let tp = model::toolpath_of(&world, &e).expect("the floor op's path");
    let (path, warns) = (tp.path.clone(), tp.warnings.clone());
    (world, path, warns)
}

/// The issue's own reading of the saved moves: every rapid that keeps
/// its X Y and changes Z, whose cutter head overlaps the skin above the
/// flutes' own cut.
fn through_skin(path: &Toolpath, leave: f64) -> Vec<String> {
    let (x0, x1, y0, y1, zt) = TOWER;
    let d_rect = |x: f64, y: f64| (x0 - x).max(0.0).max(x - x1).hypot((y0 - y).max(0.0).max(y - y1));
    let low = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let mut out = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        let (a, b) = (m.from, m.to);
        if m.kind != MoveKind::Rapid || a.x != b.x || a.y != b.y || a.z == b.z {
            continue;
        }
        let d = d_rect(a.x, a.y);
        let (zlo, zhi) = (a.z.min(b.z), a.z.max(b.z) + FLUTE);
        if d < R + leave - 1e-3 && zhi.min(zt) > zlo.max(low + FLUTE) {
            out.push(format!("move {i} {} at ({:.3}, {:.3}) Z{:.3} to Z{:.3}, axis {d:.3} from the tower", if b.z > a.z { "up" } else { "down" }, a.x, a.y, a.z, b.z));
        }
    }
    out
}

/// The issue's floor pass: Top 15.6, one level at Z15.001, no stock left.
fn floor_pass(rest_rough: bool) -> OpParams {
    pocket(15.6, 15.001, 0.6, 0.0, Entry3D::Plunge, rest_rough)
}

fn check(tag: &str, leave: f64, rough_bottom: f64, floor: OpParams) {
    let (_world, path, warns) = rough_then_floor(leave, rough_bottom, floor);
    assert!(!path.moves.is_empty(), "{tag}: the floor op cuts");
    let convicted: Vec<&Warning> = warns.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    assert!(convicted.is_empty(), "{tag}: verify convicts rapids in stock {convicted:?}");
    let hits = through_skin(&path, leave);
    assert!(hits.is_empty(), "{tag}: {} rapids run through the skin the rough left (verify: {warns:?}):\n{}", hits.len(), hits.join("\n"));
    assert!(path.notes.iter().any(|n| n == SKIN_FED), "{tag}: the links beside the tower are fed and said so: {:?}", path.notes);
    // Each fed link beside the tower ends 1 mm above the skin before it rapids.
    let (_, _, _, _, zt) = TOWER;
    for w in path.moves.windows(2) {
        let fed_up = w[0].kind == MoveKind::Feed && w[0].from.x == w[0].to.x && w[0].from.y == w[0].to.y && w[0].to.z > w[0].from.z;
        if fed_up && w[1].kind == MoveKind::Rapid && w[1].from.x == w[1].to.x && w[1].from.y == w[1].to.y {
            assert!(w[1].from.z >= zt + leave + 1.0 - 1e-9, "{tag}: the rapid takes over at Z{:.3}, under 1 mm over the skin", w[1].from.z);
        }
    }
}

#[test]
fn the_floor_pass_feeds_through_a_skin_of_0_3_beside_the_tower() {
    check("leave 0.3", 0.3, 15.3, floor_pass(false));
}

#[test]
fn the_floor_pass_feeds_through_a_skin_of_2_0_beside_the_tower() {
    check("leave 2.0", 2.0, 17.0, floor_pass(false));
}

#[test]
fn the_rest_rough_floor_pass_feeds_through_the_skin_too() {
    check("leave 0.3, rest rough", 0.3, 15.3, floor_pass(true));
}

/// The pre-review's case: the second pocket runs from Top 80, above the
/// tower, every 6 mm down to Z15.001. Its rest mask cannot see the skin,
/// so only its levels at Z75 and Z15.001 ride the wall: the skin between
/// them stands, and a Top above the wall must not hide it.
#[test]
fn a_full_height_pass_after_the_rough_feeds_through_the_skin_its_levels_skipped() {
    check("leave 0.3, Top 80", 0.3, 15.3, pocket(80.0, 15.001, 6.0, 0.0, Entry3D::Helix, false));
    check("leave 2.0, Top 80", 2.0, 17.0, pocket(80.0, 15.001, 6.0, 0.0, Entry3D::Helix, false));
}

/// The verify block's own reading: with the retract plane at Z20, inside
/// the skin, the generator cannot lift a link out of it at feed, so it
/// leaves the link, and the floor op's verdict must convict the vertical
/// lifts themselves by name (the older rapid laws judge only the hops at
/// Z20, never a lift).
#[test]
fn a_low_retract_plane_leaves_the_lifts_for_verify_to_convict_by_name() {
    let mut floor = floor_pass(false);
    // Single-level Offset rings now wrap continuously around the tower (#5445)
    // with no mid-level split lifts beside the skin; two levels retracting to
    // the retract plane lift from the tower wall ring through the skin at Z20.
    if let OpParams::Pocket3D { stepdown, retract_z, links, .. } = &mut floor {
        *stepdown = 0.5;
        *retract_z = Some(Height::fixed(20.0));
        links.level = camcraft_app::links::Link::Retract;
    }
    let (_world, path, warns) = rough_then_floor(0.3, 15.3, floor);
    let lifts: Vec<usize> = warns
        .iter()
        .filter_map(|w| match w {
            Warning::RapidInStock { at } => Some(*at),
            _ => None,
        })
        .filter(|&at| {
            path.moves.get(at).is_some_and(|m| {
                m.kind == MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z > m.from.z
            })
        })
        .collect();
    assert!(!lifts.is_empty(), "the vertical lifts through the skin are convicted: {warns:?}");
}

/// #9212: only the floor pass is in a folder, and its copy 2 is on a block that the rough does not cut. So the rough does not count, but
/// the skin that it left on the first tower stands: no rapid goes through it, or the path is refused or held.
#[test]
fn a_skin_beside_the_first_place_stands_for_a_floor_pass_in_a_folder() {
    use camcraft_app::commands::CreatePatternFolder;
    use camcraft_app::schema::PatternKind;
    for (leave, rough_bottom, rest_rough) in [(0.3, 15.3, false), (2.0, 17.0, false), (0.3, 15.3, true)] {
        let (world, _, _) = rough_then_floor(leave, rough_bottom, floor_pass(rest_rough));
        let mut h = History::default();
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 400.0 };
        h.execute(&world, CreatePatternFolder::new(&world, &kind, Default::default(), &["floor".to_owned()]).expect("folder"));
        let Ok(made) = GenerateOperation::new(&world, "floor") else { continue };
        h.execute(&world, made);
        let tp = model::toolpath_of(&world, &model::find_by_name(&world, "floor").expect("the floor op")).expect("a path");
        let hits = through_skin(&tp.path, leave);
        assert!(hits.is_empty() || tp.warnings.iter().any(Warning::blocks_post), "leave {leave}, rest rough {rest_rough}: {}", hits.join("\n"));
    }
}

#[path = "skin_lift_folder.rs"]
mod folder;
