//! Pins of the first turn (#9914) at each combination of rapid rates that a
//! machine file states and does not state: a rate that is not stated never
//! frees a turn that strikes at the true rates, and a right job stays free.
//! Provenance: our own fixtures; the poses and the holders are those of the
//! two reviews of PR #9977. The rates are inputs, not those of a machine.

use super::*;

/// A tool with a ball of radius 3 and a holder of radius `r` from 40 mm.
fn held_by(r: f64) -> Cutter {
    Cutter { shank_len: 30.0, holder_radius: r, holder_len: 60.0, ..cutter() }
}

/// The first pose `a`, `b` at the radius `clear` of the clearance: the tip of
/// the first point of a rotary path, over a bar of radius 7.5.
fn first(a: f64, b: f64, a_outer: bool, clear: f64) -> FirstTurn {
    let mut t = FirstTurn { to: Point3::ZERO, from_z: clear, joints: [a, b], a_outer };
    let n = t.axis(1.0, 1.0);
    let r = clear / n[1].hypot(n[2]);
    t.to = Point3::new(r * n[0], r * n[1], r * n[2]);
    t.from_z = clear.max(t.to.z);
    t
}

fn law(holder: f64) -> FirstTurnLaw {
    FirstTurnLaw::new(&AX, (None, None), &long_bar(7.5, 120.0), &held_by(holder), &LAW).unwrap_or_else(|e| panic!("{e}"))
}

/// `rates` with the ones of `mask` stated and the others not.
fn stated(rates: [f64; 3], mask: u8) -> [Option<f64>; 3] {
    [0, 1, 2].map(|k| (mask >> k & 1 == 1).then_some(rates[k]))
}

/// The rates of the reviews: A at 0.1, at 0.25 and at the rate of B, with Z
/// slow and fast.
fn true_rates() -> impl Iterator<Item = [f64; 3]> {
    [1000.0, 10000.0].into_iter().flat_map(|z| [1080.0, 2700.0, 10800.0].map(|a| [z, a, 10800.0]))
}

/// Whether `t` is held at each of the true rates and each part of them, by
/// `[rates][mask]`. Equal ways are read one time.
fn held(law: &FirstTurnLaw, t: &FirstTurn) -> Vec<([f64; 3], [bool; 8])> {
    let mut seen: Vec<(Vec<TurnWay>, bool)> = Vec::new();
    let mut one = |rates| {
        let ways = turn_ways(travel(t), rates);
        if let Some((_, held)) = seen.iter().find(|(w, _)| *w == ways) {
            return *held;
        }
        let held = law.strikes(t, &ways) != Ok(None);
        seen.push((ways, held));
        held
    };
    true_rates().map(|r| (r, [0, 1, 2, 3, 4, 5, 6, 7].map(|mask| one(stated(r, mask))))).collect()
}

/// A turn that strikes with all rates stated is held with each part of them.
/// Gives the count of the true rates at which it strikes.
fn never_freed(law: &FirstTurnLaw, t: &FirstTurn) -> usize {
    let read = held(law, t);
    for (rates, held) in &read {
        assert!(!held[7] || held.iter().all(|h| *h), "{t:?}, rates {rates:?}: held by the stated ones (bits Z, A, B): {held:?}");
        assert!(held[0] || held.iter().all(|h| !*h), "{t:?}, rates {rates:?}: no rate at all frees more: {held:?}");
    }
    read.iter().filter(|(_, held)| held[7]).count()
}

/// The poses of the table of the first review.
#[test]
fn a_strike_of_the_wide_holder_holds_with_each_rate_left_out() {
    let law = law(31.5);
    for (a, b) in [(-85.0, 180.0), (51.0, 90.0)] {
        assert!(never_freed(&law, &first(a, b, false, 17.5)) > 0, "A{a} B{b} strikes at one of the true rates");
    }
}

/// The last pose of that table strikes with A and B at the same rate.
#[test]
fn a_strike_with_a_outside_b_holds_with_each_rate_left_out() {
    assert!(never_freed(&law(10.0), &first(68.0, 180.0, true, 32.5)) > 0);
}

/// Each nest, over the near side, the side and the far side of the bar.
fn sweep(a_outer: bool) {
    let law = law(20.0);
    let (mut jobs, mut struck) = (0, 0);
    for (a, b) in [-70.0, -15.0, 40.0].into_iter().flat_map(|a| [0.0, 100.0, 180.0].map(|b| (a, b))) {
        let t = first(a, b, a_outer, 17.5);
        if t.to.x.abs() < 60.0 {
            (jobs, struck) = (jobs + 1, struck + usize::from(never_freed(&law, &t) > 0));
        }
    }
    assert!(struck > 0 && struck < jobs, "jobs of the two kinds: {struck} of {jobs}");
}

#[test]
fn no_combination_of_stated_rates_frees_a_strike_with_b_outside_a() {
    sweep(false);
}

#[test]
fn no_combination_of_stated_rates_frees_a_strike_with_a_outside_b() {
    sweep(true);
}

fn stays_free(a: f64, b: f64, a_outer: bool, holder: f64, clear: f64) {
    for (rates, held) in held(&law(holder), &first(a, b, a_outer, clear)) {
        assert_eq!(held, [false; 8], "A{a} B{b}, rates {rates:?}: held by the stated ones (bits Z, A, B)");
    }
}

/// The orders of one axis after the other are only the edges of what the axes
/// can do. A thin tool gets to this blade (X24 to X26, 40 mm high over the
/// line) only with A and B each near the middle of its turn.
#[test]
fn a_strike_between_the_orders_is_read() {
    let at = |k: usize| Point3::new(if k & 1 == 0 { 24.0 } else { 26.0 }, if k & 2 == 0 { -1.0 } else { 1.0 }, if k & 4 == 0 { 0.0 } else { 40.0 });
    let sides = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
    let blade: Vec<Triangle> = sides.iter().flat_map(|&[a, b, c, d]| [Triangle::new(at(a), at(b), at(c)), Triangle::new(at(a), at(c), at(d))]).collect();
    let thin = Cutter { shank_len: 60.0, holder_radius: 3.0, holder_len: 10.0, ..cutter() };
    let law = FirstTurnLaw::new(&AX, (None, None), &blade, &thin, &LAW).unwrap_or_else(|e| panic!("{e}"));
    let t = FirstTurn { to: Point3::new(0.0, 30.0, -20.0), from_z: 90.0, joints: [90.0, 90.0], a_outer: false };
    let ways = turn_ways(travel(&t), [None; 3]);
    let (between, lines) = ways.split_last().expect("ways");
    assert_eq!(law.strikes(&t, lines), Ok(None), "clear in proportion and in each order");
    assert_eq!(law.strikes(&t, std::slice::from_ref(between)), Ok(Some(true)));
    assert_eq!(law.strikes(&t, &ways), Ok(Some(true)));
}

/// Chips on a round of radius 200, with nothing between them. The turn strikes
/// none of them, but no plane is between it and all of them, and it has too many
/// places to read: it is refused. With each rate stated, and with a turn past
/// the end of the work, it is clear.
#[test]
fn a_turn_with_too_many_places_is_refused_and_not_clear() {
    let chip = |x: f64, deg: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        Triangle::new(Point3::new(x, 199.0 * s, 199.0 * c), Point3::new(x + 1.0, 199.0 * s, 199.0 * c), Point3::new(x, 200.0 * s, 200.0 * c))
    };
    let chips = |x: f64| -> Vec<Triangle> { [x, x + 600.0].into_iter().flat_map(|x| [60.0, 180.0, 300.0].map(|deg| chip(x, deg))).collect() };
    let law = |x: f64| FirstTurnLaw::new(&AX, (None, None), &chips(x), &held_by(10.0), &LAW).unwrap_or_else(|e| panic!("{e}"));
    let t = first(60.0, 80.0, false, 60.0);
    assert_eq!(law(-300.0).strikes(&t, &turn_ways(travel(&t), [None; 3])), Err(Unread::TooManyPlaces));
    assert_eq!(law(-300.0).strikes(&t, &turn_ways(travel(&t), [Some(1.0); 3])), Ok(None));
    let past = law(1000.0);
    assert_eq!(past.strikes(&t, &turn_ways(travel(&t), [None; 3])), Ok(None));
}

/// Right jobs: no place that the axes can be at is in the bar. The two poses
/// at B180 have about 3 mm between the holder and the bar, as in the second
/// review.
#[test]
fn a_right_job_with_one_rotary_stays_free_with_each_rate_left_out() {
    for (a, a_outer, holder) in [(44.0, false, 10.0), (90.0, false, 10.0), (20.0, true, 31.5)] {
        stays_free(a, 0.0, a_outer, holder, 17.5);
    }
}

/// A large bar has more places near it, and is read to the end too.
#[test]
fn a_right_job_on_a_large_bar_is_read_to_the_end() {
    let law = FirstTurnLaw::new(&AX, (None, None), &long_bar(100.0, 150.0), &held_by(31.5), &LAW).unwrap_or_else(|e| panic!("{e}"));
    for (a, b) in [(44.0, 0.0), (-80.0, 180.0), (78.75, 180.0), (60.0, 30.0)] {
        let t = first(a, b, false, 140.0);
        assert_eq!(law.strikes(&t, &turn_ways(travel(&t), [None; 3])), Ok(None), "A{a} B{b}");
    }
}

#[test]
fn a_right_job_past_the_side_stays_free_with_each_rate_left_out() {
    stays_free(78.75, 180.0, false, 10.0, 21.0);
}

#[test]
fn a_right_job_at_the_side_stays_free_with_each_rate_left_out() {
    stays_free(-80.0, 180.0, false, 10.0, 21.0);
}
