//! 2D Contour tabs against every cut of their level: the notes of the
//! #2705 reviews (#2768). A pick on the far corner of a notch floor, Arc and
//! Tangential leads, tabbed levels off the depth grid, and an acute inside
//! corner, each read from the material that the posted moves leave (shape
//! mask, `common::tab_neck`) or from the named hold.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, tab_bridge, tab_clear, tab_kerf).

use super::contour_tab_necks::{
    BOTTOM, D, TOL, W, boxf, cuts_nothing_at_the_tabs, held, held_or_whole, lp, necks, notch_from, notched_to, pair, params,
};

use camcraft_motion::cl::Toolpath;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::machining2d::{Lead, Side, contour, contour_on_part};
use camcraft_motion::path_picks::PathPick;

#[test]
fn a_tab_that_ends_on_the_far_corner_of_the_notch_floor_holds_the_loop() {
    // Second review of #2705, round 2: the "near corner" test picks
    // (32, 18); the far corner of the ring's notch floor, (28, 18), had no
    // test. The tab grows back down the first leg; the return leg runs
    // 4 mm beside it.
    for count in [1, 2] {
        let (part, t) = notch_from((28.0, 18.0), count, Lead::None);
        let what = format!("far floor corner, {count} tabs");
        assert!(held_or_whole(&part, &t, count as usize, &what), "{what}: {:?} necks {:?}", t.notes, necks(&part, &t));
        assert_eq!(held(&t), 1, "{what}: {:?}", t.notes);
        assert!(t.notes.iter().any(|s| s.contains("passes 4.000 mm from the tab")), "{what}: {:?}", t.notes);
    }
}

/// Each tab within `D` of the part's bounds keeps the tab width, or the
/// loop is held by name and cuts nothing under the tab top. A patch farther
/// out is where a lead of a level above the tab top cut and the tabbed
/// level did not: stock that joins nothing to the part, not a tab.
fn whole_or_held_near(part: &Region, t: &Toolpath, what: &str) {
    if held(t) > 0 {
        assert!(cuts_nothing_at_the_tabs(t), "{what}: a held loop cuts nothing under the tab top");
        return;
    }
    let (lo, hi) = part.bounds().unwrap();
    let near = |q: Point2| q.x >= lo.x - D && q.x <= hi.x + D && q.y >= lo.y - D && q.y <= hi.y + D;
    let n: Vec<_> = necks(part, t).into_iter().filter(|k| near(k.at)).collect();
    assert!(!n.is_empty(), "{what}: no tab read: {:?}", t.notes);
    for k in &n {
        assert!(k.width >= W - TOL, "{what}: the tab at ({:.2}, {:.2}) has a neck of {:.3} mm: {:?}", k.at.x, k.at.y, k.width, t.notes);
    }
}

#[test]
fn arc_and_tangential_leads_keep_each_tab_or_hold_the_loop() {
    // Second review of #2705, round 2: only the Perpendicular lead had a
    // test with the neck check. A picked start refuses these two leads with
    // standing tabs (contour_start), so the tabs fall at equal spacing.
    for lead in [Lead::Arc { radius: 3.0 }, Lead::Tangential { radius: 2.0 }] {
        // The 10 mm notch (a return run 4 mm beside a tab), 1 to 6 tabs.
        for count in 1..=6 {
            let part = notched_to(10.0, 15.0);
            let mut p = params(count);
            p.lead = lead;
            let t = contour(&part, &p).unwrap();
            whole_or_held_near(&part, &t, &format!("notch, {lead:?}, {count} tabs"));
        }
        // A second ring 4 mm from the tabs holds both loops; 8 mm of stock
        // between the kerfs keeps every tab.
        let both = pair(10.0);
        let mut p = params(4);
        p.lead = lead;
        let t = contour(&both, &p).unwrap();
        assert_eq!(held(&t), 2, "pair 10, {lead:?}: {:?}", t.notes);
        whole_or_held_near(&both, &t, &format!("pair 10, {lead:?}"));
        let both = pair(20.0);
        let t = contour(&both, &p).unwrap();
        assert_eq!(held(&t), 0, "pair 20, {lead:?}: {:?}", t.notes);
        whole_or_held_near(&both, &t, &format!("pair 20, {lead:?}"));
    }
}

#[test]
fn tabbed_levels_off_the_depth_grid_hold_like_the_grid() {
    // Second review of #2705, round 2: off-grid tabbed levels had no test.
    // Stepdown 1.3 and a 2.2 mm tab: the tabbed levels are -2.6, -3.9 and
    // -4.0. The pair 4 mm apart holds both loops; 14 mm keeps every tab.
    for (sd, th) in [(1.3, 2.2), (0.7, 1.1)] {
        let mut p = params(4);
        (p.stepdown, p.tab_height) = (sd, th);
        let top = BOTTOM + th;
        let cut_under = |t: &Toolpath| t.moves.iter().any(|m| m.kind != camcraft_motion::cl::MoveKind::Rapid && m.from.z.min(m.to.z) < top - 1e-9);
        let both = pair(10.0);
        let t = contour(&both, &p).unwrap();
        assert_eq!(held(&t), 2, "stepdown {sd}, tab {th}, pair 10: {:?}", t.notes);
        assert!(!cut_under(&t), "stepdown {sd}, tab {th}: a held loop cuts nothing under the tab top");
        let both = pair(20.0);
        let t = contour(&both, &p).unwrap();
        assert_eq!(held(&t), 0, "stepdown {sd}, tab {th}, pair 20: {:?}", t.notes);
        let n = super::common::tab_neck::tab_necks(&both, &t, D, top, 0.1).unwrap();
        assert_eq!(n.len(), 8, "{n:?}");
        assert!(n.iter().all(|k| k.width >= W - TOL), "stepdown {sd}, tab {th}: {n:?}");
    }
}

#[test]
fn a_ring_cut_at_an_off_grid_tabbed_level_holds_the_tab_it_reaches() {
    // #2768: two islands 10 mm apart; the second stands on a shelf at an
    // off-grid Z under the tab top (-3), so its ring stops there. Its cut
    // at the shelf passes 4 mm from a tab of the deep island and takes the
    // tab from the shelf Z up; the deep ring at -4 cuts through the shelf
    // ring's tab. The two rings share no level, so neither was read
    // against the other: no note, and both tabs cut (a neck of 0 and
    // 0.74 mm on the mask).
    for shelf in [-3.3, -3.5, -3.7] {
        let part = pair(10.0);
        let mut mesh = boxf([0.0, 0.0, BOTTOM], [30.0, 30.0, 0.0]);
        mesh.extend(boxf([40.0, 0.0, shelf], [70.0, 50.0, 0.0]));
        mesh.extend(boxf([39.0, -5.0, BOTTOM], [75.0, 55.0, shelf]));
        let mut p = params(4);
        p.stepdown = 1.0;
        let t = contour_on_part(&part, &mesh, &p).unwrap();
        assert_eq!(held(&t), 2, "shelf {shelf}: {:?} necks {:?}", t.notes, necks(&part, &t));
        assert!(cuts_nothing_at_the_tabs(&t), "shelf {shelf}: held loops cut nothing under the tab top");
    }
}

#[test]
fn an_acute_inside_corner_beside_a_tab_holds_the_loop_by_name() {
    // Second review of #2705, round 2: a ring corner sharper than about
    // 75 degrees near a tab end gets a hold that the reviewer read as not
    // needed. Kept (docs/decisions/2768-tab-bridge-review-notes.md): the
    // loop is held by name and cuts nothing under the tab top. A right
    // angle is not held (contour_tab_necks: a tab near a corner).
    for deg in [30.0f64, 60.0, 75.0] {
        let a = deg.to_radians();
        let tri = Region::new(vec![lp(&[(0.0, 0.0), (60.0, 0.0), (60.0 * a.cos(), 60.0 * a.sin())])]).unwrap();
        // The ring's corner at the origin, D / 2 in from both legs.
        let cx = 0.5 * D / (0.5 * a).tan();
        let mut p = params(1);
        p.side = Side::Inside;
        p.picks.start = vec![PathPick::xy(Point2::new(cx, 0.5 * D))];
        let t = contour(&tri, &p).unwrap();
        assert_eq!(held(&t), 1, "{deg} degrees: {:?}", t.notes);
        assert!(cuts_nothing_at_the_tabs(&t), "{deg} degrees: a held loop cuts nothing under the tab top");
    }
}
