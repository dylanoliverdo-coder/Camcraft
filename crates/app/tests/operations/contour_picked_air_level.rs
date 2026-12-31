//! #7205: a 2D Contour on a picked face reads the stock the program ahead
//! left, so its ladder has no level at Top Z that cuts only air.
//! Provenance: original synthetic block and the public issue's level table.
//! Gate map: covers app::operation (generate, top_stock), motion::machining2d
//! (levels, contour, contour_region).

use super::carried_stock_depths::{contour, faced, levels, prepared, run, stepped_block};
use super::*;
use camcraft_app::cl::{MoveKind, Toolpath as ClPath};
use camcraft_app::geometry::feature;
use camcraft_app::machining2d::Lead;
use camcraft_app::operation::{FeatureSel, GeoSel};

/// The boss top face of `stepped_block` (Z46): the island top of the issue.
fn boss_top(world: &World) -> SrcRef {
    let entity = model::find_by_name(world, "part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    let face = features
        .faces
        .iter()
        .filter(|face| face.normal[2] > 0.99)
        .find(|face| {
            face.loops
                .iter()
                .filter(|ring| ring.kind == feature::LoopKind::Outer)
                .any(|ring| {
                    ring.verts
                        .iter()
                        .filter_map(|&v| features.verts.get(v as usize))
                        .all(|p| (p[2] - 46.0).abs() < 1e-8)
                })
        })
        .expect("boss top face");
    SrcRef::Selection(vec![GeoSel {
        entity: "part".into(),
        feature: FeatureSel::Face(face.id),
    }])
}

/// The issue's settings: Outside, Top Z at the island top, Bottom Z at the
/// floor, a linear lead and a plunge entry; the level link left to Auto.
fn island_contour(stepdown: f64) -> OpParams {
    let mut params = contour();
    if let OpParams::Contour { top_z, bottom_z, stepdown: s, side, lead, links, .. } = &mut params {
        (*top_z, *bottom_z, *s) = (Height::fixed(46.0), Height::fixed(36.0), stepdown);
        *side = Side::Outside;
        *lead = Lead::Linear { length: 8.0 };
        links.level = camcraft_app::links::Link::Auto;
    }
    params
}

fn island_path(faced_top: Option<f64>, stepdown: f64) -> ClPath {
    let (world, mut history) = match faced_top {
        Some(z) => faced(stepped_block(), z),
        None => prepared(stepped_block(), None),
    };
    let source = boss_top(&world);
    run(&world, &mut history, "Contour", source, island_contour(stepdown))
}

#[test]
fn a_picked_island_face_after_facing_posts_no_level_at_top_z() {
    for (stepdown, want) in [
        (5.0, vec![41.0, 36.0]),
        (6.0, vec![40.0, 36.0]),
        (2.5, vec![43.5, 41.0, 38.5, 36.0]),
        (12.0, vec![36.0]),
    ] {
        let got = levels(&island_path(Some(46.0), stepdown));
        assert_eq!(got, want, "stepdown {stepdown}: the faced island top Z46 is an air level");
    }
}

#[test]
fn a_picked_island_face_under_uncut_stock_keeps_the_level_at_top_z() {
    // The raw stock top is Z47: the level at Top Z cuts the 1 mm over it.
    let got = levels(&island_path(None, 5.0));
    assert_eq!(got, vec![46.0, 41.0, 36.0], "stock over Top Z keeps its level");
}

/// The lead-in starts the first level that cuts: the first descent under
/// the faced top lands on the lead's start, off the ring, and a horizontal
/// lead of the asked length follows - never a plunge onto the wall.
#[test]
fn the_lead_in_starts_the_first_cutting_level() {
    for stepdown in [5.0, 12.0] {
        let path = island_path(Some(46.0), stepdown);
        let first = levels(&path)[0];
        let k = path
            .moves
            .iter()
            .position(|m| m.to.z < 46.0 - 1e-6)
            .expect("a descent under the faced top");
        let down = &path.moves[k];
        assert!(
            (down.to.z - first).abs() < 1e-6 && (down.to.x - down.from.x).hypot(down.to.y - down.from.y) < 1e-6,
            "stepdown {stepdown}: the first descent is a plunge to the first level {first}: {down:?}"
        );
        let lead = path.moves.get(k + 1).expect("a move after the descent");
        let run = (lead.to.x - lead.from.x).hypot(lead.to.y - lead.from.y);
        assert!(
            lead.kind == MoveKind::Feed && (lead.to.z - first).abs() < 1e-6 && (run - 8.0).abs() < 1e-3,
            "stepdown {stepdown}: an 8 mm lead-in follows the plunge at Z{first}: {lead:?}"
        );
    }
}
