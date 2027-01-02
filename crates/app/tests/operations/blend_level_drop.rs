//! #9219: with Blend turns on, a level change of a planar pocket-family
//! operation (2D Pocket, 2D Adaptive, 2D Offset) can start over a corner
//! that the fillets left standing. A tool that is not centre-cutting must
//! not feed straight down through it. The verifier reads that law on an
//! upright plane only, so the generator asks it: the tilted twin of the job
//! gets the same helix, ramp or refusal.
//!
//! Provenance: the issue's own job and the review of its fix; no vendor
//! material.
//!
//! Gate map (#9219): covers app::operation::generate (after the operation
//! arms), motion::machining2d (blend_rest, descent_dive, ladder_links).

use camcraft_app::cl::{MoveKind, TiltedFrame, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::links::{Link, Links};
use camcraft_app::machining2d::{BLEND_REST_FEED, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpType, SrcRef, Tilt, seed_params};
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_motion::feed_start::FeedStart;

const TOOL: &str = "EM-0600-4FL";
const TOP: f64 = 25.0;
const STEP: f64 = 3.0;
const PLUNGE_HEIGHT: f64 = 2.0;

/// The 30 x 22 block with the 7 x 8 island as a hole through it, half sizes.
const ISSUE: [(f64, f64); 2] = [(15.0, 11.0), (3.5, 4.0)];

/// A block with a hole through it at its middle, Z 10..25, from half sizes.
fn frame([outer, inner]: [(f64, f64); 2]) -> Vec<Triangle> {
    let ring = |(x, y): (f64, f64)| [(-x, -y), (x, -y), (x, y), (-x, y)];
    let (outer, inner) = (ring(outer), ring(inner));
    let at = |p: (f64, f64), z: f64| Point3::new(p.0, p.1, z);
    let mut out = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| out.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        let (o, p, q, r) = (outer[i], outer[j], inner[i], inner[j]);
        quad(at(o, 10.0), at(p, 10.0), at(p, TOP), at(o, TOP));
        quad(at(r, 10.0), at(q, 10.0), at(q, TOP), at(r, TOP));
        quad(at(o, TOP), at(p, TOP), at(r, TOP), at(q, TOP));
        quad(at(p, 10.0), at(o, 10.0), at(q, 10.0), at(r, 10.0));
    }
    out
}

fn params(tilt_to: Option<Tilt>, load: f64, start: Entry3D) -> OpParams {
    let mut p = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket {
        links, tilt, stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, strategy, entry, helix_radius, optimal_load, blend_turns, climb, ..
    } = &mut p
    {
        *links = Links::PLANAR;
        (links.level, links.pass, links.transition) = (Link::Retract, Link::Retract, Some(Entry3D::Arc));
        links.approach.plunge_height = PLUNGE_HEIGHT;
        (*tilt, *stepover, *optimal_load) = (tilt_to, 6.0 * load, load);
        (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(27.0)));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(15.0), STEP);
        (*strategy, *entry, *helix_radius) = (PocketStrategy::OffsetRings, start, 1.5);
        (*blend_turns, *climb) = (true, true);
    }
    p
}

/// The path in the coordinates of its own plane, with its warnings.
fn cut(tilt: Option<Tilt>, load: f64, entry: Entry3D) -> Result<(Toolpath, Vec<String>), String> {
    cut_with(tilt, load, entry, false)
}

fn cut_with(tilt: Option<Tilt>, load: f64, entry: Entry3D, centre: bool) -> Result<(Toolpath, Vec<String>), String> {
    cut_op(tilt, params(tilt, load, entry), centre)
}

fn cut_op(tilt: Option<Tilt>, op: OpParams, centre: bool) -> Result<(Toolpath, Vec<String>), String> {
    cut_part(tilt, op, TOOL, centre, ISSUE)
}

fn cut_part(tilt: Option<Tilt>, op: OpParams, tool: &str, centre: bool, part: [(f64, f64); 2]) -> Result<(Toolpath, Vec<String>), String> {
    // The B 90 plane maps local (x, y, z) to world (z, x, y).
    let turn = |p: Point3| if tilt.is_some() { Point3::new(p.z, p.x, p.y) } else { p };
    let facets = frame(part).iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect();
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, tool, Tool { center_cutting: centre, ..t }).expect("tool"));
    let made = CreateOperation::new(&world, "Op", tool, SrcRef::Entity("part".into()), op);
    h.execute(&world, made.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op").map_err(|e| e.to_string())?);
    let e = model::find_by_name(&world, "Op").expect("op");
    let done = model::toolpath_of(&world, &e).expect("cached path");
    let mut path = done.path.clone();
    if let Some(t) = &tilt {
        let f = TiltedFrame::from_angles(Point3::ZERO, t.a_deg, t.b_deg).expect("frame");
        for m in &mut path.moves {
            (m.from, m.to) = (f.to_local(m.from), f.to_local(m.to));
        }
    }
    Ok((path, done.warnings.iter().map(|w| format!("{w:?}")).collect()))
}

/// The longest straight feed down along the tool axis.
fn deepest_feed(path: &Toolpath) -> f64 {
    let axial = |a: Point3, b: Point3| (a.x - b.x).hypot(a.y - b.y) < 1e-6;
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && axial(m.from, m.to)).map(|m| m.from.z - m.to.z).fold(0.0, f64::max)
}

/// Upright and on B 90: no straight feed is longer than one level and the
/// plunge height, so none goes through the corner that stands to the top.
#[test]
fn a_tool_that_is_not_centre_cutting_never_feeds_through_the_blend_corner() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let mut bad = Vec::new();
    for load in [0.2, 0.3, 0.4] {
        for entry in [Entry3D::Plunge, Entry3D::Helix] {
            for tilt in [None, Some(b90)] {
                let job = format!("load {load} {entry:?} tilted {}", tilt.is_some());
                let (path, warnings) = cut(tilt, load, entry).unwrap_or_else(|e| panic!("{job}: {e}"));
                let fed = deepest_feed(&path);
                if fed > STEP + PLUNGE_HEIGHT + 1e-6 {
                    bad.push(format!("{job}: a straight feed of {fed:.3} mm"));
                }
                bad.extend(warnings.iter().filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).map(|w| format!("{job}: {w}")));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Centre-cutting, load 0.2: upright still feeds the blend corner. On B 90
/// that straight feed is refused, so nothing is posted.
#[test]
fn a_tilted_plane_refuses_a_centre_cutting_blend_drop() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    for entry in [Entry3D::Plunge, Entry3D::Helix] {
        let (path, _) = cut_with(None, 0.2, entry, true).unwrap_or_else(|e| panic!("upright {entry:?}: {e}"));
        let fed = deepest_feed(&path);
        assert!(fed > STEP + PLUNGE_HEIGHT + 1e-6, "upright {entry:?}: straight feed {fed:.3} mm");
        let err = match cut_with(Some(b90), 0.2, entry, true) {
            Ok(_) => panic!("B90 {entry:?} posted"),
            Err(e) => e,
        };
        assert!(err.contains(BLEND_REST_FEED), "B90 {entry:?}: {err}");
    }
}

/// The refusal reads the stock under a feed, not its length. On B 90 these
/// jobs have long straight feeds that are mostly air, and `main` posts each
/// of them. With Blend turns off there is no corner rest at all.
#[test]
fn a_tilted_plane_keeps_a_long_feed_through_air() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let mut bad = Vec::new();
    for way in [PocketStrategy::OffsetRings, PocketStrategy::Zigzag] {
        for (blend, height, start) in [
            (false, PLUNGE_HEIGHT, FeedStart::Auto),
            (false, 0.0, FeedStart::Auto),
            (false, PLUNGE_HEIGHT, FeedStart::AboveMaterial(1.0)),
            (false, PLUNGE_HEIGHT, FeedStart::AboveMaterial(6.0)),
            (false, PLUNGE_HEIGHT, FeedStart::AbsoluteZ(27.0)),
            (true, 0.0, FeedStart::Auto),
            (true, PLUNGE_HEIGHT, FeedStart::Auto),
        ] {
            let mut op = params(Some(b90), 0.146, Entry3D::Plunge);
            if let OpParams::Pocket { links, strategy, blend_turns, .. } = &mut op {
                (*strategy, *blend_turns) = (way, blend);
                (links.approach.plunge_height, links.approach.feed_start) = (height, start);
            }
            let job = format!("{way:?} blend {blend} plunge height {height} {start:?}");
            match cut_op(Some(b90), op, true) {
                Ok((_, warnings)) => bad.extend(warnings.iter().filter(|w| w.contains("RapidInStock")).map(|w| format!("{job}: {w}"))),
                Err(e) => bad.push(format!("{job}: {e}")),
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The job of the review of `6db8984bd8`: the corner rest ends exactly at the
/// planned stop, and a slope goes down there when the rest is not read. The
/// straight feed of two stepdowns in its place is new, so B 90 refuses it.
#[test]
fn a_tilted_plane_refuses_a_new_feed_where_the_rest_ends_at_the_stop() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let job = |tilt: Option<Tilt>| {
        let mut op = params(tilt, 0.5, Entry3D::Ramp);
        if let OpParams::Pocket { stepover, stepdown, helix_radius, .. } = &mut op {
            (*stepover, *stepdown, *helix_radius) = (4.0, 1.0, 2.0);
        }
        cut_part(tilt, op, "EM-0800-4FL", true, [(21.089, 17.045), (3.643, 6.377)])
    };
    let (_, warnings) = job(None).unwrap_or_else(|e| panic!("upright: {e}"));
    assert!(warnings.iter().any(|w| w.contains("PlungeTooDeep")), "upright: {warnings:?}");
    let err = job(Some(b90)).err().unwrap_or_default();
    assert!(err.contains(BLEND_REST_FEED) && err.contains("2.000 mm"), "B90: {err:?}");
}

fn kind_params(ty: OpType, tilt_to: Option<Tilt>, load: f64, start: Entry3D, blend: bool) -> OpParams {
    let mut p = seed_params(ty.ordinal());
    match &mut p {
        OpParams::Adaptive2D {
            links, tilt, stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, helix_radius, optimal_load, blend_turns, climb, ..
        } => {
            *links = Links::PLANAR;
            (links.level, links.pass, links.transition) = (Link::Retract, Link::Retract, Some(Entry3D::Arc));
            links.approach.plunge_height = PLUNGE_HEIGHT;
            (*tilt, *stepover, *optimal_load) = (tilt_to, 6.0 * load, load);
            (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(27.0)));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(15.0), STEP);
            (*entry, *helix_radius, *blend_turns, *climb) = (start, 1.5, blend, true);
        }
        OpParams::Offset2D {
            links, tilt, stepover, clearance_z, retract_z, top_z, bottom_z, stepdown, entry, helix_radius, blend_turns, climb, ..
        } => {
            *links = Links::PLANAR;
            (links.level, links.pass, links.transition) = (Link::Retract, Link::Retract, Some(Entry3D::Arc));
            links.approach.plunge_height = PLUNGE_HEIGHT;
            (*tilt, *stepover) = (tilt_to, 6.0 * load);
            (*clearance_z, *retract_z) = (Height::fixed(35.0), Some(Height::fixed(27.0)));
            (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(15.0), STEP);
            (*entry, *helix_radius, *blend_turns, *climb) = (start, 1.5, blend, true);
        }
        _ => unreachable!("unexpected op type {ty:?}"),
    }
    p
}

/// 2D Offset uses the generator of the 2D Pocket. Upright the loads 0.2 and
/// 0.4 feed the blend corner and 0.3 does not. On B 90 exactly the jobs with
/// that feed are refused, and each of them posts with Blend turns off.
#[test]
fn a_tilted_plane_refuses_an_offset_blend_drop() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    for (load, feeds) in [(0.2, true), (0.3, false), (0.4, true)] {
        for entry in [Entry3D::Plunge, Entry3D::Helix] {
            let job = format!("load {load} {entry:?}");
            let run = |tilt, blend, centre| cut_op(tilt, kind_params(OpType::Offset2D, tilt, load, entry, blend), centre);
            let (path, _) = run(None, true, true).unwrap_or_else(|e| panic!("{job}, upright: {e}"));
            assert_eq!(path.notes.iter().any(|n| n.starts_with(BLEND_REST_FEED)), feeds, "{job}, upright: {:?}", path.notes);
            match run(Some(b90), true, true) {
                Ok(_) => assert!(!feeds, "{job}, B90 posted"),
                Err(e) => assert!(feeds && e.contains(BLEND_REST_FEED), "{job}, B90: {e}"),
            }
            no_rapid_in_stock(&job, run(Some(b90), false, true));
            never_feeds_the_corner(&job, run(Some(b90), true, false));
        }
    }
}

/// 2D Adaptive too: load 0.2 feeds the corner, so B 90 refuses it. Load 0.5
/// does not, and it posts. One entry only: an adaptive job is slow in debug.
#[test]
fn a_tilted_plane_refuses_an_adaptive_blend_drop() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let run = |load| cut_op(Some(b90), kind_params(OpType::Adaptive2D, Some(b90), load, Entry3D::Plunge, true), true);
    let Err(err) = run(0.2) else { panic!("load 0.2, B90 posted") };
    assert!(err.contains(BLEND_REST_FEED), "load 0.2, B90: {err}");
    no_rapid_in_stock("load 0.5", run(0.5));
}

/// The refused adaptive job posts with Blend turns off.
#[test]
fn a_tilted_adaptive_posts_with_blend_turns_off() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    no_rapid_in_stock("load 0.2", cut_op(Some(b90), kind_params(OpType::Adaptive2D, Some(b90), 0.2, Entry3D::Plunge, false), true));
}

/// A tool that is not centre-cutting never feeds the corner in a tilted adaptive.
#[test]
fn a_tilted_adaptive_that_is_not_centre_cutting_never_feeds_the_corner() {
    let b90 = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    never_feeds_the_corner("load 0.2", cut_op(Some(b90), kind_params(OpType::Adaptive2D, Some(b90), 0.2, Entry3D::Plunge, true), false));
}

fn no_rapid_in_stock(job: &str, done: Result<(Toolpath, Vec<String>), String>) {
    let (_, warnings) = done.unwrap_or_else(|e| panic!("{job}: {e}"));
    assert!(!warnings.iter().any(|w| w.contains("RapidInStock")), "{job}: {warnings:?}");
}

fn never_feeds_the_corner(job: &str, done: Result<(Toolpath, Vec<String>), String>) {
    let (path, warnings) = done.unwrap_or_else(|e| panic!("{job}, not centre-cutting: {e}"));
    let fed = deepest_feed(&path);
    assert!(fed <= STEP + PLUNGE_HEIGHT + 1e-6, "{job}, not centre-cutting: a straight feed of {fed:.3} mm");
    assert!(!warnings.iter().any(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")), "{job}, not centre-cutting: {warnings:?}");
}
