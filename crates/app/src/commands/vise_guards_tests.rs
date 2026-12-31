//! The doors that write a place by another command than the place form, and each reading
//! behind a good word, one by one.
//! Provenance: our own tests.

use flecs_ecs::core::EntityViewGet;

use super::*;
use crate::commands::{ConfirmHang, InsertPlate, PlaceOnPlate, PlatePlacement};
use crate::plate::MountAt;
use crate::schema::FixtureDef;
use crate::seat_check::facts::Stock;
use crate::vise_print::{between, owns};

fn there(j: &Job, name: &str) -> flecs_ecs::prelude::Entity {
    model::find_by_name(&j.w, name).expect("there")
}

fn shifted(to: Location, by: [f64; 3]) -> Location {
    Location { pos: Point3::new(to.pos.x + by[0], to.pos.y + by[1], to.pos.z + by[2]), ..to }
}

/// The pair of CamCraft goes on a plate, and the plate brings it back to the very place
/// where CamCraft had it: it is the user's from the first move on.
#[test]
fn a_plate_that_carries_the_pair_back_does_not_give_the_mark_back() {
    let (mut j, v, bars) = raised();
    let home = stands(&j, &bars);
    let plate = crate::plate::preset("400 x 300 mm").expect("listed").params();
    let cmd = InsertPlate::new(&j.w, &plate, j.setup, PlatePlacement::At(at(600.0, 0.0, 0.0))).expect("a plate");
    let plate = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    let holes = ('A'..='P').flat_map(|c| (1..16).map(move |n| format!("{c}{n}")));
    let on = holes.filter_map(|hole| PlaceOnPlate::new(&j.w, &bars, &plate, MountAt::Hole(hole), 0.0).ok()).next().expect("a hole that takes them");
    j.h.execute(&j.w, on);
    assert!(def(&j, &bars).fitted.is_none() && !Fit::stands(&j.w, &v), "on the plate they are the user's");
    let (now, under) = (stands(&j, &bars), stands(&j, &plate));
    j.place(&plate, shifted(under, [home.pos.x - now.pos.x, home.pos.y - now.pos.y, home.pos.z - now.pos.z]));
    assert!(near(j.pos(&bars), [home.pos.x, home.pos.y, home.pos.z]), "back at the old place: {:?}", j.pos(&bars));
    refused(&j, &v, &bars, "carried back by a plate");
    // Undo of both gives the pair of CamCraft back.
    assert!(j.h.undo(&j.w) && j.h.undo(&j.w) && owns(&j.w, &v, &bars) && Fit::stands(&j.w, &v));
}

/// Half a hundredth of a millimetre, typed: a move of the user as any other.
#[test]
fn a_small_move_is_a_move() {
    let (mut j, v, bars) = raised();
    let to = stands(&j, &bars);
    j.place(&bars, shifted(to, [0.005, 0.0, 0.0]));
    assert!(def(&j, &bars).fitted.is_none() && !owns(&j.w, &v, &bars) && !Fit::stands(&j.w, &v));
}

/// A file that a hand changed, or a door that writes past the commands: the mark is there,
/// and the pair or the vise does not stand as it was written down.
#[test]
fn a_mark_counts_only_where_the_thing_stands_as_written() {
    type Raw = fn(&Job, &str);
    let doors: [(&str, Raw); 3] = [
        ("place", |j, n| {
            let to = shifted(stands(j, n), [4.0, 0.0, 0.0]);
            there(j, n).entity_view(&j.w).set(to);
        }),
        ("turn", |j, n| {
            let to = Location { rot: quat_from_axis_angle(2, std::f64::consts::PI), ..stands(j, n) };
            there(j, n).entity_view(&j.w).set(to);
        }),
        ("mesh", |j, n| {
            let mut steel = model::facets_of(&j.w, &there(j, n)).expect("steel").to_vec();
            steel.extend(cube(Point3::new(300.0, 0.0, 0.0), Point3::new(310.0, 10.0, 10.0)).facets.iter().copied());
            model::set_facets(&j.w, &there(j, n), steel.into());
        }),
    ];
    for (what, door) in doors {
        let (j, v, bars) = raised();
        assert!(owns(&j.w, &v, &bars) && Fit::stands(&j.w, &v), "the input state");
        door(&j, &bars);
        assert!(def(&j, &bars).fitted.is_some() && !owns(&j.w, &v, &bars), "bars, {what}");
        assert!(!Fit::stands(&j.w, &v), "the vise of the bars, {what}");
        let (j, v, bars) = raised();
        door(&j, &v);
        assert!(!Fit::stands(&j.w, &v) && owns(&j.w, &v, &bars), "the vise, {what}");
    }
    // Other sizes over the old mesh: no step writes over it.
    let (j, v, bars) = raised();
    there(&j, &bars).entity_view(&j.w).try_get::<&mut FixtureDef>(|d| {
        if let Some(Accessory::Parallels { length, .. }) = &mut d.accessory {
            *length -= 1.0;
        }
    });
    assert!(!owns(&j.w, &v, &bars));
    refused(&j, &v, &bars, "other sizes");
}

/// Bars that stick out of the vise at both ends stand in it.
#[test]
fn long_bars_stand_in_the_vise() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let long = Accessory::Parallels { height: 15.0, thickness: 3.0, length: 400.0, spacing: 54.0 };
    let cmd = InsertAccessory::new(&j.w, &long, j.setup, AccessoryPlacement::At(at(0.0, 0.0, 0.0))).expect("bars");
    let bars = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    assert!(between(&j.w, &v).iter().any(|(n, _)| *n == bars));
}

/// Nothing under the part: it hangs by the word of the user, and is on no floor.
#[test]
fn a_part_that_hangs_is_on_no_floor() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -5.0));
    j.h.execute(&j.w, ConfirmHang::new(&j.w, &v).expect("the word"));
    assert_eq!(j.fact(&v).seat.map(|s| s.on), Some(On::Hangs));
    let why = j.turn([0.0, 0.0, 180.0]).err().expect("refused");
    assert!(why.contains("with nothing under it, by your word"), "{why}");
}

/// One jaw touches and the other stands 5 mm off, on each side: the vise does not have the
/// stock, and a turn says how far it is open.
#[test]
fn one_jaw_is_not_a_hold() {
    for y in [30.0, 35.0] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        let v = j.vise(&listed("125 mm").with_opening(65.0), VisePlacement::At(at(0.0, y, 0.0)));
        assert!(j.fact(&v).seat.is_none(), "{y}: {:?}", j.fact(&v));
        let why = j.turn([0.0, 0.0, 180.0]).err().expect("refused");
        assert!(why.contains("open 65.000 mm, and the stock there is 60.000 mm"), "{y}: {why}");
    }
}

/// Each of the three things that a good word needs, taken away alone.
#[test]
fn a_good_word_needs_all_three() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let good = j.fact(&v);
    assert!(good.sound().is_some());
    j.place(&v, at(0.0, 30.0, -5.0));
    let found = j.fact(&v).found;
    assert!(!found.is_empty(), "the input state");
    for (what, f) in [
        ("a finding", ViseFact { found, ..good.clone() }),
        ("not placed", ViseFact { placed: false, ..good.clone() }),
        ("another stock", ViseFact { stock: Stock::Other, ..good.clone() }),
    ] {
        assert!(f.sound().is_none(), "{what}");
    }
}

/// A height typed for a vise that stands at the side, beside one that holds the part: it
/// would hold nothing after the step too.
#[test]
fn a_vise_at_the_side_does_not_raise_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let spare = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(at(500.0, 30.0, 0.0)));
    assert!(j.fact(&spare).spare, "the input state");
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &spare, 5.0).err().expect("refused").to_string();
    assert!(why.contains(&spare), "{why}");
    assert_eq!(j.file(), was);
}

/// Two vises that CamCraft placed hold a bar 400 long, the small one under its middle. The stock gets 200 wide: the small
/// one cannot go along and stays, and the large one goes.
#[test]
fn the_vise_that_can_goes_without_the_one_that_cannot() {
    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let mut put = |size: &str, x: f64| {
        let v = j.vise(&listed(size).with_opening(60.0), VisePlacement::At(at(x, 30.0, -4.0)));
        j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("seats"));
        assert!(Fit::stands(&j.w, &v), "the input state");
        v
    };
    let (small, large) = (put("125 mm", -70.0), put("200 mm", 150.0));
    let said = j.follow(400.0, 200.0);
    assert_eq!((said.moved, said.stayed.iter().map(|s| s.0.clone()).collect::<Vec<_>>()), (vec![large], vec![small]), "{:?}", said.stayed);
}

/// The user slid the vise across its jaws: the pair of CamCraft in it is beside the middle
/// of the jaws, and no turn puts it right in silence.
#[test]
fn a_pair_off_the_middle_of_the_jaws_stops_the_turn() {
    let (mut j, v, bars) = raised();
    let to = stands(&j, &v);
    j.place(&v, shifted(to, [0.0, 2.0, 0.0]));
    assert!(owns(&j.w, &v, &bars), "the input state");
    let why = j.turn([0.0, 0.0, 180.0]).err().expect("refused");
    assert!(why.contains(&bars) && why.contains("does not stand against both jaws"), "{why}");
}

/// A block of another setup stands on the very place of the pair. The user moves the block:
/// the vise and its pair are not touched by that.
#[test]
fn a_touch_of_another_thing_on_the_same_place_ends_nothing() {
    let (mut j, v, bars) = raised();
    let home = stands(&j, &bars);
    j.h.execute(&j.w, crate::commands::CreateSetup::new(&j.w, Some("Setup2"), None).expect("Setup2"));
    let block = Accessory::Block { length: 10.0, width: 10.0, height: 10.0 };
    let cmd = InsertAccessory::new(&j.w, &block, Some("Setup2"), AccessoryPlacement::At(home)).expect("a block");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    assert_eq!(stands(&j, &name), home, "the input state");
    j.place(&name, shifted(home, [50.0, 0.0, 0.0]));
    assert!(owns(&j.w, &v, &bars) && Fit::stands(&j.w, &v));
}

/// The pair of CamCraft in one vise reaches into a second one, which the user put beside it:
/// a step would take it from under the part there too.
#[test]
fn a_pair_that_reaches_into_a_second_vise_stays() {
    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let p = listed("125 mm").with_opening(60.0);
    let one = j.vise(&p, VisePlacement::At(at(-70.0, 30.0, 0.0)));
    j.raise(&one, 5.0);
    let (bars, z) = (j.bars().remove(0), j.pos(&one)[2]);
    let two = j.vise(&p, VisePlacement::At(at(80.0, 30.0, z)));
    assert!(owns(&j.w, &one, &bars) && [&one, &two].iter().all(|v| j.fact(v).steel == [bars.clone()]), "the input state");
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &one, 6.0).err().expect("refused").to_string();
    assert!(why.contains(&format!("'{bars}' stands in '{two}' too")), "{why}");
    assert_eq!(j.file(), was);
}

/// Two vises that hold one bar, each with a pair of its own: each pair is made for one of
/// them, and a height typed for one changes its own pair.
#[test]
fn each_vise_has_its_own_pair() {
    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let p = listed("125 mm").with_opening(60.0);
    let one = j.vise(&p, VisePlacement::At(at(-70.0, 30.0, 0.0)));
    j.raise(&one, 5.0);
    let first = j.bars().remove(0);
    let two = j.vise(&p, VisePlacement::At(at(100.0, 30.0, 0.0)));
    j.raise(&two, 5.0);
    let second = j.bars().into_iter().find(|n| *n != first).expect("its own pair");
    assert!(owns(&j.w, &one, &first) && owns(&j.w, &two, &second));
    assert!(!owns(&j.w, &one, &second) && !owns(&j.w, &two, &first));
    assert_eq!(j.raise(&two, 6.0), [second, two]);
}

/// The pair is deleted, by the page or by the Browser, and the user makes one that is equal:
/// the vise is not as CamCraft placed it any more.
#[test]
fn a_vise_whose_pair_was_deleted_stands_as_the_user_left_it() {
    for page in [false, true] {
        let (mut j, v, bars) = raised();
        let (a, to) = (def(&j, &bars).accessory.expect("bars"), stands(&j, &bars));
        if page {
            j.h.execute(&j.w, crate::commands::DeleteFixture::new(&j.w, &bars).expect("deletes"));
        } else {
            delete(&mut j, &bars);
        }
        j.h.execute(&j.w, InsertAccessory::new(&j.w, &a, j.setup, AccessoryPlacement::At(to)).expect("bars"));
        assert!(!Fit::stands(&j.w, &v), "page {page}");
        assert!(j.h.undo(&j.w) && j.h.undo(&j.w) && Fit::stands(&j.w, &v), "page {page}: undone");
    }
}

/// What another vise gives the part to lie on: its floor and the pair in it, and nothing of
/// the ones that an import made to another shape.
#[test]
fn an_imported_shape_supports_nothing() {
    let feet = |j: &Job| crate::commands::vise_refit::supports(&crate::commands::rehearsal::placed_in(&j.w, j.setup), "another vise").len();
    let block = || cube(Point3::new(-5.0, -5.0, -60.0), Point3::new(5.0, 5.0, -50.0));
    let (mut j, v, bars) = raised();
    assert_eq!(feet(&j), 3, "the floor and two bars");
    j.h.execute(&j.w, UpdateModel::new(&j.w, &bars, block()).expect("imported"));
    assert_eq!(feet(&j), 1, "the floor");
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, block()).expect("imported"));
    assert_eq!(feet(&j), 0);
}

/// The bars of the user are mounted on a plate and stand right; only the vise is 3 mm too
/// high. "Put the part in the vise" moves the vise, and the bars keep their mount: they go
/// with the plate as before.
#[test]
fn a_seat_keeps_the_mount_of_bars_that_stand_right() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(at(0.0, 30.0, -12.0)));
    let bars = pair(&mut j, at(0.0, 0.0, -15.0), 54.0);
    let plate = crate::plate::preset("400 x 300 mm").expect("listed").params();
    let cmd = InsertPlate::new(&j.w, &plate, j.setup, PlatePlacement::At(at(-125.0, -125.0, -15.0))).expect("a plate");
    let plate = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    j.h.execute(&j.w, PlaceOnPlate::new(&j.w, &bars, &plate, MountAt::Hole("C3".into()), 0.0).expect("a mount"));
    assert!(near(j.pos(&bars), [0.0, 0.0, -15.0]), "the input state: {:?}", j.pos(&bars));
    let mount = def(&j, &bars).plate.mount;
    assert!(mount.is_some());
    let seat = SeatFixture::new(&j.w, &v).expect("seats");
    assert_eq!(seat.moved(), std::slice::from_ref(&v));
    j.h.execute(&j.w, seat);
    assert!(near(j.pos(&v), [0.0, 30.0, -15.0]) && def(&j, &bars).plate.mount == mount, "{:?}", j.pos(&v));
    let to = stands(&j, &plate);
    j.place(&plate, shifted(to, [10.0, 0.0, 0.0]));
    assert!(near(j.pos(&bars), [10.0, 0.0, -15.0]), "{:?}", j.pos(&bars));
}

/// The vise is mounted on a plate where it stood. The height of now, typed again, moves it
/// by nothing and takes it off the plate: the step names it.
#[test]
fn a_step_names_what_it_takes_off_a_plate() {
    let (mut j, v, _) = raised();
    let home = stands(&j, &v);
    let plate = crate::plate::PlateParams { length: 800.0, width: 800.0, ..crate::plate::preset("400 x 300 mm").expect("listed").params() };
    // The hole H8 is 375 from both sides, and the vise stands on its bed.
    let to = at(home.pos.x - 375.0, home.pos.y - 375.0, home.pos.z - listed("125 mm").base_height);
    let cmd = InsertPlate::new(&j.w, &plate, j.setup, PlatePlacement::At(to)).expect("a plate");
    let plate = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    j.h.execute(&j.w, PlaceOnPlate::new(&j.w, &v, &plate, MountAt::Hole("H8".into()), 0.0).expect("a mount"));
    assert!(def(&j, &v).plate.mount.is_some() && near(j.pos(&v), [home.pos.x, home.pos.y, home.pos.z]), "the input state: {:?}", j.pos(&v));
    let moved = j.raise(&v, 25.0);
    assert_eq!(moved.contains(&v), def(&j, &v).plate.mount.is_none(), "{moved:?}");
    assert!(moved.contains(&v), "{moved:?}");
}
