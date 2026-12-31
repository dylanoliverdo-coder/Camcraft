//! #8305: a part that touches on one strip only does not lie flat, in a vise or on
//! parallels, and the fit is refused by name.
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// A block 14 mm wide along X (`long_x` false) or Y, with a 4 mm strip at one
/// side left standing and the rest cut 10 mm lower; turned over, only the
/// strip touches, and the weight is not over it.
pub(super) fn on_a_strip(long_x: bool) -> (World, History) {
    let (dx, dy) = if long_x { (53.72, 14.0) } else { (14.0, 53.72) };
    let high = if long_x { Point3::new(26.86, -3.0, 29.0) } else { Point3::new(-3.0, 26.86, 29.0) };
    let strip = cube(Point3::new(-0.5 * dx, -0.5 * dy, 0.0), high);
    let (world, mut h) = bare(Some(strip), Some(AlignPreset::FlipX), StockShape::Box { dx, dy, dz: 29.0 });
    activate(&world, &mut h, "Setup1");
    op(&world, &mut h, "Step", part(), contour(29.0, 19.0));
    activate(&world, &mut h, "Setup2");
    (world, h)
}

#[test]
fn a_part_that_tips_is_refused_by_name() {
    let (world, _) = on_a_strip(false);
    let why = fit(&world, 0.0).err().expect("only the strip touches the floor");
    assert!(why.contains("does not lie flat") && why.contains("place the vise by position"), "{why}");
}

#[test]
fn parallels_under_a_part_that_is_not_flat_are_refused_by_name() {
    let (world, mut h) = on_a_strip(true);
    let all = held_stock::box_to_hold(&world, Some("Setup2"), "the vise to").expect("known");
    let p = low_vise(25.0).with_opening(14.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup2"), VisePlacement::At(at(0.0, all.max.y, all.min.z))).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let par = Accessory::default_of("parallels").expect("parallels");
    let place = AccessoryPlacement::UnderStockInVise { vise, above: 10.0 };
    let why = InsertAccessory::new(&world, &par, Some("Setup2"), place).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("not flat over the parallels"), "{why}");
}
