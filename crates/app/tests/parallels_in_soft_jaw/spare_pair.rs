//! #9536: a higher spare pair inside the width of the vise does not stand the
//! seat of a correct seat, a higher pair under the stock still gives the
//! finding, and a spare that is off the floor of the vise is judged. The rows
//! of the review probe are pinned: the pair beyond the vise is read where its
//! bars are drawn, not at the faces of the jaws.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory.

use super::*;

use camcraft_app::model;

/// The pose of the named fixture, as the world holds it.
fn pose(j: &Job, name: &str) -> Location {
    model::transform_of(&j.world, &model::find_by_name(&j.world, name).expect(name)).unwrap_or_default()
}

/// A pair of `height` at `x` along the jaws from the middle of the stock,
/// standing `up` over the floor of the vise, `wide` over both bars.
fn pair_x(j: &mut Job, x: f64, up: f64, wide: f64, height: f64) -> String {
    let at = j.spot(x, 0.0, up, 0.0);
    j.insert(&Accessory::Parallels { height, thickness: 5.0, length: 60.0, spacing: wide - 10.0 }, at)
}

/// The case of the issue: a correct seat, and a higher pair inside the width
/// of the vise with no stock over it. The seat reads no finding from it, and
/// Seat fixture does not move the vise.
#[test]
fn a_higher_spare_inside_the_width_does_not_seat_the_part_low() {
    for size in [FIXED, CENTRED] {
        let case = format!("{size}, a pair of 18 at 80");
        let mut j = job_of(size, 250.0, Setup::default());
        j.pair(44.0, 0.0);
        let spare = pair_x(&mut j, 80.0, 0.0, 44.0, 18.0);
        let found = j.found();
        assert!(found.is_empty(), "{case}: the spare {spare} gave a finding: {found:?}");
        let before = pose(&j, &j.vise);
        match SeatFixture::new(&j.world, &j.vise) {
            Err(_) => {}
            Ok(cmd) => j.h.execute(&j.world, cmd),
        }
        let after = pose(&j, &j.vise);
        assert!((after.pos.z - before.pos.z).abs() < 1e-6, "{case}: the seat moved the vise for the spare: {before:?} {after:?}");
        assert!(j.found().is_empty(), "{case}: after the seat: {:?}", j.found());
    }
}

/// A higher pair under the stock still gives the finding: the stock stands
/// over its bars, so the seat reads it.
#[test]
fn a_higher_pair_under_the_stock_still_gives_the_finding() {
    for size in [FIXED, CENTRED] {
        let mut j = job_of(size, 250.0, Setup::default());
        j.pair(44.0, 0.0);
        // The spare stands sunk: its top lies at the bottom of the stock, so
        // no steel stands inside the stock, and its bars still carry it.
        pair_x(&mut j, 40.0, -3.0, 44.0, 18.0);
        let said = j.hold();
        assert!(said.contains("3.000 mm under where it lies"), "{size}: {said}");
    }
}

/// A spare inside the width that is off the floor of the vise is judged, and
/// its height says nothing about the seat.
#[test]
fn a_spare_inside_the_width_that_is_off_its_floor_is_judged() {
    for size in [FIXED, CENTRED] {
        let mut j = job_of(size, 250.0, Setup::default());
        j.pair(44.0, 0.0);
        let spare = pair_x(&mut j, 80.0, 1.0, 44.0, 18.0);
        let said = j.hold();
        assert!(said.contains("1.000 mm off its floor"), "{size}: {said}");
        assert!(said.contains(&spare), "{size}: the word does not name the spare: {said}");
        assert!(!said.contains("under where it lies"), "{size}: the height of the spare stood the seat: {said}");
    }
}

/// The job of the probe of the review: soft jaws of 250 mm whose faces are
/// drawn to ±16, and one box of stock from x -30 to 170, 32 wide, 15 tall, on
/// Z0. The box stands in for the stock with the narrow tongue of the review:
/// the faces of the soft jaws meet its sides, and the second pair at 140 lies
/// under its narrow end, beyond the vise.
fn tongue_job(size: &str) -> Job {
    let world = new_world();
    let mut h = History::default();
    let stock = Location { pos: Point3::new(70.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 32.0, dz: TALL }, stock).expect("stock"));
    let opening = 2.0 * (HALF + THICK);
    let p = vise::size(size).expect(size).half_open().with_opening(opening);
    let mut j = Job { world, h, vise: String::new(), quarter: false };
    // The frame of a vise with a fixed jaw is at that jaw.
    let y = if size == FIXED { 0.5 * opening } else { 0.0 };
    let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(j.spot(0.0, y, 0.0, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    // The soft jaws stand 6 mm out of the jaws of the vise, so their faces are
    // on the sides of the stock. Each is 6 mm thicker, so its steel fills the
    // gap from its face to the jaw of the vise, as the judge reads it.
    for (side, deg) in [(1.0, 0.0), (-1.0, 180.0)] {
        let soft = Accessory::SoftJaw { width: 250.0, height: UNDER + 10.0, thickness: THICK + 6.0, spec: JawSpec::default() };
        let at = j.spot(0.0, side * (HALF - 6.0), 0.0, deg);
        j.insert(&soft, at);
    }
    j
}

/// The rows of the review: the second pair at 140, under the narrow end of
/// the stock and beyond the vise. Its feet are read where its bars are drawn,
/// so every row is held: the pair that is off its floor is said, and the pair
/// that lifts the stock is said by the check of the pair itself.
#[test]
fn a_pair_beyond_the_vise_under_the_stock_is_held() {
    for size in [FIXED, CENTRED] {
        for (height, up, under, off) in [
            (16.0, -1.0, "1.000 mm under where it lies", "1.000 mm off its floor"),
            (18.0, -3.0, "3.000 mm under where it lies", "3.000 mm off its floor"),
            (12.0, 3.0, "", "3.000 mm off its floor"),
        ] {
            let case = format!("{size}, a pair of {height} at {up} over the floor");
            let mut j = tongue_job(size);
            pair_x(&mut j, 0.0, 0.0, 32.0, UNDER);
            let spare = pair_x(&mut j, 140.0, up, 32.0, height);
            let said = j.hold();
            if !under.is_empty() {
                assert!(said.contains(under), "{case}: {said}");
            }
            assert!(said.contains(off), "{case}: {said}");
            assert!(said.contains(&spare), "{case}: the word does not name the spare: {said}");
        }
        // The pair on its floor: the stock reaches under where it lies and
        // under the top of the carrier, and the check of the pair itself holds
        // it. The pair carries the stock, so this row is held the same before
        // and after #9536.
        let mut j = tongue_job(size);
        pair_x(&mut j, 0.0, 0.0, 32.0, UNDER);
        pair_x(&mut j, 140.0, 0.0, 32.0, 18.0);
        let holds: Vec<String> = j
            .found()
            .into_iter()
            .filter(|(level, _)| *level == Level::Hold)
            .map(|(_, what)| what)
            .collect();
        assert_eq!(holds.len(), 2, "{size}, the pair on its floor: {holds:?}");
        assert!(holds.iter().any(|w| w.contains("3.000 mm under where it lies")), "{size}, the pair on its floor: {holds:?}");
        assert!(holds.iter().any(|w| w.contains("3.000 mm under its top")), "{size}, the pair on its floor: {holds:?}");
        assert!(holds.iter().all(|w| !w.contains("off its floor")), "{size}, the pair on its floor: {holds:?}");
    }
}
