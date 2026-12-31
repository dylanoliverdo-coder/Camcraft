//! #8648: what the lift beside the tabbed levels must not take away. The path
//! without the lift comes first: its feeds, its tab rides and its refusals
//! stay, and the lift only raises the rapids across.
//!
//! Gate map (#8648): covers camcraft_motion::machining2d (contour, contour_avoid, tab_lift).
//! Provenance: our own plane rule and inputs; no vendor material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, cube};
use camcraft_motion::links::{FeedStart, Link};
use camcraft_motion::machining2d::{ContourParams, Lead, TabLift, contour, contour_avoid};
use camcraft_motion::verify::AvoidItem;

use super::contour_tab_rule_plane::{BOTTOM, PLUNGE, TAB, across, params, plate};

/// Two squares with a side of 30, the second at `x`.
fn pair(x: f64) -> Region {
    let sq = |x: f64| Loop::new([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)].map(|(a, b)| Point2::new(x + a, b)).to_vec()).unwrap();
    Region::new(vec![sq(0.0), sq(x)]).unwrap()
}

fn plain() -> ContourParams {
    params(Link::Retract, None, 3.5, 0.0, FeedStart::Auto)
}

fn rapid_across(m: &Move) -> bool {
    m.kind == MoveKind::Rapid && across(m)
}

/// The rapids across that no cut of a level opened: not the low hop (#3685).
fn traverses(t: &Toolpath) -> Vec<(usize, f64)> {
    let all = t.moves.iter().enumerate().filter(|(_, m)| rapid_across(m) && (m.to.z - (BOTTOM + TAB + 1.0)).abs() > 1e-6);
    all.map(|(i, m)| (i, m.to.z)).collect()
}

/// A piece has no lead-in to drop, and its own lead-out is dropped: the next
/// link of the same level goes over the stock too.
#[test]
fn a_piece_that_drops_only_its_own_lead_out_lifts_the_next_link() {
    let mut p = plain();
    p.lead = Lead::None;
    p.links.pass = Link::Retract;
    p.links.approach.lead_out = Some(Lead::Linear { length: 3.0 });
    let tab_top = BOTTOM + TAB;
    let cut = |m: &&Move| m.kind != MoveKind::Rapid && across(m);
    let mut read = 0;
    // The plate trims the left square or the right one: one of them is cut first.
    for (plate_x, on_left) in [(-9.0, true), (82.0, false)] {
        let t = contour_avoid(&pair(50.0), &p, &plate(plate_x)).unwrap();
        for (i, z) in traverses(&t) {
            let (Some(a), Some(b)) = (t.moves[..i].iter().rev().find(cut), t.moves[i..].iter().find(cut)) else { continue };
            if (a.to.x < 40.0) == on_left && (b.to.x < 40.0) != on_left && a.to.z < tab_top - 1e-6 {
                read += 1;
                assert!(z >= PLUNGE - 1e-6, "plate at {plate_x}: move {i} from the piece to the other ring is at Z {z}");
            }
        }
    }
    assert!(read > 0, "a tabbed piece comes before a ring");
}

/// In a tilted frame the stock is stated by its cap. The rapid down after a
/// raised traverse stops on that cap, and the tool feeds through the rest.
#[test]
fn a_tilted_rapid_down_stops_on_the_cap_of_the_stock() {
    let mut p = plain();
    p.links.pass = Link::Retract;
    p.links.approach.stock_top = Some(4.0);
    p.links.approach.rapid_at_stock_cap = true;
    let t = contour_avoid(&pair(50.0), &p, &plate(82.0)).unwrap();
    let mut read = 0;
    let after_tabs = |i: usize| t.moves[..i].iter().rev().find(|m| m.kind != MoveKind::Rapid && across(m)).is_some_and(|m| m.to.z < BOTTOM + TAB - 1e-6);
    for (i, _) in traverses(&t).into_iter().filter(|&(i, z)| (PLUNGE - 1e-6..20.0).contains(&z) && after_tabs(i)) {
        let low = t.moves[i + 1..].iter().take_while(|m| m.kind == MoveKind::Rapid && !across(m)).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        read += 1;
        assert!(low >= 4.0 - 1e-6, "after move {i} the tool rapids down to Z {low}, the cap is Z 4");
    }
    assert!(read > 0, "raised traverses are read");
}

/// A stated feed start raises the traverse, never the start of the feed.
#[test]
fn the_feed_after_a_lift_starts_where_it_did() {
    let mut p = plain();
    p.links.pass = Link::Retract;
    let a = &mut p.links.approach;
    (a.stock_top, a.material_top, a.feed_start) = (Some(10.0), Some(10.0), FeedStart::AboveMaterial(8.0));
    for (word, t) in [("plain", contour(&pair(50.0), &p).unwrap()), ("item", contour_avoid(&pair(50.0), &p, &plate(82.0)).unwrap())] {
        let lifted: Vec<usize> = traverses(&t).into_iter().filter(|&(_, z)| (z - 18.0).abs() < 1e-6).map(|(i, _)| i).collect();
        assert!(!lifted.is_empty(), "{word}: the plane is the stated start");
        for i in lifted {
            let from = t.moves[i + 1..].iter().find(|m| m.kind != MoveKind::Rapid).map_or(f64::INFINITY, |m| m.from.z);
            assert!(from <= 10.0 + PLUNGE + 1e-6, "{word}: after move {i} the feed starts at Z {from}");
        }
    }
}

/// The ride over a tab stands over the retract plane here, so the tool hops.
/// The plane of the lift is no reason to ride.
#[test]
fn a_tab_ride_over_the_retract_plane_stays_a_hop() {
    let mut p = plain();
    (p.top_z, p.retract_z, p.clearance_z, p.bottom_z) = (0.0, 0.0, 10.0, -5.0);
    (p.tab_height, p.stepdown) = (4.98, 2.5);
    (p.links.pass, p.links.approach.plunge_height) = (Link::Retract, 2.0);
    let t = contour(&pair(50.0), &p).unwrap();
    let rides: Vec<_> = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && across(m) && m.to.z > 0.0).collect();
    assert!(rides.is_empty(), "the tool feeds over a tab: {rides:?}");
    assert!(t.moves.iter().any(|m| rapid_across(m) && (m.to.z - 2.0).abs() < 1e-6), "the hops are raised");
}

/// The link between the squares meets a wall at the retract plane, and the
/// holder meets a post beside the end of the link when the tool goes up over
/// the wall with the gap: the contour is refused. The plane of the lift clears
/// both, and it does not end the refusal.
#[test]
fn the_lift_ends_no_refusal_beside_items() {
    let block = |x: (f64, f64), y: (f64, f64), z: (f64, f64)| {
        let tris: Vec<Triangle> = cube(Point3::new(x.0, y.0, z.0), Point3::new(x.1, y.1, z.1)).facets.to_vec();
        AvoidItem { label: "block".into(), tris, edges: vec![] }
    };
    let (wall, post) = (block((63.0, 65.0), (-60.0, 90.0), (-12.0, 3.9)), block((14.5, 15.5), (29.5, 30.5), (81.2, 84.0)));
    let mut spec = plate(0.0);
    let mut p = plain();
    p.links.pass = Link::Retract;
    for (items, refused) in [(vec![wall.clone()], false), (vec![post.clone()], false), (vec![wall, post], true)] {
        spec.items = items;
        let t = contour_avoid(&pair(100.0), &p, &spec);
        assert_eq!(t.is_err(), refused, "{} items: {:?}", spec.items.len(), t.map(|t| t.notes));
    }
}

/// A caller that lays its own links between the path and the lift asks for the
/// path without the lift, and raises it to the same path.
#[test]
fn a_caller_can_raise_the_path_itself() {
    let mut p = plain();
    p.links.pass = Link::Retract;
    let whole = contour(&pair(50.0), &p).unwrap();
    p.links.approach.tab_lift_held = Some((0, None));
    let mut held = contour(&pair(50.0), &p).unwrap();
    assert_ne!(held, whole, "no lift yet");
    let lift = TabLift::new((p.clearance_z, p.retract_z), (p.top_z, p.bottom_z), (p.tab_count, p.tab_height), p.plunge_feed, &p.links.approach).unwrap();
    lift.raise(&mut held, |_| false);
    assert_eq!(held, whole);
}

/// A beam over the middle of the link, 1.01 mm over the raised holder: over the
/// clearance, and under the gap of the links over the items. The rapid stays.
#[test]
fn a_raised_rapid_keeps_the_gap_of_the_links_over_items() {
    let mut p = plain();
    p.links.pass = Link::Retract;
    // The holder ends 75 mm over the tip.
    for (over, raised) in [(1.01, false), (1.05, true)] {
        let lo = PLUNGE + 75.0 + over;
        let mut spec = plate(0.0);
        let tris: Vec<Triangle> = cube(Point3::new(64.0, -20.0, lo), Point3::new(66.0, 50.0, lo + 3.0)).facets.to_vec();
        spec.items = vec![AvoidItem { label: "beam".into(), tris, edges: vec![] }];
        let t = contour_avoid(&pair(100.0), &p, &spec).unwrap();
        let under: Vec<f64> = t.moves.iter().filter(|m| rapid_across(m) && m.from.x.min(m.to.x) < 64.0 && m.from.x.max(m.to.x) > 66.0).map(|m| m.to.z).collect();
        assert!(!under.is_empty() && under.iter().any(|z| (z - PLUNGE).abs() < 1e-6) == raised, "{over} over the holder: {under:?}");
    }
}
