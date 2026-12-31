//! #7370: pins of the level read along the plan: arcs, the limits and
//! their notes, the second plan, and the settings that keep the box read.

use super::*;

fn reader(stock: &[Triangle], tool_r: f64) -> LevelStock<'_> {
    LevelStock { upright: true, boxed: true, declared: Some(stock), part: stock, analytic: true, top: Some(36.5), tool_r, doubt: None, along: true }
}

/// #7370: an XZ and a YZ arc, each with travel across its plane, read the
/// stock under the whole circle and not beside it.
#[test]
fn a_vertical_plane_arc_reads_the_stock_under_its_circle() {
    // XZ: the circle spans X6..14, the arc goes from Y18 to Y22, tool R3.
    for (spot, drops) in [
        ((14.0, 20.0), false), ((10.0, 17.0), false), ((10.0, 23.0), false), ((4.0, 20.0), false),
        ((40.0, 40.0), true), ((25.0, 20.0), true), ((10.0, 32.0), true), ((-4.0, 20.0), true),
    ] {
        for plane in [ArcPlane::Xz, ArcPlane::Yz] {
            let turn = |x: f64, y: f64, z: f64| if plane == ArcPlane::Xz { Point3::new(x, y, z) } else { Point3::new(y, x, z) };
            let arc = Move::new(MoveKind::Feed, turn(14.0, 18.0, 36.5), turn(10.0, 22.0, 32.5), Some(100.0))
                .with_arc_in(Point2::new(10.0, 36.5), true, plane);
            assert!(arc.arc.is_some(), "{plane:?}");
            // A far rapid makes the box hold the whole stock.
            let ends = (turn(-40.0, -40.0, 60.0), turn(-40.0, 45.0, 60.0));
            let far = [(ends.0, ends.1), (turn(45.0, -40.0, 60.0), ends.0)].map(|(p, q)| Move::new(MoveKind::Rapid, p, q, None));
            let path = Toolpath::new(vec![far[0], far[1], arc]);
            let at = turn(spot.0, spot.1, 0.0);
            let (stock, mut prior) = standing_at(Point2::new(at.x, at.y));
            let kept = reader(&stock, 3.0)
                .reread(&mut prior, &mut Vec::new(), Some(47.0), &path, |st, _| Ok::<_, ()>((st, path.clone())), |p| &p.1)
                .expect("plans");
            assert_eq!(kept.map(|k| k.0), drops.then_some(LaidTop { stock_top: Some(36.5), stay_down_top: Some(47.0) }), "{plane:?}, stock at {spot:?}");
        }
    }
}

/// #7370: a sweep over the limit keeps the read over the box, and the
/// path says so. A short path reads the sweep.
#[test]
fn a_path_over_the_limit_keeps_the_box_read_and_says_so() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
    let mut g = crate::stock_sim::Dexel::block(-50.0, -50.0, 50.0, 50.0, 36.5, 0.1).expect("grid");
    let k = g.col(Point2::new(49.95, 49.95)).expect("a corner cell");
    g.set(k, 47.0);
    let mut prior = PriorCell::of_grids(Some(g), None);
    let ls = reader(&stock, 45.0);
    let path = |n: usize| Toolpath::new((0..n).map(|_| Move::new(MoveKind::Feed, Point3::new(-1.0, 0.0, 36.0), Point3::new(5.5, 5.5, 36.0), Some(100.0))).collect());
    let mut read = |n: usize| {
        let (p, mut notes) = (path(n), Vec::new());
        let kept = ls.reread(&mut prior, &mut notes, Some(47.0), &p, |st, _| Ok::<_, ()>((st.stock_top, p.clone())), |p| &p.1).expect("plans");
        (kept.map(|k| k.0), notes)
    };
    assert_eq!(read(2), (Some(Some(36.5)), Vec::new()), "a short path reads its sweep");
    assert_eq!(read(60_000), (None, vec![BOX_READ_NOTE.to_owned()]), "a long path keeps the box read");
}

/// #7370: stock up to the Top is under the first level. A replan that
/// meets it is kept, and no note says that stock stands there.
#[test]
fn a_replan_that_meets_stock_up_to_the_top_is_kept() {
    for (second, kept) in [(36.5, true), (36.6, false)] {
        let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
        let mut g = crate::stock_sim::Dexel::block(-50.0, -50.0, 50.0, 50.0, 30.0, 0.5).expect("grid");
        let k = g.col(Point2::new(20.25, 0.25)).expect("a cell");
        g.set(k, second);
        let mut prior = PriorCell::of_grids(Some(g), None);
        let mut notes = Vec::new();
        let got = reader(&stock, 3.0)
            .reread(&mut prior, &mut notes, Some(47.0), &feed_to(10.0), |st, _| {
                assert_eq!(st.stock_top, Some(30.0));
                Ok::<_, ()>(feed_to(18.0))
            }, |p| p)
            .expect("plans");
        assert_eq!((got.is_some(), notes.is_empty()), (kept, kept), "stock at Z{second}: {notes:?}");
    }
}

/// #7370: the link Auto keeps the read over the box. Where the box of the
/// second plan reads higher than the box of the first, the link takes the
/// raw top: that is the plan it had when the box read refused the replan.
#[test]
fn the_link_takes_the_box_read_and_the_raw_top_past_it() {
    let (stock, mut prior) = standing_at(Point2::new(18.75, -2.75));
    // Up the X axis, then away from the standing cell: only the box holds it.
    let bent = |x: f64| {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 36.0));
        b.push(MoveKind::Feed, Point3::new(x, x, 36.0), Some(100.0));
        b.finish()
    };
    for (first, second, links) in [(16.0, 16.0, vec![47.0]), (10.0, 9.0, vec![36.5]), (10.0, 16.0, vec![36.5, 47.0])] {
        let (mut seen, mut notes) = (Vec::new(), Vec::new());
        let got = reader(&stock, 3.0)
            .reread(&mut prior, &mut notes, Some(47.0), &bent(first), |st, _| {
                assert_eq!(st.stock_top, Some(36.5));
                seen.extend(st.stay_down_top);
                Ok::<_, ()>(bent(second))
            }, |p| p)
            .expect("plans");
        assert!(got.is_some() && notes.is_empty(), "{first} to {second}: {notes:?}");
        assert_eq!(seen, links, "{first} to {second}");
    }
}

/// #7370: only a listed setting reads along the plan; `reread_box` never does.
#[test]
fn the_box_read_stands_where_the_setting_is_not_listed() {
    let path = {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 36.0));
        b.push(MoveKind::Feed, Point3::new(16.0, 16.0, 36.0), Some(100.0));
        b.finish()
    };
    let (stock, mut prior) = standing_at(Point2::new(18.75, -2.75));
    for along in [true, false] {
        let ls = LevelStock { along, ..reader(&stock, 3.0) };
        let kept = ls.reread(&mut prior, &mut Vec::new(), Some(47.0), &path, |_, _| Ok::<_, ()>(path.clone()), |p| p).expect("plans");
        assert_eq!(kept.is_some(), along, "stock at a corner of the box, along {along}");
        let kept = ls.reread_box(&mut prior, &mut Vec::new(), Some(47.0), &path, |_, _| Ok::<_, ()>(path.clone()), |p| p).expect("plans");
        assert!(kept.is_none(), "stock at a corner of the box, the read over the box");
        for inside in [false, true] {
            let kept = ls.reread_rings(&mut prior, &mut Vec::new(), Some(47.0), &path, None, inside, |_, _| Ok::<_, ()>(path.clone())).expect("plans");
            assert_eq!(kept.is_some(), along && !inside, "rings, along {along}, inside {inside}");
        }
    }
}

/// #7370: where the box read must stand, a replan is kept only when both
/// boxes read the same top. Boxes at Z30 and then at Top Z36.5 are not the
/// same: the raw top stands. The read along the plan keeps that replan.
#[test]
fn the_box_read_asks_for_the_same_top_in_both_boxes() {
    for (second, along, kept) in [(36.5, false, false), (30.0, false, true), (36.5, true, true)] {
        let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
        let mut g = crate::stock_sim::Dexel::block(-50.0, -50.0, 50.0, 50.0, 30.0, 0.5).expect("grid");
        let k = g.col(Point2::new(20.25, 0.25)).expect("a cell");
        g.set(k, second);
        let mut prior = PriorCell::of_grids(Some(g), None);
        let ls = LevelStock { along, ..reader(&stock, 3.0) };
        let (mut notes, mut plans) = (Vec::new(), 0);
        let got = ls
            .reread(&mut prior, &mut notes, Some(47.0), &feed_to(10.0), |st, _| {
                plans += 1;
                assert_eq!(st.stock_top, Some(30.0));
                Ok::<_, ()>(feed_to(18.0))
            }, |p| p)
            .expect("plans");
        assert_eq!((got.is_some(), notes.is_empty()), (kept, kept), "stock at Z{second}, along {along}: {notes:?}");
        assert!(along || plans == 1, "the box read plans one time: {plans}");
        assert!(kept || notes[0].contains("reaches standing stock"), "{notes:?}");
    }
}

/// #7370: a second plan that is too long to read, with stock over the Top
/// in its box, says that it is too long and not that it meets that stock.
#[test]
fn a_second_plan_over_the_limit_says_that_it_is_too_long() {
    let stock = crate::geometry::cube(Point3::new(-50.0, -50.0, 0.0), Point3::new(50.0, 50.0, 47.0)).facets.to_vec();
    let mut g = crate::stock_sim::Dexel::block(-50.0, -50.0, 50.0, 50.0, 36.5, 0.1).expect("grid");
    let k = g.col(Point2::new(49.95, 49.95)).expect("a corner cell");
    g.set(k, 47.0);
    let mut prior = PriorCell::of_grids(Some(g), None);
    let long = Toolpath::new((0..60_000).map(|_| Move::new(MoveKind::Feed, Point3::new(-1.0, 0.0, 36.0), Point3::new(5.5, 5.5, 36.0), Some(100.0))).collect());
    let mut notes = Vec::new();
    let got = reader(&stock, 45.0)
        .reread(&mut prior, &mut notes, Some(47.0), &feed_to(1.0), |_, _| Ok::<_, ()>(long.clone()), |p| p)
        .expect("plans");
    assert!(got.is_none());
    assert_eq!(notes, vec![BOX_READ_NOTE.to_owned()]);
}

/// #7370: a second plan with a new axial dive in place of the selected
/// entry is not kept where only the read along the plan lowers the top.
/// The box read keeps it, as before, and so does a dive of the first plan.
#[test]
fn a_replan_with_a_new_stand_in_dive_keeps_the_first_plan() {
    let dive = "entry: the Arc entry is not taken on the link to Z 32.500 - axial dive into uncut stock instead at (0.000, 0.000) at the plunge feed";
    assert!(is_stand_in_dive(dive));
    let path = |noted: bool| {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 36.0));
        b.push(MoveKind::Feed, Point3::new(16.0, 16.0, 36.0), Some(100.0));
        if noted {
            b.note_once(dive);
        }
        b.finish()
    };
    let corner = Point2::new(18.75, -2.75);
    let off = Point2::new(40.0, 40.0);
    for (spot, first, second, kept) in [(corner, false, true, false), (corner, true, true, true), (corner, false, false, true), (off, false, true, true)] {
        let (stock, mut prior) = standing_at(spot);
        let mut notes = Vec::new();
        let got = reader(&stock, 3.0)
            .reread(&mut prior, &mut notes, Some(47.0), &path(first), |_, _| Ok::<_, ()>(path(second)), |p| p)
            .expect("plans");
        assert_eq!((got.is_some(), notes.is_empty()), (kept, true), "stock at {spot:?}, dive {first} then {second}");
    }
}
