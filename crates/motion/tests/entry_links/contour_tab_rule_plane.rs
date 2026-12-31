//! #8648: the plane of the traverse after a tabbed level dropped its lead-out.
//! It is the plane of the level link, or the plunge height over the top of the
//! stock where that is higher, never over clearance. The rule holds for each
//! way to the next cut and in the two emitters. The shape of the entry stays.
//!
//! Gate map (#8648): covers camcraft_motion::machining2d (contour, contour_avoid, tab_lift).
//! Provenance: our own plane rule and inputs; no vendor material consulted.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{FeedStart, Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, TAB_LEAD_OUT, contour, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use super::contour_band_order_ridge as band;
use camcraft_motion::verify::{AVOID_LINK_GAP, AVOID_PAD, AvoidItem, AvoidSpec, Cutter};

const CLEAR: f64 = 25.0;
const RETRACT: f64 = 2.0;
pub(super) const PLUNGE: f64 = 5.0;
pub(super) const TAB: f64 = 2.0;
pub(super) const BOTTOM: f64 = -9.0;

fn squares() -> Region {
    let sq = |x: f64| Loop::new([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)].map(|(a, b)| Point2::new(x + a, b)).to_vec()).unwrap();
    Region::new(vec![sq(0.0), sq(50.0)]).unwrap()
}

/// Stock `carried` over Top Z 0. The application states the material's top
/// only where the stock is higher than the plunge height.
pub(super) fn params(level: Link, transition: Option<Entry3D>, stepdown: f64, carried: f64, feed_start: FeedStart) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: CLEAR,
        retract_z: RETRACT,
        top_z: 0.0,
        bottom_z: BOTTOM,
        stepdown,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 1.5 },
        tolerance: 0.01,
        tab_count: 2,
        tab_width: 4.0,
        tab_height: TAB,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            level,
            transition,
            ramp_angle: 20.0,
            approach: Approach {
                stock_top: (carried > 0.0).then_some(carried),
                material_top: (carried > PLUNGE).then_some(carried),
                plunge_height: PLUNGE,
                feed_start,
                center_cutting: true,
                tool_flute: 25.0,
                ..Approach::DEFAULT
            },
            ..Links::PLANAR
        },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// A "Do not touch" plate that stands across the ring's right side at `x`.
pub(super) fn plate(x: f64) -> AvoidSpec {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 25.0, shank_radius: 3.0, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 };
    let tri = Triangle::new(Point3::new(x, 10.0, -12.0), Point3::new(x, 20.0, -12.0), Point3::new(x + 7.0, 15.0, 4.0));
    AvoidSpec { items: vec![AvoidItem { label: "plate".into(), tris: vec![tri], edges: vec![] }], cutter: Cutter::flat(&tool), clearance: 1.0 }
}

fn paths(p: &ContourParams) -> [(&'static str, Toolpath); 4] {
    let reg = squares();
    let trimmed = |x: f64| {
        let t = contour_avoid(&reg, p, &plate(x)).unwrap();
        assert!(p.side == Side::Inside || t.notes.iter().any(|n| n.contains("trimmed blocked contour")), "the plate trims a square: {:?}", t.notes);
        t
    };
    [("plain", contour(&reg, p).unwrap()), ("far item", contour_avoid(&reg, p, &plate(300.0)).unwrap()), ("right", trimmed(82.0)), ("left", trimmed(-9.0))]
}

pub(super) fn across(m: &Move) -> bool {
    (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
}

/// The planes of the rapids across that leave a tabbed level, and of those
/// that go to a piece of one beside the plate, which has no lead. The hop at one
/// millimetre over a tab, along the cuts of the levels above, is its own law
/// (#3685) and does not count.
fn planes_after_tabs(word: &str, t: &Toolpath) -> Vec<(usize, f64)> {
    let tab_top = BOTTOM + TAB;
    let to_piece = |i: usize| {
        let cut = t.moves[i..].iter().find(|m| m.kind != MoveKind::Rapid && across(m));
        cut.is_some_and(|m| m.to.z < tab_top - 1e-6 && (word == "right" && m.to.x > 40.0 || word == "left" && m.to.x < 40.0))
    };
    let mut tabbed = false;
    let mut out = Vec::new();
    for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| across(m)) {
        if m.kind != MoveKind::Rapid {
            tabbed = m.to.z < tab_top - 1e-6;
        } else if (tabbed || to_piece(i)) && (m.to.z - (tab_top + 1.0)).abs() > 1e-6 {
            out.push((i, m.from.z.min(m.to.z)));
        }
    }
    out
}

fn sweep(mut each: impl FnMut(&str, &ContourParams, &str, &Toolpath)) {
    for level in [Link::Retract, Link::Clearance, Link::Auto, Link::KeepDown] {
        for transition in [None, Some(Entry3D::Arc), Some(Entry3D::Ramp)] {
            for (stepdown, carried) in [(3.5, 0.0), (1.4, 1.5), (3.5, 1.5), (3.5, 7.0)] {
                for feed_start in [FeedStart::Auto, FeedStart::AboveMaterial(0.4)] {
                    let p = params(level, transition, stepdown, carried, feed_start);
                    for (word, t) in paths(&p) {
                        each(&format!("{level:?} {transition:?} step {stepdown} stock {carried} {feed_start:?} {word}"), &p, word, &t);
                    }
                }
            }
        }
    }
}

/// Also where the stock is lower than the retract plane, and where a stated
/// feed start is lower than the plunge height.
#[test]
fn a_traverse_after_a_dropped_lead_keeps_the_plunge_height_over_the_stock() {
    let mut read = std::collections::BTreeMap::new();
    let mut bad = Vec::new();
    sweep(|label, p, word, t| {
        assert!(t.notes.iter().any(|n| n == TAB_LEAD_OUT), "{label}: a lead-out is dropped");
        let rule = (p.links.approach.material_top.unwrap_or(p.top_z) + PLUNGE).min(CLEAR);
        for (i, z) in planes_after_tabs(word, t) {
            *read.entry(word.to_string()).or_insert(0) += 1;
            if z < rule - 1e-6 {
                bad.push(format!("{label}: move {i} at Z {z}, the rule is Z {rule}"));
            }
        }
    });
    assert!(bad.is_empty(), "{} traverses are low: {:#?}", bad.len(), &bad[..bad.len().min(12)]);
    assert!(read.len() == 4 && read.values().all(|&n| n > 100), "each emitter is read: {read:?}");
}

/// The lift moves the traverse, not the entry: the first arc onto the second
/// square starts at the retract plane, as after a whole level. Under stock over
/// Top Z the first level is at Top Z, and only that plane holds its arc down.
#[test]
fn the_wall_arc_after_a_dropped_lead_starts_where_it_did() {
    let mut arcs = 0;
    sweep(|label, p, _, t| {
        if p.links.transition != Some(Entry3D::Arc) || p.stepdown < 3.0 || p.links.approach.material_top.is_some() {
            return;
        }
        for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid && across(m) && m.to.z < m.from.z) {
            arcs += 1;
            assert!(m.from.z <= RETRACT + 1e-6, "{label}: a cut across starts at Z {}", m.from.z);
        }
    });
    assert!(arcs > 100, "the arcs are read: {arcs}");
}

/// The application finds stock that stands over Top Z by a rapid down into
/// it, and generates the path again with the top of that stock. So a lifted
/// traverse comes down to the retract plane before the feed: a higher stop
/// hides stock that is lower than the plunge height, and the other traverses
/// of the path then stay under it. A ramp starts on its own plane.
#[test]
fn a_lifted_traverse_comes_down_to_the_retract_plane() {
    let mut lifted = 0;
    sweep(|label, p, _, t| {
        if p.links.approach.material_top.is_some() || p.links.transition == Some(Entry3D::Ramp) {
            return;
        }
        for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid && across(m) && m.to.z > RETRACT + 1e-6 && m.to.z < CLEAR) {
            lifted += usize::from((m.to.z - PLUNGE).abs() < 1e-6);
            let stop = t.moves[i + 1..].iter().find(|m| m.kind != MoveKind::Rapid).map_or(f64::INFINITY, |m| m.from.z);
            assert!(stop <= RETRACT + 1e-6, "{label}: after the traverse {i} at Z {} the feed starts at Z {stop}", m.to.z);
        }
    });
    assert!(lifted > 100, "lifted traverses are read: {lifted}");
}

/// Stock over the retract plane and lower than the plunge height is not in
/// `material_top`. The wall arc reads it from `stock_top` and crosses at the
/// plunge height over it. The lift stands between the two planes: it must not
/// take the place of the higher one.
#[test]
fn the_lift_never_lowers_the_traverse_to_a_wall_arc() {
    let (stock, tab_top) = (4.0, BOTTOM + TAB);
    let p = params(Link::KeepDown, Some(Entry3D::Arc), 3.5, stock, FeedStart::Auto);
    for (word, t) in paths(&p).into_iter().take(2) {
        let to_whole = |i: usize| t.moves[i..].iter().find(|m| m.kind != MoveKind::Rapid && across(m)).is_some_and(|m| m.to.z > tab_top + 1e-6);
        let planes: Vec<f64> = planes_after_tabs(word, &t).into_iter().filter(|&(i, _)| to_whole(i)).map(|(_, z)| z).collect();
        assert!(!planes.is_empty(), "{word}: the second square starts after a tabbed level");
        assert!(planes.iter().all(|&z| z >= stock + PLUNGE - 1e-6), "{word}: the traverse to the arc is at {planes:?}");
    }
}

/// A retract plane over the plunge height stays, and no lift goes over clearance.
#[test]
fn the_lift_stays_between_the_level_plane_and_clearance() {
    for level in [Link::Retract, Link::KeepDown] {
        for transition in [None, Some(Entry3D::Arc)] {
            let mut high = params(level, transition, 3.5, 0.0, FeedStart::Auto);
            high.retract_z = 8.0;
            let mut low = params(level, transition, 3.5, 0.0, FeedStart::Auto);
            low.clearance_z = 4.0;
            for ((word, a), (_, b)) in paths(&high).into_iter().zip(paths(&low)) {
                let planes = planes_after_tabs(word, &a);
                assert!(!planes.is_empty() && planes.iter().all(|&(_, z)| z >= 8.0 - 1e-6), "{word} {level:?} {transition:?}: under the retract plane {planes:?}");
                if matches!(word, "right" | "left") {
                    continue; // a rapid that meets the plate goes over it, also over clearance
                }
                let top = b.moves.iter().filter(|m| across(m)).map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
                assert!((top - 4.0).abs() < 1e-6, "{word} {level:?} {transition:?}: the highest move is at Z {top}");
            }
        }
    }
}

/// Without the lift, the hop beside this block meets it at the retract plane
/// and goes over it with the link gap. The lifted plane clears the block with
/// less than that gap: it keeps the gap too.
#[test]
fn a_lifted_hop_beside_an_item_keeps_the_link_gap() {
    let reg = Region::new(vec![Loop::new([(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).unwrap()]).unwrap();
    let c = |x: f64, y: f64, z: f64| Point3::new(41.0 + 4.0 * x, 18.0 + 4.0 * y, -12.0 + 16.0 * z);
    let quads = [[(0., 0., 0.), (0., 1., 0.), (1., 1., 0.), (1., 0., 0.)], [(0., 0., 1.), (1., 0., 1.), (1., 1., 1.), (0., 1., 1.)], [(0., 0., 0.), (1., 0., 0.), (1., 0., 1.), (0., 0., 1.)],
        [(1., 0., 0.), (1., 1., 0.), (1., 1., 1.), (1., 0., 1.)], [(1., 1., 0.), (0., 1., 0.), (0., 1., 1.), (1., 1., 1.)], [(0., 1., 0.), (0., 0., 0.), (0., 0., 1.), (0., 1., 1.)]];
    let tris = quads.iter().flat_map(|q| {
        let v = q.map(|(x, y, z)| c(x, y, z));
        [Triangle::new(v[0], v[1], v[2]), Triangle::new(v[0], v[2], v[3])]
    });
    let mut spec = plate(0.0);
    spec.items = vec![AvoidItem { label: "block".into(), tris: tris.collect(), edges: vec![] }];
    let mut p = params(Link::Retract, None, 3.5, 0.0, FeedStart::Auto);
    p.side = Side::Inside;
    let t = contour_avoid(&reg, &p, &spec).unwrap();
    let beside: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Rapid && across(m) && m.from.x > 36.0 && m.to.x > 36.0).map(|m| m.to.z).collect();
    let gap = 4.0 + 1.0 + AVOID_PAD + AVOID_LINK_GAP;
    assert!(!beside.is_empty() && beside.iter().all(|&z| z >= gap - 1e-6), "hops beside the block at {beside:?}, the gap is Z {gap}");
}

/// Each traverse that is not the low hop over a tab, with its plane and the
/// height where the feed after it starts.
fn starts(t: &Toolpath) -> Vec<(usize, f64, f64)> {
    let cross = t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid && across(m) && m.to.z > BOTTOM + TAB + 1.0 + 1e-6);
    cross.map(|(i, m)| (i, m.to.z, t.moves[i + 1..].iter().find(|m| m.kind != MoveKind::Rapid).map_or(f64::INFINITY, |m| m.from.z))).collect()
}

/// A feed start over the retract plane lifts the traverse, and the feed still
/// starts at the retract plane: on each side, for the dive and the ring link.
#[test]
fn a_high_feed_start_does_not_hold_the_tool_up() {
    for side in [Side::Outside, Side::Inside] {
        let mut p = params(Link::Retract, None, 3.5, 0.0, FeedStart::AboveMaterial(3.0));
        p.side = side;
        for (word, t) in paths(&p).into_iter().take(2) {
            let lifted: Vec<_> = starts(&t).into_iter().filter(|&(_, z, _)| (z - PLUNGE).abs() < 1e-6).collect();
            assert!(!lifted.is_empty() && lifted.iter().all(|&(_, _, from)| from <= RETRACT + 1e-6), "{word} {side:?}: {lifted:?}");
        }
    }
}

/// Under stock that is stated over the retract plane, the rapid down stops on
/// that stock: not in it, and not at the plunge height over it.
#[test]
fn the_rapid_down_stops_on_the_stated_stock() {
    for level in [Link::Retract, Link::KeepDown] {
        let p = params(level, None, 3.5, 7.0, FeedStart::Auto);
        for (word, t) in paths(&p).into_iter().take(2) {
            let all = starts(&t);
            assert!(all.len() >= 5 && all.iter().all(|&(_, _, from)| (from - 7.0).abs() < 1e-6), "{word} {level:?}: {all:?}");
        }
    }
}

/// Beside an item, a depth band goes on from the band before it: its first
/// ring, at Top Z, can come after a tabbed level. The passes that open its
/// leads are reached over the same plane.
#[test]
fn a_later_band_after_a_tabbed_one_keeps_the_plunge_height() {
    let mut read = 0;
    for tab_height in [9.0, 12.0, 25.0] {
        for transition in [None, Some(Entry3D::Ramp)] {
            for stepdown in [1.4, 2.6] {
                let mut p = ContourParams { tab_count: 2, tab_height, stepdown, ..band::params(0.0, Link::Retract, transition) };
                (p.links.level, p.retract_z) = (Link::Retract, band::TOP + 2.0);
                let a = &mut p.links.approach;
                (a.stock_top, a.plunge_height) = (Some(band::TOP + 1.5), PLUNGE);
                let [_, (_, t)] = band::paths(-50.0, 0.0, &p);
                for (i, m) in t.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Rapid && across(m)) {
                    let cut = |m: &&Move| m.kind != MoveKind::Rapid && across(m);
                    let (Some(a), Some(b)) = (t.moves[..i].iter().rev().find(cut), t.moves[i..].iter().find(cut)) else { continue };
                    if a.to.z < tab_height - 1e-6 && b.to.z > tab_height - 1e-6 && t.notes.iter().any(|n| n == TAB_LEAD_OUT) {
                        read += 1;
                        assert!(m.to.z >= band::TOP + PLUNGE - 1e-6, "tab {tab_height} {transition:?} step {stepdown}: move {i} at Z {}", m.to.z);
                    }
                }
            }
        }
    }
    assert!(read > 0, "a band starts after a tabbed level");
}
