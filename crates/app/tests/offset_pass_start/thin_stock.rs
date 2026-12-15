//! #5821: 2D Pocket and 2D Offset "Pass starts at" Outside enter a level
//! by a plunge "in air" at the stock box grown by the tool radius and the
//! approach distance. The box came from the stock's 16-slice footprint,
//! which misses a thin flange that stands between two slices, so the
//! plunge could land over that flange and go down through it. The air
//! room reads the stock's whole silhouette now: the plunge stands off the
//! flange too, or the level takes another named entry.
//!
//! Suite member of `offset_pass_start.rs`.
//!
//! Gate map (#5821): covers app::operation (generate's Pocket and Offset2D
//! arms, pass_start_stock, air_stock), motion::machining2d (air_entry).
//! Provenance: our own regression of the report; no vendor material.

use crate::area_support::*;
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::machining2d::PassStart;
use camcraft_app::tools::Tool;

/// The flange: 1 mm thick at Z 30..31, out to Y -45 and X +-60 (the body is +-25).
const FLANGE: Fl = ([-60.0, 60.0], [-45.0, 25.0], [30.0, 31.0]);
/// A flange that sticks 5 mm out of the -Y side only (X within the body): the
/// air beside it on +X stays clear, so an air entry there is proved.
const NARROW: Fl = ([-25.0, 25.0], [-30.0, 25.0], [30.0, 31.0]);

/// A box `[x0, x1] x [y0, y1] x [z0, z1]`.
type Fl = ([f64; 2], [f64; 2], [f64; 2]);

const KINDS: [OpType; 3] = [OpType::Pocket, OpType::Offset2D, OpType::Adaptive2D];

fn world(flange: Option<Fl>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    let mut f = cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 60.0)).facets.to_vec();
    if let Some((x, y, z)) = flange {
        f.extend(cube(Point3::new(x[0], y[0], z[0]), Point3::new(x[1], y[1], z[1])).facets.iter().cloned());
    }
    h.execute(&world, ImportModel::from_mesh("blank", Mesh::from_facets(f)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting: false, ..t }).expect("tool"));
    (world, h)
}

/// A 2D Pocket (rings) or a 2D Offset, Pass starts at Outside, arc entry,
/// Outside containment over the part's top face, levels Z 30 and Z 20.
fn params_start(kind: OpType, start: PassStart) -> OpParams {
    let mut p = pocket(40.0, 20.0);
    if let OpParams::Pocket { strategy, .. } = &mut p {
        *strategy = PocketStrategy::OffsetRings;
    }
    if kind != OpType::Pocket {
        p = operation::retype_params(&p, kind.ordinal());
    }
    match &mut p {
        OpParams::Pocket { pass_start, entry, stepdown, .. }
        | OpParams::Offset2D { pass_start, entry, stepdown, .. }
        | OpParams::Adaptive2D { pass_start, entry, stepdown, .. } => {
            *pass_start = start;
            *entry = Entry3D::Arc;
            *stepdown = 10.0;
        }
        _ => {}
    }
    p
}

fn generated(world: &World, h: &mut History, kind: OpType) -> Result<(Toolpath, Vec<String>), String> {
    generated_start(world, h, kind, PassStart::Outside)
}

fn generated_start(world: &World, h: &mut History, kind: OpType, start: PassStart) -> Result<(Toolpath, Vec<String>), String> {
    let src = sel("part", top_face(world, "part", 20.0));
    let p = params_start(kind, start);
    let area = AreaControls { containment: Some(Containment::Outside), ..Default::default() };
    h.execute(world, CreateOperation::new(world, "Op", TOOL, src, p.clone()).expect("create"));
    h.execute(world, EditOperationParams::with_area(world, "Op", p, area).expect("area"));
    let g = GenerateOperation::new(world, "Op").map_err(|e| e.to_string())?;
    h.execute(world, g);
    let e = model::find_by_name(world, "Op").expect("op");
    let tp = model::toolpath_of(world, &e).expect("cached path");
    Ok((tp.path.clone(), tp.warnings.iter().map(|w| format!("{w:?}")).collect()))
}

/// XY distance from `(x, y)` to the flange box (0 over it).
fn dist(fl: Fl, x: f64, y: f64) -> f64 {
    let (fx, fy, _) = fl;
    let dx = (fx[0] - x).max(x - fx[1]).max(0.0);
    let dy = (fy[0] - y).max(y - fy[1]).max(0.0);
    dx.hypot(dy)
}

/// Axial descents (rapid or plunge straight down) under the flange top
/// with the tool's disc over the flange, before any feed has cut there.
fn descents_onto_flange(fl: Fl, path: &Toolpath) -> Vec<(f64, f64, f64)> {
    let top = fl.2[1];
    let mut hits = Vec::new();
    for m in &path.moves {
        let axial = m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-6;
        if m.to.z < top - 1e-6 && axial && m.kind != MoveKind::Feed && dist(fl, m.to.x, m.to.y) < R - 1e-6 {
            hits.push((m.to.x, m.to.y, m.to.z));
        } else if m.to.z < top - 1e-6 && m.kind == MoveKind::Feed {
            break;
        }
    }
    hits
}

/// Every kind: no level goes down through the flange. Either the op is
/// refused by name (the 2D Pocket has no air room on a rings start: it
/// says so), or no axial descent lands under the flange's top with the
/// disc over it, and the post gate's thin-stock law holds nothing.
#[test]
fn an_outside_air_entry_never_goes_down_through_a_flange_the_slices_miss() {
    let mut bad = Vec::new();
    for kind in KINDS {
        let (w, mut h) = world(Some(FLANGE));
        match generated(&w, &mut h, kind) {
            Err(e) => assert!(e.contains("no air room"), "{kind:?}: a refusal names the air room: {e}"),
            Ok((path, warns)) => {
                let hits = descents_onto_flange(FLANGE, &path);
                if !hits.is_empty() {
                    bad.push(format!("{kind:?}: axial descents onto the flange: {hits:?}"));
                }
                let held: Vec<_> = warns.iter().filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).collect();
                assert!(held.is_empty(), "{kind:?}: {held:?}");
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The first axial descent (rapid or plunge) of the path: where the tool
/// goes down to the first level.
fn first_descent(path: &Toolpath) -> Option<(f64, f64)> {
    path.moves
        .iter()
        .find(|m| m.kind != MoveKind::Feed && m.arc.is_none() && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z - 1e-6)
        .map(|m| (m.to.x, m.to.y))
}

/// Offset and Adaptive enter a level in air past the stock box: with the
/// flange the tool goes down clear of it too (or the op is refused by
/// name: no lead across the flange is air), without it past the plain body (the proof is no blanket
/// refusal of the air entry, and no wider than it needs to be).
#[test]
fn the_air_entry_stands_off_the_whole_stock() {
    for kind in [OpType::Offset2D, OpType::Adaptive2D] {
        for flange in [false, true] {
            let (w, mut h) = world(flange.then_some(FLANGE));
            let path = match generated(&w, &mut h, kind) {
                Ok((path, _)) => path,
                // No lead across the flange to the part can be proved in air:
                // the refusal names the air room (never a silent plunge).
                Err(e) if flange => {
                    assert!(e.contains("no air room"), "{kind:?}: {e}");
                    continue;
                }
                Err(e) => panic!("{kind:?}: {e}"),
            };
            let (x, y) = first_descent(&path).expect("a descent");
            let off_body = (-25.0 - x).max(x - 25.0).max(-25.0 - y).max(y - 25.0);
            assert!(off_body >= R - 1e-6, "{kind:?} flange={flange}: the descent ({x}, {y}) stands in the body");
            if flange {
                assert!(dist(FLANGE, x, y) >= R - 1e-6, "{kind:?}: the descent ({x}, {y}) is over the flange");
            }
        }
    }
}

/// A flange the air beside the body clears: the op is generated (the
/// proof is no blanket refusal), the descent stands off the flange, and
/// the post gate's thin-stock law holds nothing. One test for each kind,
/// so that the Adaptive "after" is pinned on its own.
fn kept_beside_narrow_flange(kind: OpType) {
    let (w, mut h) = world(Some(NARROW));
    let (path, warns) = generated(&w, &mut h, kind).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
    assert!(descents_onto_flange(NARROW, &path).is_empty(), "{kind:?}: a descent onto the flange");
    let (x, y) = first_descent(&path).expect("a descent");
    assert!(dist(NARROW, x, y) >= R - 1e-6, "{kind:?}: the descent ({x}, {y}) is over the flange");
    let off_body = (-25.0 - x).max(x - 25.0).max(-25.0 - y).max(y - 25.0);
    assert!(off_body >= R - 1e-6, "{kind:?}: the descent ({x}, {y}) stands in the body: the air entry is kept");
    let held: Vec<_> = warns.iter().filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).collect();
    assert!(held.is_empty(), "{kind:?}: {held:?}");
}

#[test]
fn offset_keeps_the_air_entry_beside_a_flange_it_clears() {
    kept_beside_narrow_flange(OpType::Offset2D);
}

#[test]
fn adaptive_keeps_the_air_entry_beside_a_flange_it_clears() {
    kept_beside_narrow_flange(OpType::Adaptive2D);
}

/// The 2D Offset with "Pass starts at" Auto round the part resolves its
/// side from the same stock footprint (#3744), so it reads the flange too:
/// it never goes down over the wide flange (it enters elsewhere, or is
/// refused by name), and (d4) holds nothing.
#[test]
fn offset_auto_never_goes_down_through_the_wide_flange() {
    let (w, mut h) = world(Some(FLANGE));
    match generated_start(&w, &mut h, OpType::Offset2D, PassStart::Auto) {
        Err(e) => assert!(e.contains("no air room"), "a refusal names the air room: {e}"),
        Ok((path, warns)) => {
            let hits = descents_onto_flange(FLANGE, &path);
            assert!(hits.is_empty(), "Auto: axial descents onto the flange: {hits:?}");
            let held: Vec<_> = warns.iter().filter(|w| w.contains("CenterCutPlunge") || w.contains("RapidInStock")).collect();
            assert!(held.is_empty(), "Auto: {held:?}");
        }
    }
}
