//! The start offset of the automatic tabs (#5318): the tabs move that
//! many mm along each ring and wrap, the count stays, each tab still
//! keeps clear of the sharp corners and the manual tabs, the spacing
//! bound still holds, a hole an override names moves too, 0 lays every
//! tab where it always lay, and a bad offset is refused by name.

use super::super::arclen::ArcRing;
use super::super::nest::{self, Contour};
use super::super::ring::{dist, kerf_ring};
use super::super::tabs::{lay, AutoTabs, Gap, SheetTabs, TabOverride, MAX_START_OFFSET};
use super::super::Voice;
use super::{longest_stretch, sharp_corners};
use crate::cl::ContourRole;
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;

const V: Voice = Voice::PLASMA;
/// The kerf radius of every test, mm.
const R: f64 = 0.5;
/// Half a 4 mm tab's gap: half the width and the kerf radius.
const H: f64 = 2.0 + R;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// A 100 x 60 plate with a 20 x 20 hole.
fn plate() -> Vec<Loop> {
    vec![rect(0.0, 0.0, 100.0, 60.0), rect(40.0, 20.0, 60.0, 40.0)]
}

fn auto(a: AutoTabs, off: f64) -> SheetTabs {
    SheetTabs { width: 4.0, auto: Some(a), start_offset: off, ..SheetTabs::default() }
}

/// The contours, their kerf rings (`None`: an open run) and the gaps.
type Laid = (Vec<Contour>, Vec<Option<Vec<Point2>>>, Vec<Vec<Gap>>);

/// Lay `t` on `loops`.
fn laid(loops: &[Loop], t: &SheetTabs) -> Result<Laid, GenError> {
    t.door(V)?;
    let part = Region::new(loops.to_vec()).unwrap();
    let cs = nest::contours(loops, &[], &part, V)?;
    let rings: Vec<Option<Vec<Point2>>> = cs.iter().map(|c| kerf_ring(c, R, "contour", V).ok()).collect();
    let gaps = lay(t, &cs, &rings, R, &|k| format!("contour C{k}"), V)?;
    Ok((cs, rings, gaps))
}

fn role(cs: &[Contour], r: ContourRole) -> usize {
    cs.iter().position(|c| c.role == r).unwrap()
}

fn near(a: Point2, x: f64, y: f64) -> bool {
    dist(a, Point2::new(x, y)) <= 0.05
}

#[test]
fn a_start_offset_moves_every_automatic_tab_that_far_along_the_ring() {
    // Offset 0: the four mid-edges. Offset 10: each 10 mm on, counter-
    // clockwise along the kerf ring (+X on the bottom edge, +Y on the
    // right, -X on the top, -Y on the left).
    for (off, want) in [
        (0.0, [(50.0, -0.5), (100.5, 30.0), (50.0, 60.5), (-0.5, 30.0)]),
        (10.0, [(60.0, -0.5), (100.5, 40.0), (40.0, 60.5), (-0.5, 20.0)]),
    ] {
        let (cs, _, gaps) = laid(&plate(), &auto(AutoTabs::Count(4), off)).unwrap();
        let outer = &gaps[role(&cs, ContourRole::Outer)];
        assert_eq!(outer.len(), 4, "offset {off}: the count stays: {outer:?}");
        for (x, y) in want {
            assert!(outer.iter().any(|g| near(g.mid, x, y)), "offset {off}: no tab at ({x}, {y}): {outer:?}");
        }
        assert!(gaps[role(&cs, ContourRole::Inner)].is_empty(), "a hole takes no automatic tab");
    }
}

#[test]
fn a_start_offset_wraps_around_the_ring() {
    let (cs, rings, _) = laid(&plate(), &auto(AutoTabs::Count(4), 0.0)).unwrap();
    let k = role(&cs, ContourRole::Outer);
    let len = ArcRing::new(rings[k].as_ref().unwrap()).len;
    let mids = |off: f64| {
        let (_, _, gaps) = laid(&plate(), &auto(AutoTabs::Count(4), off)).unwrap();
        gaps[k].iter().map(|g| g.mid).collect::<Vec<Point2>>()
    };
    // The same places, in any order.
    let same = |a: &[Point2], b: &[Point2]| a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| dist(*p, *q) < 1e-6));
    let ten = mids(10.0);
    for off in [10.0 + len, 10.0 + 3.0 * len] {
        let wrapped = mids(off);
        assert!(same(&ten, &wrapped), "offset {off} is offset 10 once around: {ten:?} vs {wrapped:?}");
    }
    assert!(!same(&ten, &mids(0.0)), "offset 10 moves the tabs");
    // A whole pitch on lays the same four places as none.
    let (none, pitch) = (mids(0.0), mids(len / 4.0));
    assert!(same(&none, &pitch), "{none:?} vs {pitch:?}");
}

#[test]
fn an_offset_of_zero_lays_every_tab_exactly_where_it_always_lay() {
    for a in [AutoTabs::Count(4), AutoTabs::Count(7), AutoTabs::Spacing(50.0), AutoTabs::Spacing(102.0)] {
        let hole = TabOverride { near: Point2::new(40.0, 30.0), auto: Some(AutoTabs::Count(2)) };
        let old = SheetTabs { width: 4.0, auto: Some(a), overrides: vec![hole], ..SheetTabs::default() };
        let new = SheetTabs { start_offset: 0.0, ..old.clone() };
        let (_, _, g0) = laid(&plate(), &old).unwrap();
        let (_, _, g1) = laid(&plate(), &new).unwrap();
        let bits = |g: &[Vec<Gap>]| -> Vec<(u64, u64, u64, u64)> {
            g.iter().flatten().map(|g| (g.lo.to_bits(), g.hi.to_bits(), g.mid.x.to_bits(), g.mid.y.to_bits())).collect()
        };
        assert_eq!(bits(&g0), bits(&g1), "{a:?}: offset 0 is bit for bit the old laying");
    }
}

/// An offset that puts the first tab's ideal place on a corner: the tab
/// still slides clear of every sharp corner, the count stays, and the
/// spacing is still a bound on every stretch.
#[test]
fn an_offset_tab_still_keeps_clear_of_the_corners_and_the_spacing_bound() {
    for off in [47.5, 49.0, 50.0, 128.0, 131.0] {
        let (cs, rings, gaps) = laid(&plate(), &auto(AutoTabs::Count(4), off)).unwrap();
        let corners = sharp_corners(&cs[role(&cs, ContourRole::Outer)].pts);
        assert_eq!(corners.len(), 4);
        let outer = &gaps[role(&cs, ContourRole::Outer)];
        assert_eq!(outer.len(), 4, "offset {off}: {outer:?}");
        for g in outer {
            for q in &corners {
                assert!(dist(g.mid, *q) >= H + 2.0 * R - 1e-9, "offset {off}: {} stands on the corner {q:?}: {:?}", g.name(), g.mid);
            }
        }
        let len = ArcRing::new(rings[role(&cs, ContourRole::Outer)].as_ref().unwrap()).len;
        for s in [100.0, 60.0] {
            let (_, _, gaps) = laid(&plate(), &auto(AutoTabs::Spacing(s), off)).unwrap();
            let outer = &gaps[role(&cs, ContourRole::Outer)];
            let longest = longest_stretch(outer, &[], len);
            assert!(longest <= s + 1e-9, "offset {off}, spacing {s}: a stretch of {longest:.3} mm");
        }
    }
}

/// A manual tab where the offset would lay an automatic one: the
/// automatic tab slides clear of it, as it does with no offset.
#[test]
fn an_offset_tab_still_keeps_clear_of_a_manual_tab() {
    let t = SheetTabs { count: 1, at: vec![Point2::new(60.0, 0.0)], ..auto(AutoTabs::Count(4), 10.0) };
    let (cs, _, gaps) = laid(&plate(), &t).unwrap();
    let outer = &gaps[role(&cs, ContourRole::Outer)];
    assert_eq!(outer.len(), 5, "four automatic and the manual: {outer:?}");
    let manual = outer.iter().find(|g| !g.auto).unwrap();
    assert!(near(manual.mid, 60.0, -0.5), "the manual tab stays where it is stated: {manual:?}");
    for g in outer.iter().filter(|g| g.auto) {
        assert!(dist(g.mid, manual.mid) >= 2.0 * H - 1e-6, "{} meets the manual tab: {:?}", g.name(), g.mid);
    }
}

/// The offset moves the automatic tabs of every contour that takes
/// them: the hole an override names moves as far as the outline.
#[test]
fn a_start_offset_moves_the_tabs_of_a_contour_an_override_names() {
    let hole = TabOverride { near: Point2::new(40.0, 30.0), auto: Some(AutoTabs::Count(2)) };
    let at = |off: f64| {
        let t = SheetTabs { overrides: vec![hole], ..auto(AutoTabs::Count(4), off) };
        let (cs, _, gaps) = laid(&plate(), &t).unwrap();
        gaps[role(&cs, ContourRole::Inner)].clone()
    };
    let (none, five) = (at(0.0), at(5.0));
    assert_eq!((none.len(), five.len()), (2, 2));
    for g in &five {
        let moved = none.iter().map(|g0| dist(g0.mid, g.mid)).fold(f64::INFINITY, f64::min);
        assert!((moved - 5.0).abs() < 0.05, "a hole tab moves 5 mm along its ring: {moved:.3} mm");
    }
}

#[test]
fn a_bad_start_offset_is_refused_by_name() {
    for off in [f64::NAN, f64::INFINITY, -1.0, -0.001, MAX_START_OFFSET * 2.0] {
        let w = laid(&plate(), &auto(AutoTabs::Count(4), off)).unwrap_err().to_string();
        assert!(w.contains("plasma profile: the automatic tab start offset must be 0 to 100000 mm"), "{off}: {w}");
    }
    assert!(laid(&plate(), &auto(AutoTabs::Count(4), MAX_START_OFFSET)).is_ok(), "the largest offset wraps and lays");
    // An offset with no automatic tab to move is refused; 0 is not.
    let manual = SheetTabs { count: 1, width: 4.0, at: vec![Point2::new(50.0, 0.0)], ..SheetTabs::default() };
    let w = laid(&plate(), &SheetTabs { start_offset: 5.0, ..manual.clone() }).unwrap_err().to_string();
    assert!(w.contains("start offset is stated but no contour asks for automatic tabs"), "{w}");
    assert!(laid(&plate(), &manual).is_ok());
}
