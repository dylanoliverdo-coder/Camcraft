//! #9536: a higher spare pair inside the width of a vise without soft jaws
//! does not stand the seat of a correct seat, a higher pair under the stock
//! still gives the finding, and a spare that is off the floor of the vise is
//! judged. The carrying test reads each pair where the stock stands over it,
//! not at the full opening of the vise.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory.

use super::*;

use camcraft_app::commands::SeatFixture;

/// The middle of the stock across the jaws of the vise: the frame of a vise
/// with a fixed jaw is at that jaw, and a pair at `old_place` stands at the
/// middle of the stock (the pin of #9447 proves the place).
fn middle_dy(j: &Job, size: &str) -> f64 {
    if size == FIXED { -0.5 * j.params().opening } else { 0.0 }
}

/// A pair of `height` at `x` along the jaws from the middle of the stock,
/// `dy` across the jaws, standing `up` over the floor of the vise.
fn pair_x(j: &mut Job, x: f64, dy: f64, spacing: f64, height: f64, up: f64) -> String {
    let par = Accessory::default_of("parallels")
        .expect("kind")
        .with_dim("height", height)
        .expect("dim")
        .with_dim("thickness", 5.0)
        .expect("dim")
        .with_dim("spacing", spacing)
        .expect("dim")
        .with_dim("length", 60.0)
        .expect("dim");
    let v = j.pose(&j.vise);
    let d = quat_rotate_point(v.rot, Point3::new(x, dy, 0.0));
    let at = Location { pos: Point3::new(v.pos.x + d.x, v.pos.y + d.y, v.pos.z + up), rot: v.rot };
    let cmd = InsertAccessory::new(&j.world, &par, None, AccessoryPlacement::At(at)).expect("pair");
    let name = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    name
}

/// The holds of one vise, in words.
fn holds(world: &World) -> Vec<String> {
    seat_check::findings(world)
        .into_iter()
        .filter(|f| f.level == Level::Hold)
        .map(|f| f.what)
        .collect()
}

/// The case of the issue: a correct seat, and a higher pair inside the width
/// of the vise with no stock over it. The seat reads no finding from it, and
/// Seat fixture does not move the vise.
#[test]
fn a_higher_spare_inside_the_width_does_not_stand_the_seat_low() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
        let h = j.params().jaw_height + ABOVE - TALL;
        let dy = middle_dy(&j, size);
        // The correct pair: the fit drops the vise, so the stock lies on it
        // and no steel stands inside the stock.
        j.fitted(5.0);
        let spare = pair_x(&mut j, 65.0, dy, 34.0, h + 3.0, 0.0);
        let holds = holds(&j.world);
        assert!(holds.is_empty(), "{size}: the spare {spare} gave a finding: {holds:?}");
        let before = j.pose(&j.vise);
        match SeatFixture::new(&j.world, &j.vise) {
            Err(_) => {}
            Ok(cmd) => j.h.execute(&j.world, cmd),
        }
        let after = j.pose(&j.vise);
        assert!((after.pos.z - before.pos.z).abs() < 1e-6, "{size}: the seat moved the vise for the spare {spare}: {before:?} {after:?}");
    }
}

/// A higher pair under the stock still gives the finding: the stock stands
/// over its bars, so the seat reads it.
#[test]
fn a_higher_pair_under_the_stock_still_gives_the_finding() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
        let h = j.params().jaw_height + ABOVE - TALL;
        let dy = middle_dy(&j, size);
        j.fitted(5.0);
        // The spare stands sunk: its top lies at the bottom of the stock, and
        // its bars still carry it.
        pair_x(&mut j, 0.0, dy, 10.0, h + 3.0, -3.0);
        let holds = holds(&j.world);
        assert_eq!(holds.len(), 1, "{size}: {holds:?}");
        assert!(holds[0].contains("3.000 mm under the top of the parallels"), "{size}: {}", holds[0]);
    }
}

/// A spare inside the width that is off the floor of the vise is judged, and
/// its height says nothing about the seat.
#[test]
fn a_spare_inside_the_width_that_is_off_its_floor_is_judged() {
    for size in [FIXED, CENTRED] {
        let mut j = job(size, (60.0, 44.0), (0.0, 0.0), VisePlacement::FitStock);
        let h = j.params().jaw_height + ABOVE - TALL;
        let dy = middle_dy(&j, size);
        j.fitted(5.0);
        let spare = pair_x(&mut j, 65.0, dy, 34.0, h + 3.0, 1.0);
        let holds = holds(&j.world);
        assert_eq!(holds.len(), 1, "{size}: {holds:?}");
        assert!(holds[0].contains("1.000 mm off its floor"), "{size}: {}", holds[0]);
        assert!(holds[0].contains(&spare), "{size}: the word does not name the spare: {}", holds[0]);
        assert!(!holds[0].contains("under the top"), "{size}: the height of the spare stood the seat: {}", holds[0]);
    }
}
