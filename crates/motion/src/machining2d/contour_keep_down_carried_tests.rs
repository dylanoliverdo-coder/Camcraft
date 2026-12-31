//! #8596 regression pins: 2D Contour pass link Keep down with carried stock
//! (`stock_top > top_z`). When `stock_top` stands over `top_z`, the first
//! level is `top_z` itself (`levels::cut_levels_under`), so the second level
//! (`top_z - stepdown`) must NOT skip the `cut_above` proof. A level at most
//! one stepdown under the raw stock needs none: a whole-model ring of a later
//! depth band can start there, under Top Z (`contour_whole_reach`).
//! Provenance: our own height-grid reading of the issue's pocket+island case.

use super::{UNCUT_ABOVE, cut_above, lifted_dive};
use crate::approach::KEEP_DOWN_DIVE_REFUSAL;
use crate::cl::{MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, slice::slice};
use crate::links::{Link, Links};
use crate::machining2d::{ContourParams, Lead, Side, contour, contour_whole_bodies};
use crate::machining3d::Entry3D;

const PITCH: f64 = 0.5;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ])
    .expect("rect")
}

fn pocket_with_island() -> Region {
    Region::new(vec![rect(-25.0, -25.0, 25.0, 25.0), rect(-8.0, -5.0, 6.0, 9.0)]).expect("region")
}

fn params(carried: f64, stepdown: f64, entry: Entry3D, transition: Option<Entry3D>, lead: f64) -> ContourParams {
    let mut links = Links { level: Link::Clearance, pass: Link::KeepDown, transition, ..Links::PLANAR };
    links.approach.plunge_height = 2.0;
    links.approach.stock_top = Some(carried);
    links.approach.material_top = Some(carried);
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: carried + 10.0,
        retract_z: carried + 5.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Linear { length: lead },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Check the deepest axial engagement of any level feed strictly below
/// `top_z` against the stock left by all earlier moves (0.5 mm height grid).
fn deepest_below_top(p: &ContourParams) -> (usize, f64, bool) {
    let tp = contour(&pocket_with_island(), p).expect("contour");
    let refused = tp.notes.iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL));
    let (at, deep) = deepest(&tp, p, 30.0);
    (at, deep, refused)
}

/// The move and the depth of that engagement, on a grid to `half` each way.
fn deepest(tp: &Toolpath, p: &ContourParams, half: f64) -> (usize, f64) {
    let lo = -half;
    let n = ((2.0 * half / PITCH).ceil() as usize) + 1;
    let top = p.entry_top();
    let mut h = vec![top; n * n];
    let r = p.tool_diameter * 0.5 - 0.05;
    let mut worst = (usize::MAX, 0.0_f64);
    let idx = |v: f64| ((v - lo) / PITCH).round().clamp(0.0, (n - 1) as f64) as usize;
    for (i, m) in tp.moves.iter().enumerate() {
        let level_below_top = m.kind == MoveKind::Feed && m.from.z.max(m.to.z) < p.top_z - 1e-6;
        for (a, b) in m.segments3(0.05) {
            let len = (b.x - a.x).hypot(b.y - a.y);
            let steps = (len / PITCH).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f64 / steps as f64;
                let (cx, cy, cz) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
                let (i0, i1, j0, j1) = (idx(cx - r), idx(cx + r), idx(cy - r), idx(cy + r));
                let mut deep = 0.0_f64;
                for j in j0..=j1 {
                    for ii in i0..=i1 {
                        let (x, y) = (lo + ii as f64 * PITCH, lo + j as f64 * PITCH);
                        if (x - cx).hypot(y - cy) <= r {
                            let k = j * n + ii;
                            deep = deep.max(h[k] - cz);
                            h[k] = h[k].min(cz);
                        }
                    }
                }
                if level_below_top && deep > worst.1 {
                    worst = (i, deep);
                }
            }
        }
    }
    worst
}

#[test]
fn cut_above_requires_proof_on_the_second_level_under_carried_stock() {
    let (a, e) = (Point2::new(0.1, -22.0), Point2::new(-7.9, -8.0));
    for (carried, stepdown) in [(5.0, 2.0), (1.0, 3.0)] {
        let p = params(carried, stepdown, Entry3D::Ramp, None, 0.1);
        assert!(cut_above(&p, &[], a, e, 0.0), "carried {carried}, step {stepdown}: Top Z is the first level");
        assert!(
            !cut_above(&p, &[], a, e, -stepdown),
            "carried {carried}, step {stepdown}: second level must require proof from the level above"
        );
    }
}

#[test]
fn keep_down_second_level_under_carried_stock_never_cuts_deeper_than_one_stepdown() {
    for (carried, stepdown, entry, transition, lead) in [
        (5.0, 2.0, Entry3D::Ramp, None, 0.1),
        (1.0, 3.0, Entry3D::Ramp, None, 0.1),
        (5.0, 2.0, Entry3D::Plunge, Some(Entry3D::Ramp), 2.0),
        (5.0, 2.0, Entry3D::Plunge, Some(Entry3D::Helix), 2.0),
    ] {
        let p = params(carried, stepdown, entry, transition, lead);
        let (at, deep, refused) = deepest_below_top(&p);
        assert!(
            refused || deep <= stepdown + 0.05,
            "carried {carried}, step {stepdown}, {entry:?}/{transition:?}: move {at} cuts {deep:.3} mm deep (> {stepdown:.3})"
        );
        let tp = contour(&pocket_with_island(), &p).expect("contour");
        assert!(
            refused || deep <= stepdown + 0.05 || tp.notes.iter().any(|n| n.contains(UNCUT_ABOVE)),
            "expected lift note or refusal"
        );
    }
}

#[test]
fn cut_above_reads_the_top_of_the_raw_stock_by_each_value_that_states_it() {
    let (a, e) = (Point2::new(0.1, -22.0), Point2::new(-7.9, -8.0));
    // Top Z 0, stepdown 3, 1 mm carried: Z -2 is one stepdown under the stock.
    for (stock_top, material_top) in [(Some(1.0), Some(1.0)), (Some(1.0), None)] {
        let mut p = params(1.0, 3.0, Entry3D::Ramp, None, 0.1);
        (p.links.approach.stock_top, p.links.approach.material_top) = (stock_top, material_top);
        assert!(cut_above(&p, &[], a, e, -2.0), "{stock_top:?} {material_top:?}: 3 mm of stock");
        assert!(!cut_above(&p, &[], a, e, -2.01), "{stock_top:?} {material_top:?}: 3.01 mm of stock");
    }
    // The higher value counts: 5 mm carried, one of the two values low or not there.
    for (stock_top, material_top) in [(Some(5.0), None), (Some(5.0), Some(0.5)), (Some(0.5), Some(5.0))] {
        let mut p = params(5.0, 3.0, Entry3D::Ramp, None, 0.1);
        (p.links.approach.stock_top, p.links.approach.material_top) = (stock_top, material_top);
        assert!(!cut_above(&p, &[], a, e, -2.0), "{stock_top:?} {material_top:?}: 7 mm of stock");
    }
}

/// A square stem (half side `h`, Z 0 to 15) on a square foot (to Z 10) at `c`.
fn stem_on_foot(c: (f64, f64), h: f64, foot: f64) -> Vec<Triangle> {
    let sq = |h: f64, z: f64| [(-h, -h), (h, -h), (h, h), (-h, h)].map(|(x, y)| Point3::new(c.0 + x, c.1 + y, z));
    let mut f = Vec::new();
    let mut quad = |q: [Point3; 4]| f.extend([Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])]);
    let (b, ledge, neck, top) = (sq(foot, 0.0), sq(foot, 10.0), sq(h, 10.0), sq(h, 15.0));
    quad([b[0], b[3], b[2], b[1]]);
    for (lo, hi) in [(b, ledge), (ledge, neck), (neck, top)] {
        (0..4).for_each(|i| quad([lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]]));
    }
    quad(top);
    f
}

#[test]
fn keep_down_links_the_rings_that_a_whole_model_starts_one_stepdown_under_the_stock() {
    // Top Z 15, stock to 17, stepdown 3: the rings of the two feet start at
    // Z 14, not on a level of the ladder, and no level above them cut.
    let mut facets = stem_on_foot((0.0, 0.0), 5.0, 10.0);
    let n = facets.len();
    facets.extend(stem_on_foot((-30.0, -11.0), 5.0, 10.0));
    let bodies = [0..n, n..facets.len()];
    let top = slice(&facets, 15.0 - 1e-3).expect("section");
    let mut p = params(2.0, 3.0, Entry3D::Plunge, None, 2.0);
    (p.side, p.top_z, p.bottom_z, p.clearance_z, p.retract_z) = (Side::Outside, 15.0, 0.0, 30.0, 20.0);
    (p.links.approach.stock_top, p.links.approach.material_top) = (Some(17.0), Some(17.0));
    let tp = contour_whole_bodies(&top, &facets, &bodies, &p).expect("no refusal");
    // The link crosses the gap between the feet (X -20 to -10) at Z 14.
    let link = |z: f64| {
        tp.moves.iter().any(|m| {
            m.kind == MoveKind::Feed
                && (m.from.z - z).abs() < 1e-6
                && (m.to.z - z).abs() < 1e-6
                && m.from.x.min(m.to.x) < -15.0
                && m.from.x.max(m.to.x) > -15.0
                && (m.from.x - m.to.x).abs() > 1.0
        })
    };
    assert!(link(14.0), "the link at Z 14 stays down");
    let (at, deep) = deepest(&tp, &p, 50.0);
    assert!(deep <= p.stepdown + 0.05, "move {at} cuts {deep:.3} mm deep");
}

#[test]
fn a_lifted_link_crosses_over_stock_that_stock_top_alone_states() {
    // Stock to Z 5, the retract plane at Z 1. The column at `e2` is open to
    // Top Z, so the dive to Z -2 is correct; the way to it is over the stock.
    let (a, e2) = (Point2::new(0.0, -22.0), Point2::new(-8.0, -8.0));
    let rapids = |material_top: Option<f64>, tilted: bool| {
        let mut p = params(5.0, 2.0, Entry3D::Ramp, None, 0.1);
        (p.links.approach.material_top, p.links.approach.rapid_at_stock_cap) = (material_top, tilted);
        let mut b = PathBuilder::new(Point3::new(e2.x, e2.y, p.clearance_z));
        b.push(MoveKind::Feed, Point3::new(e2.x, e2.y, 0.0), Some(p.feed));
        b.push(MoveKind::Feed, Point3::new(a.x, a.y, 0.0), Some(p.feed));
        b.push(MoveKind::Feed, Point3::new(a.x, a.y, -2.0), Some(p.feed));
        assert!(lifted_dive(&mut b, &p, e2, -2.0, 1.0, None, None));
        assert!(!b.notes().iter().any(|n| n.starts_with(KEEP_DOWN_DIVE_REFUSAL)), "the column is open");
        let of = |across: bool| {
            let is = move |m: &&crate::cl::Move| m.kind == MoveKind::Rapid && ((m.from.x - m.to.x).abs() > 1e-6) == across;
            b.moves().iter().filter(is).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min)
        };
        let fed = b.moves().iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
        (of(true), of(false), fed)
    };
    // Plunge height 2: over the stock by that much. The rapid down ends under
    // the stock top, so the application reads the stock there (#1559).
    let (across, down, _) = rapids(None, false);
    assert!((across - 7.0).abs() < 1e-9 && down < 5.0, "across at {across}, down to {down}");
    // Both values: as before, a feed up to the retract plane and a rapid from there.
    let (across, _, fed) = rapids(Some(5.0), false);
    assert!((across - 7.0).abs() < 1e-9 && fed == 1.0, "across at {across}, fed up to {fed}");
    // A tilted frame does not plan again: its rapid down stops over the stock.
    let (across, down, _) = rapids(None, true);
    assert!((across - 7.0).abs() < 1e-9 && down >= 5.0, "tilted: across at {across}, down to {down}");
}
