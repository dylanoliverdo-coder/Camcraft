//! What nobody can say is not said, and what CamCraft did not place is not touched.
//! Provenance: our own tests.

use super::*;

#[path = "vise_blocks_tests.rs"]
mod blocks;
#[path = "vise_angle_tests.rs"]
mod angle;

/// Parallels beside the end of the stock carry nothing: no word on them.
#[test]
fn no_good_word_on_parallels_beside_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    assert!(j.fact(&v).sound().is_some());
    let bars = j.bars().remove(0);
    let z = j.pos(&bars)[2];
    j.place(&bars, at(130.0, 0.0, z));
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// A small block that was imported over the vise has no jaws.
#[test]
fn no_good_word_on_an_imported_shape() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0))).expect("imported"));
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// A block along X with the profile `ring` (Y, Z), which `tris` fill.
fn along_x(ring: &[(f64, f64)], tris: &[(usize, usize, usize)]) -> Mesh {
    let mut t = Vec::new();
    let mut add = |a, b, c| t.push(crate::geometry::Triangle::new(a, b, c));
    let at = |x: f64, i: usize| Point3::new(x, ring[i].0, ring[i].1);
    for i in 0..ring.len() {
        let k = (i + 1) % ring.len();
        add(at(-50.0, i), at(50.0, k), at(50.0, i));
        add(at(-50.0, i), at(-50.0, k), at(50.0, k));
    }
    for &(a, b, c) in tris {
        add(at(50.0, a), at(50.0, b), at(50.0, c));
        add(at(-50.0, a), at(-50.0, c), at(-50.0, b));
    }
    Mesh::from_facets(t)
}

/// A stock with a rib 40 wide that stands 2 mm out of its underside: the rib is the lowest
/// place between the jaws, and the steps of the jaws carry nothing.
#[test]
fn no_good_word_on_a_stock_that_is_no_box() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, 2.0), (30.0, 2.0), (30.0, 30.0), (-30.0, 30.0), (-30.0, 2.0), (-20.0, 2.0)];
    let tee = along_x(&ring, &[(0, 1, 2), (0, 2, 7), (6, 7, 2), (6, 2, 3), (6, 3, 4), (6, 4, 5)]);
    j.h.execute(&j.w, ImportModel::from_mesh("tee", tee));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "tee".into() }, Location::default()).expect("a stock"));
    let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
    assert!(j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
}

/// A stock with the profile `ring` along X, in place of the block.
fn shaped(j: &mut Job, ring: &[(f64, f64)], tris: &[(usize, usize, usize)]) {
    j.h.execute(&j.w, ImportModel::from_mesh("shape", along_x(ring, tris)));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "shape".into() }, Location::default()).expect("a stock"));
}

/// A block turned 30 degrees about Z has two edges at the jaws: no line says that they closed
/// on it. A block that was turned a quarter is a plain box: 100 between the jaws.
#[test]
fn a_box_at_an_angle_has_no_word_and_one_turned_a_quarter_has() {
    for (deg, good) in [(30.0_f64, None), (0.01, None), (90.0, Some(100.0)), (180.0, Some(60.0))] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let to = Location { rot: quat_from_axis_angle(2, deg.to_radians()), ..Location::default() };
        j.h.execute(&j.w, SetStock::new(&j.w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, to).expect("a stock"));
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        let f = j.fact(&v);
        let wide = f.sound().and(f.wide);
        assert!(wide.is_some() == good.is_some() && wide.zip(good).is_none_or(|(a, b)| (a - b).abs() < 1e-6), "{deg}: {f:?}");
    }
}

/// A script makes the stock 10 mm higher, and the vise still touches it: nobody placed the
/// vise on this stock. No word stands on it, and it does not go with the next one.
#[test]
fn a_vise_is_placed_on_the_stock_of_that_time_only() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 40.0 }, Location::default()).expect("a stock"));
    let f = j.fact(&v);
    assert!(f.seat.is_some() && f.found.is_empty(), "the input state: {f:?}");
    assert!(f.sound().is_none(), "{f:?}");
    assert!(j.follow(100.0, 80.0).moved.is_empty());
    assert!((j.open(&v) - 60.0).abs() < 1e-9);
}

/// A rib 40 wide stands 2 mm out of the underside. On a pair at the jaws the part would hang
/// 2 mm over it: the height is refused with the words of the seat check.
#[test]
fn a_raise_that_leaves_a_gap_is_refused() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, 2.0), (30.0, 2.0), (30.0, 30.0), (-30.0, 30.0), (-30.0, 2.0), (-20.0, 2.0)];
    shaped(&mut j, &ring, &[(0, 1, 2), (0, 2, 7), (6, 7, 2), (6, 2, 3), (6, 3, 4), (6, 4, 5)]);
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("refused").to_string();
    assert!(why.contains("2.000 mm over the parallels"), "{why}");
    assert_eq!(j.file(), was);
}

/// A rim 10 wide stands 5 mm over one end. Turned over, the part would stand on that rim
/// alone and tip out of the vise.
#[test]
fn a_part_that_would_tip_after_the_turn_is_refused() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let ring = [(-30.0, 0.0), (30.0, 0.0), (30.0, 30.0), (20.0, 30.0), (20.0, 25.0), (-30.0, 25.0)];
    shaped(&mut j, &ring, &[(2, 3, 4), (1, 2, 4), (0, 1, 4), (0, 4, 5)]);
    // The jaws run along Y, at the two flat ends.
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStockTurned(90.0));
    assert!(j.fact(&v).seat.is_some() && j.fact(&v).found.is_empty(), "the input state: {:?}", j.fact(&v));
    let was = j.file();
    let why = j.turn([180.0, 0.0, 0.0]).err().expect("refused");
    assert!(why.contains(&v) && why.contains("does not lie flat"), "{why}");
    assert_eq!(j.file(), was);
}

/// The stock set again as it was: the vise and its pair stay as they are, to the last bit,
/// and are the ones of CamCraft as before.
#[test]
fn the_same_stock_again_moves_nothing() {
    for turn in [0.0, 90.0] {
        let made = || {
            let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
            let v = j.vise(&listed("125 mm"), VisePlacement::FitStockTurned(turn));
            j.raise(&v, 20.0);
            (j, v)
        };
        let (mut plain, _) = made();
        let same = plain.block(100.0, 60.0);
        plain.h.execute(&plain.w, same);
        let (mut j, v) = made();
        let said = j.follow(100.0, 60.0);
        assert!(said.moved.is_empty() && said.stayed.is_empty(), "{turn}: {:?} {:?}", said.moved, said.stayed);
        assert_eq!(j.file(), plain.file(), "{turn}: only the stock was written");
        assert!(Fit::stands(&j.w, &v) && j.fact(&v).sound().is_some(), "{turn}");
    }
}

/// Typed and typed back: the numbers are those of CamCraft, the will is the user's. Only
/// an undo of all of it, or a new placement by CamCraft, makes the vise follow again.
#[test]
fn a_type_and_type_back_does_not_revive_the_following() {
    type Step = fn(&mut Job, &str, bool);
    let opening: Step = |j, v, back| j.h.execute(&j.w, SetVise::opening(&j.w, v, if back { 60.0 } else { 66.0 }).expect("opens"));
    let turn: Step = |j, v, back| j.h.execute(&j.w, TurnFixture::new(&j.w, v, 2, if back { -90.0 } else { 90.0 }).expect("turns"));
    let place: Step = |j, v, back| j.place(v, at(if back { 0.0 } else { 4.0 }, 0.0, 0.0));
    for (name, step) in [("opening", opening), ("turn", turn), ("place", place)] {
        let mut j = Job::new(Some("Setup1"), (60.0, 60.0));
        let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
        step(&mut j, &v, false);
        step(&mut j, &v, true);
        assert!(j.follow(70.0, 70.0).moved.is_empty(), "{name}");
        assert!((j.open(&v) - 60.0).abs() < 1e-9, "{name}");
        for _ in 0..3 {
            assert!(j.h.undo(&j.w));
        }
        assert_eq!(j.follow(70.0, 70.0).moved, std::slice::from_ref(&v), "{name}: undone");
    }
    // The parallels that CamCraft put in it, moved and moved back.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let bars = j.bars().remove(0);
    let z = j.pos(&bars)[2];
    j.place(&bars, at(0.0, 5.0, z));
    j.place(&bars, at(0.0, 0.0, z));
    assert!(j.follow(100.0, 70.0).moved.is_empty());
}

fn pair(j: &mut Job, to: Location, spacing: f64) -> String {
    let bars = Accessory::Parallels { height: 15.0, thickness: 3.0, length: 150.0, spacing };
    let cmd = InsertAccessory::new(&j.w, &bars, j.setup, AccessoryPlacement::At(to)).expect("bars");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    name
}

/// Spare bars 10 mm over the stock, and bars under it that a second vise has too: no step
/// takes them away.
#[test]
fn bars_of_the_user_are_never_taken_out() {
    let high = |j: &Job| SetStock::new(&j.w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 50.0 }, Location::default()).expect("a stock");
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let set = high(&j);
    j.h.execute(&j.w, set);
    let p = listed("125 mm").with_opening(60.0);
    let v = j.vise(&p, VisePlacement::At(at(0.0, 30.0, -5.0)));
    let spare = pair(&mut j, at(0.0, 0.0, 60.0), 54.0);
    for above in [10.0, 50.0 - p.jaw_height] {
        let was = j.file();
        let step = RaiseInVise::new(&j.w, j.setup, &v, above);
        assert!(step.as_ref().err().is_some_and(|e| e.to_string().contains(&spare)), "{above}: {:?}", step.err().map(|e| e.to_string()));
        assert!(j.file() == was && j.bars() == [spare.clone()]);
    }

    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let (a, _) = (j.vise(&p, VisePlacement::At(at(-80.0, 30.0, -15.0))), j.vise(&p, VisePlacement::At(at(80.0, 30.0, -15.0))));
    let under = pair(&mut j, at(0.0, 0.0, -15.0), 54.0);
    let step = RaiseInVise::new(&j.w, j.setup, &a, 30.0 - p.jaw_height);
    assert!(step.err().is_some_and(|e| e.to_string().contains(&under)));
}

/// The undo of a pair that was taken out gives the very same file back.
#[test]
fn an_undo_gives_the_same_pair_back() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    j.raise(&v, 6.0);
    let was = j.file();
    let bars = j.bars();
    let moved = j.raise(&v, 30.0 - listed("125 mm").jaw_height);
    assert_eq!(moved, [bars[0].clone(), v.clone()], "the line of the step names the pair that goes");
    assert!(j.bars().is_empty() && j.h.undo(&j.w));
    assert_eq!(j.file(), was);
}

/// Bars that the user put too low and across the fixed jaw: one of them is in a jaw, and the
/// seat check holds the post for it (#9447). A raise would take the vise down over them, and
/// a second pair would stand there: it stops at them by name.
#[test]
fn a_raise_does_not_come_down_over_bars_of_the_user() {
    let stops = |j: &Job, v: &str, bars: &str| {
        let was = j.file();
        let why = RaiseInVise::new(&j.w, j.setup, v, 6.0).err().expect("a second pair").to_string();
        assert!(why.contains(&format!("'{bars}' stands in '{v}'")) && why.contains("take it out first"), "{why}");
        assert!(j.file() == was && j.bars() == [bars.to_owned()]);
    };
    let in_a_jaw = |j: &Job, v: &str, bars: &str| {
        let f = j.fact(v);
        assert!(f.sound().is_none() && f.held().is_some_and(|s| s.what.contains(&format!("'{bars}' stand 34.500 mm in a jaw"))), "{f:?}");
    };
    // The bars stood there from the start.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let bars = pair(&mut j, at(0.0, 34.5, -15.0), 54.0);
    in_a_jaw(&j, &v, &bars);
    stops(&j, &v, &bars);
    // The pair that CamCraft made, slid there by the user. "Put the part in the vise" takes it
    // back between the jaws, and it stays the user's.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    assert_eq!(j.vise(&listed("125 mm"), VisePlacement::FitStock), v);
    j.raise(&v, 5.0);
    assert_eq!(j.bars(), std::slice::from_ref(&bars));
    j.place(&bars, at(0.0, 34.5, -15.0));
    in_a_jaw(&j, &v, &bars);
    stops(&j, &v, &bars);
    j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("seats"));
    assert!(near(j.pos(&bars), [0.0, 0.0, -15.0]) && j.fact(&v).sound().is_some(), "{:?}", j.fact(&v));
    stops(&j, &v, &bars);
    // Out of the way they stop nothing.
    j.place(&bars, at(400.0, 0.0, -15.0));
    j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("down on its floor"));
    j.raise(&v, 5.0);
    assert!(j.bars().len() == 2 && j.fact(&v).steel.len() == 1);
}

/// Low bars of the user stand in the steel of the moving jaw, and the vise is held for them
/// (#10057). A turn, or a wider stock, would open the vise over them: the turn is refused, and
/// the vise stays under the new stock.
#[test]
fn a_vise_does_not_open_over_bars_of_the_user() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let low = Accessory::Parallels { height: 10.0, thickness: 3.0, length: 60.0, spacing: 4.0 };
    let cmd = InsertAccessory::new(&j.w, &low, j.setup, AccessoryPlacement::At(at(0.0, -38.0, -15.0))).expect("bars");
    let bars = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    assert!(!j.fact(&v).steel.contains(&bars) && Fit::stands(&j.w, &v), "the input state");
    let words = format!("the parallels '{bars}' stand 13.000 mm in a jaw");
    assert!(j.fact(&v).held().is_some_and(|s| s.what.contains(&words)), "{:?}", j.fact(&v));
    let was = j.file();
    let why = j.turn([0.0, 0.0, 90.0]).err().expect("refused");
    assert!(why.contains(&words), "{why}");
    assert_eq!(j.file(), was);
    let said = j.follow(100.0, 100.0);
    assert!(said.moved.is_empty() && said.stayed.len() == 1 && said.stayed[0].1.contains(&words), "{:?}", said.stayed);
}

/// Bars that the user had put into the stock, and a vise that is then placed round them: one
/// is in a jaw, and the post is held for the vise (#9447). No line says that it is right.
#[test]
fn no_good_word_beside_bars_in_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let bars = pair(&mut j, at(0.0, 34.5, 0.0), 54.0);
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let f = j.fact(&v);
    assert!(f.placed && f.steel == [bars.clone()] && f.sound().is_none(), "{f:?}");
    assert!(f.held().is_some_and(|s| s.what.contains(&format!("'{bars}' stand 34.500 mm in a jaw"))), "{f:?}");
}

/// A stock 60 wide with a head 80 wide past the end of the jaws: the page says the width that
/// stands between the jaws.
#[test]
fn the_width_is_the_one_between_the_jaws() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let ring = [(-100.0, -30.0), (80.0, -30.0), (80.0, -40.0), (120.0, -40.0), (120.0, 40.0), (80.0, 40.0), (80.0, 30.0), (-100.0, 30.0)];
    let bar = along_x(&ring, &[(0, 1, 6), (0, 6, 7), (2, 3, 1), (1, 3, 6), (6, 3, 4), (6, 4, 5)]);
    // The profile lies in X and Y, and the bar stands 100 high on Z 0.
    let up = |p: Point3| Point3::new(p.y, p.z, p.x + 50.0);
    let bar = Mesh::from_facets(bar.facets.iter().map(|t| crate::geometry::Triangle::new(up(t.a), up(t.b), up(t.c))).collect::<Vec<_>>());
    j.h.execute(&j.w, ImportModel::from_mesh("bar", bar));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "bar".into() }, Location::default()).expect("a stock"));
    let v = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(at(0.0, 30.0, 0.0)));
    let f = j.fact(&v);
    assert!(f.wide.is_some_and(|w| (w - 60.0).abs() < 1e-6) && f.seat.is_some(), "{f:?}");
}

/// Steel of a file that the user let into a jaw was in the space of the vise before: it is the
/// user's own, and does not stop a raise. In the bed, steel of a file (#10164) and a block
/// (#9674) are holds of the seat check, and each stops the raise by its name.
#[test]
fn what_shared_a_space_before_stops_nothing() {
    let let_in = |min: Point3, max: Point3| {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        j.h.execute(&j.w, ImportModel::from_mesh("Stop", cube(min, max)));
        j.h.execute(&j.w, crate::commands::TagFixture::new(&j.w, "Stop", j.setup).expect("a fixture"));
        (j, v)
    };
    let (mut j, v) = let_in(Point3::new(50.0, 35.0, 5.0), Point3::new(60.0, 45.0, 15.0));
    let moved = j.raise(&v, 5.0);
    assert!(moved.contains(&v) && !moved.contains(&"Stop".to_owned()) && j.fact(&v).seat.is_some(), "{moved:?}");

    let (j, v) = let_in(Point3::new(70.0, -5.0, -40.0), Point3::new(80.0, 5.0, -30.0));
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("a file in the bed").to_string();
    assert!(why.contains("the fixture 'Stop' stands 10.000 mm in the bed of the vise"), "{why}");
    assert_eq!(j.file(), was);

    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let stop = Accessory::Block { length: 10.0, width: 10.0, height: 10.0 };
    let cmd = InsertAccessory::new(&j.w, &stop, j.setup, AccessoryPlacement::At(at(75.0, 0.0, -40.0))).expect("a block");
    let stop = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("a block in the bed").to_string();
    assert!(why.contains(&format!("the block '{stop}' stands 10.000 mm in the bed of the vise")), "{why}");
    assert_eq!(j.file(), was);
}
