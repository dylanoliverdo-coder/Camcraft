//! #3325 (the 2D Offset slice of #1448): the start and exit picks on the
//! Offset's rings. A 40 x 30 pocket, a tool of radius 4 and a step of 4:
//! the cutter-centre area is x 4..36, y 4..26, the core ring (cut first
//! under Pass starts at Auto) is x 12..28, y 12..18 and the wall ring is
//! cut last. A pick that the rings or the entry cannot hold is refused by
//! name.
//!
//! Gate map: covers camcraft_motion::machining2d (offset_picks, air_entry, pocket,
//! pocket_emit, pocket_avoid, pass_start) and
//! camcraft_motion::machining3d (level_seam).
//! Provenance: first principles - hand-computed rectangle offsets; no
//! vendor material consulted.

use crate::common::shape_mask::{CutDepth, MaskSpec, ShapeMask};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{
    CornerRelief, GenError, OFFSET_PICK_Z_UNREAD, PassStart, PocketParams, PocketStrategy, StartSide, offset_picked_on,
    pocket_picked_on, pocket_started_on,
};
use camcraft_motion::machining3d::LevelSeam;

fn pocket() -> Region {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 30.0), Point2::new(0.0, 30.0)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

fn params(entry: Entry3D) -> PocketParams {
    PocketParams {
        tool_diameter: 8.0,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: Some(2.0),
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Waterline,
        entry,
        helix_radius: 1.5,
        optimal_load: 0.25,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

type Pick = Option<(f64, f64)>;

fn seam(start: Pick, exit: Pick) -> LevelSeam {
    let p = |(x, y)| Point2::new(x, y);
    LevelSeam { start: start.map(p), exit: exit.map(p), z_unread: false, kind: "2D Offset" }
}

fn cut(entry: Entry3D, side: PassStart, s: &LevelSeam) -> Result<Toolpath, GenError> {
    offset_picked_on(&pocket(), &params(entry), None, &CornerRelief::default(), &StartSide::from(side), s)
}

fn near(p: camcraft_motion::geometry::Point3, x: f64, y: f64) -> bool {
    (p.x - x).abs() < 2e-3 && (p.y - y).abs() < 2e-3
}

/// Where each level's plunge lands.
fn plunges(t: &Toolpath, z: f64) -> Option<camcraft_motion::geometry::Point3> {
    t.moves.iter().find(|m| m.kind == MoveKind::Plunge && (m.to.z - z).abs() < 1e-6).map(|m| m.to)
}

/// The end of the last flat cut.
fn last_cut(t: &Toolpath) -> camcraft_motion::geometry::Point3 {
    t.moves
        .iter()
        .rev()
        .find(|m| m.feed.is_some() && (m.from.z - m.to.z).abs() < 1e-6)
        .map(|m| m.to)
        .expect("a cut")
}

/// The swept disc stays in the pocket and leaves no more at the floor
/// than the automatic path does (the four inside corners).
fn clean(name: &str, side: PassStart, entry: Entry3D, t: &Toolpath) {
    let region = pocket();
    let left = |path: &Toolpath| {
        let mask = ShapeMask::evaluate(&MaskSpec {
            name,
            expected: &region,
            path,
            tool_diameter: 8.0,
            cell: 0.1,
            depth: CutDepth::NearZ { z: -4.0, tol: 1e-3 },
            diff_dir: None,
        })
        .expect("mask");
        mask.assert_no_overcut();
        mask.metrics().uncut_area
    };
    let auto = cut(entry, side, &LevelSeam::default()).expect("automatic");
    let (picked, auto) = (left(t), left(&auto));
    assert!(picked <= auto + 0.05, "{name}: the picks leave {picked:.3} mm2, the automatic path {auto:.3}");
}

#[test]
fn each_level_descends_at_the_start_and_the_cut_ends_at_the_exit() {
    let t = cut(Entry3D::Plunge, PassStart::Auto, &seam(Some((20.0, 11.0)), Some((37.0, 15.0)))).expect("picked");
    for z in [-2.0, -4.0] {
        let d = plunges(&t, z);
        assert!(d.is_some_and(|d| near(d, 20.0, 12.0)), "Z {z}: the level descends at the start: {d:?}");
    }
    assert!(near(last_cut(&t), 36.0, 15.0), "the cut ends at the exit: {:?}", last_cut(&t));
    clean("offset_picks_auto", PassStart::Auto, Entry3D::Plunge, &t);
}

#[test]
fn a_helix_entry_goes_down_beside_the_start() {
    let t = cut(Entry3D::Helix, PassStart::Auto, &seam(Some((20.0, 12.0)), None)).expect("picked");
    clean("offset_picks_helix", PassStart::Auto, Entry3D::Helix, &t);
}

#[test]
fn outside_takes_a_start_on_the_wall_ring() {
    let t = cut(Entry3D::Plunge, PassStart::Outside, &seam(Some((4.0, 20.0)), None)).expect("picked");
    // The entry rule dives beside the wall and links onto the ring at the
    // pick.
    for z in [-2.0, -4.0] {
        let k = t.moves.iter().position(|m| m.kind == MoveKind::Plunge && (m.to.z - z).abs() < 1e-6).expect("a plunge");
        let on = t.moves[k + 1].to;
        assert!(near(on, 4.0, 20.0), "Z {z}: the wall ring is joined at the pick: {on:?}");
    }
    clean("offset_picks_outside", PassStart::Outside, Entry3D::Plunge, &t);
}

#[test]
fn no_pick_is_the_automatic_path() {
    for side in [PassStart::Auto, PassStart::Inside, PassStart::Outside] {
        let auto = pocket_started_on(&pocket(), &params(Entry3D::Helix), &[], &CornerRelief::default(), &StartSide::from(side))
            .expect("automatic");
        assert_eq!(cut(Entry3D::Helix, side, &LevelSeam::default()).expect("no pick"), auto, "{side:?}");
    }
}

#[test]
fn an_impossible_pick_is_refused_by_name() {
    let refusal = |s: Pick, e: Pick| cut(Entry3D::Plunge, PassStart::Auto, &seam(s, e)).err().map(|e| e.to_string()).unwrap_or_default();
    // (0, 0) is 17 mm from the core ring: farther than 1.5 diameters.
    let why = refusal(Some((0.0, 0.0)), None);
    assert!(why.contains("start point (0.000, 0.000)") && why.contains("first ring of the 2D Offset"), "{why}");
    let why = refusal(None, Some((80.0, 15.0)));
    assert!(why.contains("exit point (80.000, 15.000)") && why.contains("last pass"), "{why}");
}

#[test]
fn a_stated_z_is_named_as_not_read() {
    let mut s = seam(Some((20.0, 12.0)), None);
    s.z_unread = true;
    let t = cut(Entry3D::Plunge, PassStart::Auto, &s).expect("picked");
    assert!(t.notes.iter().any(|n| n == OFFSET_PICK_Z_UNREAD), "{:?}", t.notes);
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// Stock box round a square part. The band is the box grown by the tool
/// radius, less the part: the 2D Offset's Outside area.
fn band_around_part() -> (Region, Region) {
    let part = rect(-5.0, -5.0, 5.0, 5.0);
    let stock = rect(-20.0, -20.0, 20.0, 20.0);
    let band = stock.offset(4.0).and_then(|s| s.difference(&part)).expect("band");
    (stock, band)
}

/// The first flat arc at `z` (the Arc entry onto the ring) and the plunge
/// that reaches that plane.
fn arc_and_plunge(t: &Toolpath, z: f64) -> (camcraft_motion::geometry::Point3, camcraft_motion::geometry::Point3) {
    let arc = t
        .moves
        .iter()
        .find(|m| m.arc.is_some() && (m.from.z - m.to.z).abs() < 1e-6 && (m.to.z - z).abs() < 1e-6)
        .expect("a flat arc");
    let plunge = t.moves.iter().find(|m| m.kind == MoveKind::Plunge && (m.to.z - z).abs() < 1e-6).expect("a plunge");
    (arc.to, plunge.to)
}

/// #3325: Outside + Arc plunges in air off the stock, then the arc joins
/// the outer ring. A start pick on that join keeps the arc, including when
/// the plunge itself is farther than 1.5 diameters from the join.
#[test]
fn outside_arc_joins_the_outer_ring_at_the_start_pick() {
    let (stock, band) = band_around_part();
    let side = StartSide { start: PassStart::Outside, stock: Some(stock), around_part: true };
    let mut p = params(Entry3D::Arc);
    // Radius 0 is the tool diameter. Radius 10 posts a quarter-turn whose
    // chord is 14.1 mm, past the 12 mm reach, so the plunge cannot be what
    // the pick is measured against.
    for radius in [0.0, 10.0] {
        p.links.approach.arc_radius = radius;
        let auto = offset_picked_on(&band, &p, None, &CornerRelief::default(), &side, &LevelSeam::default())
            .unwrap_or_else(|e| panic!("radius {radius}: {e}"));
        let (join, plunge) = arc_and_plunge(&auto, -2.0);
        let away = (plunge.x - join.x).hypot(plunge.y - join.y);
        if radius == 10.0 {
            assert!(away > 12.0, "radius 10: the plunge is {away:.3} mm from the join, not past the 12 mm reach");
        }
        let t = offset_picked_on(&band, &p, None, &CornerRelief::default(), &side, &seam(Some((join.x, join.y)), None))
            .unwrap_or_else(|e| panic!("radius {radius}: a start on the join ({:.3}, {:.3}) must stand: {e}", join.x, join.y));
        for z in [-2.0, -4.0] {
            let (again, _) = arc_and_plunge(&t, z);
            assert!(near(again, join.x, join.y), "radius {radius} Z {z}: the arc joins the pick: {again:?}");
        }
    }
}

/// A closed pocket shaped as a teardrop 100 mm long (radius 4.4 at one
/// end, 3.25 at the other): one ring for a 6 mm mill, and a tip that is
/// too narrow for the Arc entry's lead.
fn teardrop() -> Region {
    let (xl, rl, xr, rr) = (-55.0_f64, 4.4_f64, 45.0_f64, 3.25_f64);
    let tangent = ((rl - rr) / (xr - xl)).acos();
    let arc = |cx: f64, r: f64, a0: f64, a1: f64| {
        (0..=64).map(move |k| {
            let a = a0 + (a1 - a0) * f64::from(k) / 64.0;
            Point2::new(cx + r * a.cos(), r * a.sin())
        })
    };
    let tau = std::f64::consts::TAU;
    let pts = arc(xr, rr, -tangent, tangent).chain(arc(xl, rl, tangent, tau - tangent)).collect();
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// #3325: where the Arc entry's lead has no room, an axial dive into the
/// stock stands in for it. A flat link and then the ring's own first arc
/// follow that dive, the same moves as an air entry posts. The dive is far
/// from the start pick, so the pick is refused, under Arc as under Plunge,
/// with and without "Do not touch" parts.
#[test]
fn a_far_dive_that_stands_in_for_the_arc_is_refused() {
    let far = super::contour_band_order_ridge::far_item();
    for entry in [Entry3D::Plunge, Entry3D::Arc] {
        let p = PocketParams { tool_diameter: 6.0, stepover: 2.9, bottom_z: -5.0, stepdown: 5.0, ..params(entry) };
        let pick = seam(Some((44.946, -0.25)), None).with_kind("2D Pocket");
        let side = StartSide::from(PassStart::Auto);
        for avoid in [None, Some(&far)] {
            let cut = |s: &LevelSeam| pocket_picked_on(&teardrop(), &p, &[], avoid, &CornerRelief::default(), &side, s);
            let auto = cut(&LevelSeam::default());
            assert!(auto.is_ok(), "{entry:?}: the pocket cuts without a pick: {auto:?}");
            let e = cut(&pick).err().map(|e| e.to_string());
            assert!(
                e.as_deref().is_some_and(|w| w.contains("start point (44.946, -0.250)") && w.contains("the entry rule at Z -5.000")),
                "{entry:?}, avoid {}: the far dive is refused by name: {e:?}",
                avoid.is_some()
            );
        }
    }
}
