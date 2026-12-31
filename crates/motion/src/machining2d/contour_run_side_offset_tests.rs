//! Pins of the open-run offset (#2277, #2487, #2494): an inside corner,
//! a short end leg, an acute turn and a mouth narrower than twice the
//! offset - the path stays one radius off every wall, bridges a mouth it
//! cannot enter and says so, and a side that breaks is refused by name.

use super::*;

#[test]
fn an_open_run_with_a_bottleneck_notch_bridges_the_mouth() {
    // A keyhole notch whose mouth is 6 mm wide (x in 17..23) opening into
    // a 16 mm wide room inside (x in 12..28): with a 10 mm tool (d = 5),
    // the two-sided buffer bridges the 6 mm mouth and leaves an inner CW
    // hole. The air-side offset must bridge the mouth instead of failing.
    let part_poly = vec![
        Point2::new(0.0, 0.0),
        Point2::new(40.0, 0.0),
        Point2::new(40.0, 30.0),
        Point2::new(23.0, 30.0),
        Point2::new(23.0, 22.0),
        Point2::new(28.0, 22.0),
        Point2::new(28.0, 8.0),
        Point2::new(12.0, 8.0),
        Point2::new(12.0, 22.0),
        Point2::new(17.0, 22.0),
        Point2::new(17.0, 30.0),
        Point2::new(0.0, 30.0),
    ];
    let keyhole = move |_z: f64| -> Result<Option<Region>, GenError> {
        Ok(Some(Region::new(vec![Loop::new(part_poly.clone())?])?))
    };
    let run = vec![
        Point2::new(0.0, 30.0),
        Point2::new(17.0, 30.0),
        Point2::new(17.0, 22.0),
        Point2::new(12.0, 22.0),
        Point2::new(12.0, 8.0),
        Point2::new(28.0, 8.0),
        Point2::new(28.0, 22.0),
        Point2::new(23.0, 22.0),
        Point2::new(23.0, 30.0),
        Point2::new(40.0, 30.0),
    ];
    let path = contour_open_run(&run, &params(), &keyhole).expect("bridges bottleneck mouth");
    let f = feeds(&path);
    assert!(!f.is_empty());
    assert!(f.iter().all(|q| q.y >= 34.0 - 0.01), "bridges above mouth: {f:?}");
    // #2494: the room's walls past the mouth stay uncut, and the path says so.
    assert!(
        path.notes.iter().any(|n| n
            == "contour: the offset bridges a mouth narrower than twice the offset (10.000 mm) - the walls past \
                the mouth are left uncut; use a smaller tool to cut them"),
        "{:?}",
        path.notes
    );
    // The hole lies on the tool's (left) side; the far side is not told.
    let left = crate::machining2d::contour_run_offset::offset_run_side_bridging(&run, 5.0, true);
    assert!(left.ok().flatten().is_some_and(|s| s.bridges), "the air side bridges the mouth");
    let right = crate::machining2d::contour_run_offset::offset_run_side_bridging(&run, 5.0, false);
    assert!(right.ok().flatten().is_some_and(|s| !s.bridges), "the part side has no hole of its own");
}

#[test]
fn a_run_with_no_mouth_to_bridge_says_nothing_of_one() {
    let path = contour_open_run(&north(), &params(), &block).expect("air side");
    assert!(!path.notes.iter().any(|n| n.contains("bridges a mouth")), "{:?}", path.notes);
}

#[test]
fn a_run_whose_tool_side_vanishes_is_refused_by_name() {
    // #2494: a hairpin 1 mm wide offset by 2 mm on its inner (left) side:
    // the two legs' tubes swallow that side whole - refused, never bridged.
    let u = vec![Point2::new(0.0, 0.0), Point2::new(20.0, 0.0), Point2::new(20.0, 1.0), Point2::new(0.0, 1.0)];
    let err = crate::machining2d::contour_run_offset::offset_run(&u, 2.0, true).err().and_then(|e| match e {
        GenError::Invalid(s) => Some(s),
        _ => None,
    });
    assert_eq!(
        err.as_deref(),
        Some(
            "the open run's offset of 2.000 mm leaves no single pass on the tool's side - that side breaks into \
             pieces or vanishes where the run lies alongside itself closer than twice the offset; pick a gentler \
             run or a smaller tool"
        )
    );
    // The outer side of the same hairpin is one pass.
    assert!(crate::machining2d::contour_run_offset::offset_run(&u, 2.0, false).is_ok());
}

#[test]
fn an_open_run_with_a_short_leg_at_an_inside_corner_stops_clear() {
    // An L-shaped part (material in x <= 0 or y <= 0) whose bottom leg is
    // 3 mm long while the tool radius is 5 mm: the return leg's own end
    // normal (3, 5) sits only 3 mm from x = 0, so stopping at the corner
    // offset cuts without gouging x = 0.
    let l_part = |_z: f64| -> Result<Option<Region>, GenError> {
        let poly = Loop::new(vec![
            Point2::new(-10.0, -10.0),
            Point2::new(3.0, -10.0),
            Point2::new(3.0, 0.0),
            Point2::new(0.0, 0.0),
            Point2::new(0.0, 20.0),
            Point2::new(-10.0, 20.0),
        ])?;
        Ok(Some(Region::new(vec![poly])?))
    };
    let run = vec![Point2::new(0.0, 20.0), Point2::new(0.0, 0.0), Point2::new(3.0, 0.0)];
    let path = contour_open_run(&run, &params(), &l_part).expect("short inside-corner leg");
    let f = feeds(&path);
    assert!(!f.is_empty());
    assert!(
        f.iter().all(|q| q.x >= 5.0 - 1e-3 && (q.x - 3.0).hypot(q.y) >= 5.0 - 0.01),
        "{f:?}"
    );
    let cutter = plunges(&path)[0];
    let mut picked = params();
    picked.picks.start = vec![crate::path_picks::PathPick::xy(Point2::new(cutter.x, cutter.y))];
    let e = contour_open_run(&run, &picked, &l_part).expect_err("a cutter point is not a source pick");
    assert!(e.to_string().contains("pick that end or clear the start point"), "{e}");
    // #1473: a source pick is taken only at the end whose exact
    // perpendicular image starts the cut; the swallowed end proves none.
    let mut seen = [false, false];
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let s = plunges(&contour_open_run(&run, &p, &l_part).expect("automatic"))[0];
        let clear_end = (s.x - 5.0).abs() < 1e-6 && (s.y - 20.0).abs() < 1e-6;
        seen[usize::from(clear_end)] = true;
        for q in [run[0], run[2]] {
            p.picks.start = vec![crate::path_picks::PathPick::xy(q)];
            let got = contour_open_run(&run, &p, &l_part);
            if clear_end && q == run[0] {
                assert_eq!(plunges(&got.expect("the clear end is proved"))[0], s);
            } else {
                let e = got.expect_err("no proved image, or the other end").to_string();
                assert!(e.contains(if clear_end { "pick that end" } else { "source endpoint mapping" }), "{e}");
            }
        }
    }
    assert_eq!(seen, [true, true], "both travel directions are read");

    // 45-degree acute inside corner with a 7.07 mm end leg (needs
    // r * tan(67.5 deg) = 12.07 mm from the apex).
    let v_part = |_z: f64| -> Result<Option<Region>, GenError> {
        let poly = Loop::new(vec![
            Point2::new(-10.0, -10.0),
            Point2::new(15.0, -10.0),
            Point2::new(5.0, 5.0),
            Point2::new(0.0, 0.0),
            Point2::new(0.0, 25.0),
            Point2::new(-10.0, 25.0),
        ])?;
        Ok(Some(Region::new(vec![poly])?))
    };
    let v_run = vec![Point2::new(0.0, 25.0), Point2::new(0.0, 0.0), Point2::new(5.0, 5.0)];
    let v_path = contour_open_run(&v_run, &params(), &v_part).expect("short acute inside-corner leg");
    assert!(feeds(&v_path).iter().all(|q| q.x >= 5.0 - 1e-3), "{:?}", feeds(&v_path));
}

#[test]
fn an_open_run_with_sharp_or_filleted_inside_corner_and_acute_turn_leaves_tool_radius() {
    // 45-degree inside corner with long legs.
    let acute = |_z: f64| -> Result<Option<Region>, GenError> {
        let poly = Loop::new(vec![
            Point2::new(-10.0, -10.0),
            Point2::new(30.0, -10.0),
            Point2::new(20.0, 20.0),
            Point2::new(0.0, 0.0),
            Point2::new(0.0, 30.0),
            Point2::new(-10.0, 30.0),
        ])?;
        Ok(Some(Region::new(vec![poly])?))
    };
    let run = vec![Point2::new(0.0, 30.0), Point2::new(0.0, 0.0), Point2::new(20.0, 20.0)];
    let path = contour_open_run(&run, &params(), &acute).expect("45 deg inside corner");
    assert!(feeds(&path).iter().all(|q| q.x >= 5.0 - 1e-3), "{:?}", feeds(&path));

    // Acute (>90 deg) outside corner wrapping around a sharp tip.
    let wedge = |_z: f64| -> Result<Option<Region>, GenError> {
        let poly = Loop::new(vec![
            Point2::new(0.0, 0.0),
            Point2::new(0.0, -2.0),
            Point2::new(10.0, 0.0),
        ])?;
        Ok(Some(Region::new(vec![poly])?))
    };
    let tip = vec![Point2::new(0.0, 0.0), Point2::new(10.0, 0.0), Point2::new(0.0, -2.0)];
    let tip_path = contour_open_run(&tip, &params(), &wedge).expect("acute outside corner");
    let tf = feeds(&tip_path);
    assert!(
        tip_path.moves.iter().any(|m| m.kind == MoveKind::Feed
            && m.arc.as_ref().is_some_and(|a| (a.center.x - 10.0).abs() < 0.02 && a.center.y.abs() < 0.02)),
        "wraps around sharp tip with a corner arc: {:?}",
        tip_path.moves
    );
    assert!(tf.iter().any(|q| q.y < -4.0), "continues around past -90 deg: {tf:?}");

    // R2 inside fillet at (0,0) between (0,20)->(0,2) and (2,0)->(20,0)
    // cut with 10 mm tool (r = 5 > 2).
    let mut arc = Vec::new();
    for k in 0..=8 {
        let a = -std::f64::consts::PI + std::f64::consts::FRAC_PI_2 * f64::from(k) / 8.0;
        arc.push(Point2::new(2.0 + 2.0 * a.cos(), 2.0 + 2.0 * a.sin()));
    }
    let fillet_run: Vec<Point2> = std::iter::once(Point2::new(0.0, 20.0))
        .chain(arc.iter().copied())
        .chain(std::iter::once(Point2::new(20.0, 0.0)))
        .collect();
    let mut poly = vec![Point2::new(-10.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 0.0)];
    poly.extend(arc.into_iter().rev());
    poly.push(Point2::new(0.0, 20.0));
    poly.push(Point2::new(-10.0, 20.0));
    let filleted = move |_z: f64| -> Result<Option<Region>, GenError> {
        Ok(Some(Region::new(vec![Loop::new(poly.clone())?])?))
    };
    let f_path = contour_open_run(&fillet_run, &params(), &filleted).expect("R2 inside fillet with D10");
    assert!(feeds(&f_path).iter().all(|q| q.x >= 5.0 - 1e-3 && q.y >= 5.0 - 1e-3), "{:?}", feeds(&f_path));

    // Collinear seam vertex and tiny near-end collinear split must stay
    // on the side offset without wrapping onto the end cap.
    let col = vec![Point2::new(-20.0, 20.0), Point2::new(0.0, 20.0), Point2::new(20.0, 20.0)];
    let c_path = contour_open_run(&col, &params(), &block).expect("collinear seam");
    assert!(feeds(&c_path).iter().all(|q| (q.y - 25.0).abs() < 1e-3), "{:?}", feeds(&c_path));

    let near_end = vec![Point2::new(-20.0, 20.0), Point2::new(19.99, 20.0), Point2::new(20.0, 20.0)];
    let n_path = contour_open_run(&near_end, &params(), &block).expect("near-end collinear split");
    let nf = feeds(&n_path);
    assert!(
        nf.iter().all(|q| (q.y - 25.0).abs() < 1e-3 && q.x >= -20.0 - 1e-3 && q.x <= 20.0 + 1e-3),
        "must not wrap onto end cap: {nf:?}"
    );
}
