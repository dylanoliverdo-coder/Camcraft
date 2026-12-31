//! Cleared-space rest entry (#2032): the refusal of a pass with no proved
//! feed, and the plunges of whole tool pairs. Split from `rest_entry.rs`.

use super::*;

#[test]
fn a_pass_with_no_proved_feed_is_refused_by_name_not_dived() {
    // The only clear stock is behind a wall. The pass starts in the rest
    // material, and every straight feed to it crosses the wall: no proved
    // route exists, so the entry is refused, not kept on the pass.
    let outer = Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(100.0, 0.0),
        Point2::new(100.0, 40.0),
        Point2::new(0.0, 40.0),
    ])
    .unwrap();
    let wall = Loop::new(vec![
        Point2::new(40.0, 1.0),
        Point2::new(40.0, 39.0),
        Point2::new(60.0, 39.0),
        Point2::new(60.0, 1.0),
    ])
    .unwrap();
    let own = Region::new(vec![outer, wall]).unwrap();
    let occupied = rect(40.0, 0.0, 100.0, 40.0);
    let entry = RestEntry {
        scope: rect(0.0, 0.0, 100.0, 40.0),
        occupied: vec![occupied.clone()],
        known: vec![occupied],
        missing: false,
        stale: false,
        unsupported: None,
    };
    let plan = RestPlan {
        rest: rect(60.0, 0.0, 70.0, 40.0),
        center: own.clone(),
        own_center: own,
        previous_fits: true,
        entry,
    };
    let mut passes = vec![vec![Point2::new(61.0, 20.0), Point2::new(65.0, 20.0)]];
    let why = seat_passes(&mut passes, &plan, 2.0, Guards::ALL)
        .unwrap_err()
        .to_string();
    assert!(
        why.contains("no proved cleared-space entry")
            && why.contains("X61.000 Y20.000")
            && why.contains("no entry hole is assumed"),
        "{why}"
    );
}

#[test]
fn an_open_pass_whose_start_hides_behind_itself_is_fed_later_and_walks_back() {
    // Clear stock is x < 60. The row starts at a tip (66, 20) that its own
    // wall at x = 64 hides from every cleared point. It is fed at (62, 20)
    // instead, walks back to the tip, and then runs as planned.
    let occupied = rect(60.0, 0.0, 100.0, 40.0);
    let own = rect(0.0, 0.0, 100.0, 40.0);
    let entry = RestEntry {
        scope: own.clone(),
        occupied: vec![occupied.clone()],
        known: vec![occupied],
        missing: false,
        stale: false,
        unsupported: None,
    };
    let plan = RestPlan {
        rest: rect(60.0, 0.0, 70.0, 40.0),
        center: own.clone(),
        own_center: own,
        previous_fits: true,
        entry,
    };
    let row = [(66.0, 20.0), (62.0, 20.0), (64.0, 35.0), (64.0, 5.0), (69.0, 5.0)].map(|(x, y)| Point2::new(x, y));
    let mut passes = vec![row.to_vec()];
    seat_passes(&mut passes, &plan, 2.0, Guards::ALL).expect("the row has a proved feed past its start");
    let p = &passes[0];
    assert!(p[0].x < 58.0, "the plunge is not in the cleared stock: {p:?}");
    assert_eq!(&p[1..4], &[row[1], row[0], row[1]], "the row does not walk back to its start: {p:?}");
    assert_eq!(&p[4..], &row[2..], "the row after its start changed: {p:?}");
}

/// The fixture with an 8 x 8 island in its middle.
fn fixture_with_island() -> Region {
    let island = Loop::new(vec![
        Point2::new(-4.0, -4.0),
        Point2::new(-4.0, 4.0),
        Point2::new(4.0, 4.0),
        Point2::new(4.0, -4.0),
    ])
    .unwrap();
    fixture()
        .difference(&Region::new(vec![island]).unwrap())
        .unwrap()
}

#[test]
fn every_tool_pair_plunges_clear_or_is_refused_by_name() {
    // Tool pairs whose rest passes had no proved feed and kept their own
    // dive, or kept a lead too short to post, into the previous cut's
    // material (review of #6024).
    let cases = [
        (fixture(), PocketStrategy::OffsetRings, 4.0, 20.0, 0.0),
        (fixture(), PocketStrategy::Waterline, 3.0, 16.0, 4.0),
        (fixture(), PocketStrategy::OffsetRings, 2.0, 12.0, 0.0),
        (fixture(), PocketStrategy::Waterline, 2.0, 12.0, 0.0),
        (fixture_with_island(), PocketStrategy::Waterline, 6.0, 25.0, 0.0),
        (fixture(), PocketStrategy::Waterline, 4.0, 12.0, 0.0),
    ];
    let mut planned = 0;
    for (region, strategy, d, prev_d, corner) in cases {
        let p = PocketParams {
            tool_diameter: d,
            stepover: d * 0.375,
            strategy,
            ..params()
        };
        let rp = RestParams {
            previous_tool_diameter: prev_d,
            previous_corner_radius: corner,
            ..prev(0.0)
        };
        let mat = rest_plan(&region, d, 0.0, &rp).unwrap().entry.occupied[0].clone();
        match rest_pocket(&region, &p, &rp) {
            Ok(path) => {
                planned += 1;
                let bad: Vec<_> = plunges(&path)
                    .into_iter()
                    .filter(|q| hits(&mat, *q, d * 0.5))
                    .collect();
                assert!(
                    bad.is_empty(),
                    "{strategy:?} {d} after {prev_d}: plunge discs meet rest material: {bad:?}"
                );
            }
            Err(e) => {
                let why = e.to_string();
                assert!(
                    why.contains("no proved cleared-space entry"),
                    "{strategy:?} {d} after {prev_d}: {why}"
                );
            }
        }
    }
    assert!(planned > 0, "the fixture's own pair still plans");
}

#[test]
fn a_bull_nose_previous_tool_keeps_the_plunge_in_its_smaller_opening() {
    let region = fixture();
    let flat = rest_pocket(&region, &params(), &prev(0.0)).unwrap();
    let bull = rest_pocket(&region, &params(), &prev(3.0)).unwrap();
    let corner = Point2::new(30.0, 20.0);
    let near = |path: &Toolpath| {
        plunges(path)
            .iter()
            .map(|q| (q.x - corner.x).hypot(q.y - corner.y))
            .fold(f64::INFINITY, f64::min)
    };
    assert!(
        near(&bull) > near(&flat) + 0.3,
        "flat {:.3} bull {:.3}",
        near(&flat),
        near(&bull)
    );
    for (corner_r, path) in [(0.0, &flat), (3.0, &bull)] {
        let mat = material(&region, corner_r);
        assert!(
            plunges(path).iter().all(|q| !hits(&mat, *q, 2.0)),
            "corner radius {corner_r}"
        );
    }
}

#[test]
fn ordinary_pocket_entry_is_unchanged_when_nothing_was_cleared() {
    let region = fixture();
    let plain = pocket(&region, &params()).unwrap();
    let whole = rest_pocket(
        &region,
        &params(),
        &RestParams {
            previous_tool_diameter: 80.0,
            ..prev(0.0)
        },
    )
    .unwrap();
    assert!(
        whole
            .notes
            .iter()
            .any(|n| n.contains("the whole pocket is cut")),
        "{:?}",
        whole.notes
    );
    assert_eq!(
        whole.moves.len(),
        plain.moves.len(),
        "the cleared-space entry changed the ordinary pocket"
    );
}
