//! Who placed a vise, what stands true of its hold, and that a step is right as a whole
//! setup or leaves no trace. Numbers worked out by hand on a stock 100 x 60 x 30 at Z 0.
//! Provenance: our own tests.

use crate::accessory::Accessory;
use crate::commands::vise_follow::StockInVise;
use crate::commands::vise_raise::RaiseInVise;
use crate::commands::vise_refit::{TurnInVise, grip_step};
use crate::commands::vise_turn_place::{TurnAdvice, TurnAndPlace, advice, part_angles, part_lies};
use crate::commands::{
    AccessoryPlacement, AlignPartToSetup, CreateSetup, History, ImportModel, InsertAccessory, InsertVise, MoveFixture, SeatFixture, SetStock, SetVise, TurnFixture,
    UpdateModel, VisePlacement,
};
use crate::geometry::{Mesh, Point3, cube, quat_from_axis_angle};
use crate::schema::Location;
use crate::seat_check::facts::{On, ViseFact, vise_facts};
use crate::setup_turn::TurnPivot;
use crate::stock::StockShape;
use crate::vise::{self, ViseParams};
use crate::vise_print::Fit;
use crate::world::new_world;
use crate::{fixture, model, project};

type World = flecs_ecs::prelude::World;

#[path = "vise_claims_tests.rs"] mod claims;
#[path = "vise_own_tests.rs"] mod own;

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Location::default() }
}

struct Job {
    w: World,
    h: History,
    setup: Option<&'static str>,
}

impl Job {
    /// The part and its stock, of one size, in a named setup or in none.
    fn new(setup: Option<&'static str>, (dx, dy): (f64, f64)) -> Self {
        let mut j = Self { w: new_world(), h: History::default(), setup };
        let part = cube(Point3::new(-0.5 * dx, -0.5 * dy, 0.0), Point3::new(0.5 * dx, 0.5 * dy, 30.0));
        j.h.execute(&j.w, ImportModel::from_mesh("part", part));
        if let Some(name) = setup {
            j.h.execute(&j.w, CreateSetup::new(&j.w, Some(name), None).expect("a setup"));
        }
        let block = j.block(dx, dy);
        j.h.execute(&j.w, block);
        j
    }

    fn block(&self, dx: f64, dy: f64) -> SetStock {
        SetStock::new(&self.w, StockShape::Box { dx, dy, dz: 30.0 }, Location::default()).expect("a stock")
    }

    fn vise(&mut self, p: &ViseParams, to: VisePlacement) -> String {
        let cmd = InsertVise::new(&self.w, p, self.setup, to).expect("a vise");
        let name = cmd.name().to_owned();
        self.h.execute(&self.w, cmd);
        name
    }

    fn follow(&mut self, dx: f64, dy: f64) -> StockSaid {
        let step = StockInVise::new(&self.w, self.setup, self.block(dx, dy));
        let said = StockSaid { moved: step.moved().to_vec(), stayed: step.stayed().to_vec() };
        self.h.execute(&self.w, step);
        said
    }

    fn raise(&mut self, vise: &str, above: f64) -> Vec<String> {
        let cmd = RaiseInVise::new(&self.w, self.setup, vise, above).expect("raises");
        let moved = cmd.moved().to_vec();
        self.h.execute(&self.w, cmd);
        moved
    }

    fn place(&mut self, name: &str, to: Location) {
        self.h.execute(&self.w, MoveFixture::new(&self.w, name, to).expect("a place"));
    }

    fn fact(&self, vise: &str) -> ViseFact {
        vise_facts(&self.w, self.setup).into_iter().find(|f| f.vise == vise).expect("a vise")
    }

    fn pos(&self, name: &str) -> [f64; 3] {
        let p = model::transform_of(&self.w, &model::find_by_name(&self.w, name).expect("there")).expect("placed").pos;
        [p.x, p.y, p.z]
    }

    fn open(&self, name: &str) -> f64 {
        let e = model::find_by_name(&self.w, name).expect("there");
        fixture::def_of(&self.w, &e).and_then(|d| d.vise).expect("a vise").opening
    }

    fn bars(&self) -> Vec<String> {
        let of = |e: &flecs_ecs::prelude::Entity| fixture::def_of(&self.w, e).is_some_and(|d| matches!(d.accessory, Some(Accessory::Parallels { .. })));
        fixture::tagged(&self.w, self.setup).into_iter().filter(|(_, e)| of(e)).map(|(n, _)| n).collect()
    }

    fn file(&self) -> String {
        project::save_text(&self.w).expect("saves")
    }

    fn turn(&self, deg: [f64; 3]) -> Result<TurnInVise, String> {
        TurnInVise::new(&self.w, self.setup.expect("a named setup"), deg, TurnPivot::PartCentre).map_err(|e| e.to_string())
    }
}

struct StockSaid {
    moved: Vec<String>,
    stayed: Vec<(String, String)>,
}

fn listed(size: &str) -> ViseParams {
    vise::size(size).expect("a listed vise").half_open()
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

/// A shape that the user imported over a built-in vise stays: a stop on the jaw is in
/// the way of the tool, and a new vise from the size table has none.
#[test]
fn an_imported_shape_is_never_replaced() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let e = model::find_by_name(&j.w, &v).expect("there");
    let mut steel = listed("125 mm").with_opening(60.0).mesh().expect("a mesh");
    steel.extend(cube(Point3::new(70.0, -20.0, 20.0), Point3::new(80.0, 0.0, 60.0)).facets.iter().copied());
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, Mesh::from_facets(steel.clone())).expect("imported"));
    let kept = |j: &Job| model::facets_of(&j.w, &e).expect("steel")[..] == steel[..];
    assert!(kept(&j));
    for (dx, dy) in [(140.0, 60.0), (140.0, 80.0)] {
        assert!(j.follow(dx, dy).moved.is_empty());
        assert!(kept(&j) && near(j.pos(&v), [0.0, 30.0, 0.0]), "{dx} x {dy}");
    }
    // The part turns, and that shape stays and is named.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, Mesh::from_facets(steel)).expect("imported"));
    let was = j.file();
    assert_eq!(j.turn([0.0, 0.0, 90.0]).expect("turns").left(), std::slice::from_ref(&v));
    assert!(RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("refused").to_string().contains("has an imported shape"));
    assert_eq!(j.file(), was);
    // The undo of the import gives the vise of the fit back.
    assert!(j.h.undo(&j.w) && Fit::stands(&j.w, &v));
    assert_eq!(j.follow(100.0, 80.0).moved, [v]);
}

/// A vise with a step of 3 mm: the stock lies on the step. Slid 500 along the stock it
/// holds nothing, and nothing good is said of it.
#[test]
fn an_empty_vise_has_no_grip() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
    let f = j.fact(&v);
    let seat = f.sound().expect("it holds");
    assert!((seat.grip - 3.0).abs() < 1e-6 && seat.on == On::Step && f.wide.is_some_and(|w| (w - 60.0).abs() < 1e-6), "{f:?}");
    j.place(&v, at(500.0, 0.0, 0.0));
    let f = j.fact(&v);
    assert!(f.spare && f.seat.is_none() && f.wide.is_none() && f.above.is_none() && !f.found.is_empty(), "{f:?}");
    // Tilted at the side it holds nothing too; tilted under the stock nobody can say.
    let tilt = quat_from_axis_angle(0, 0.2);
    j.place(&v, Location { rot: tilt, ..at(500.0, 0.0, 0.0) });
    assert!(j.fact(&v).spare && j.turn([0.0, 0.0, 90.0]).is_ok());
    j.place(&v, Location { rot: tilt, ..at(0.0, 0.0, 0.0) });
    assert!(!j.fact(&v).spare && j.turn([0.0, 0.0, 90.0]).err().expect("refused").contains("is tilted"));
}

/// The new vise would stand where the first one closes on the turned stock.
#[test]
fn a_second_vise_never_comes_into_the_first() {
    let mut j = Job::new(Some("Setup1"), (80.0, 150.0));
    let first = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let (was, small) = (j.file(), listed("100 mm"));
    let why = TurnAndPlace::new(&j.w, "Setup1", &small, 0.0).err().expect("refused").to_string();
    assert!(why.contains(&first) && why.contains("would stand in the space of"), "{why}");
    let Some(TurnAdvice::TurnRefused { why, .. }) = advice(&j.w, &small, Some("Setup1"), 0.0) else { panic!("not offered") };
    assert!(why.contains(&first), "{why}");
    assert_eq!(j.file(), was);
}

/// By any door: the place form, a quarter turn, a locate, a typed opening. The vise
/// stays, and an undo of that gives the placement of CamCraft back.
#[test]
fn what_the_user_did_makes_it_a_placement_of_the_user() {
    type Door = fn(&mut Job, &str);
    let doors: [(&str, Door); 4] = [
        ("place", |j, v| j.place(v, at(3.0, 0.0, 0.0))),
        ("turn", |j, v| {
            let cmd = TurnFixture::new(&j.w, v, 2, 90.0).expect("turns");
            j.h.execute(&j.w, cmd);
        }),
        ("locate", |j, v| {
            let cmd = MoveFixture::locating(&j.w, v, at(0.0, 2.0, 0.0)).expect("locates");
            j.h.execute(&j.w, cmd);
        }),
        ("opening", |j, v| {
            let cmd = SetVise::opening(&j.w, v, 66.0).expect("opens");
            j.h.execute(&j.w, cmd);
        }),
    ];
    for (door, open) in doors {
        let mut j = Job::new(Some("Setup1"), (60.0, 60.0));
        let v = j.vise(&grip_step(3.0), VisePlacement::FitStock);
        open(&mut j, &v);
        let was = (j.pos(&v), j.open(&v));
        // The stock comes to the typed 66, and goes on to 70.
        for side in [66.0, 70.0] {
            let said = j.follow(side, side);
            assert!(said.moved.is_empty() && said.stayed.is_empty(), "{door} {side}: {:?}", said.stayed);
            assert_eq!((j.pos(&v), j.open(&v)), was, "{door} {side}");
        }
        assert!(j.h.undo(&j.w) && j.h.undo(&j.w) && j.h.undo(&j.w));
        assert_eq!(j.follow(70.0, 70.0).moved, std::slice::from_ref(&v), "{door}: undone");
        assert!((j.open(&v) - 70.0).abs() < 1e-6);
    }
}

/// The pair that CamCraft put in gets a new height, and there is one pair. A pair that the
/// user moved is the user's: the step stops at it, by name, and it stays.
#[test]
fn one_vise_never_gets_a_second_pair() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let bars = j.bars();
    let z = j.pos(&bars[0])[2];
    let moved = j.raise(&v, 6.0);
    assert!(j.bars() == bars && moved == [bars[0].clone(), v.clone()], "the same pair: {moved:?}");
    assert!(near(j.pos(&bars[0]), [0.0, 0.0, z - 1.0]), "{:?}", j.pos(&bars[0]));
    j.place(&bars[0], at(65.0, 0.0, z));
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &v, 7.0).err().expect("refused").to_string();
    assert!(why.contains(&format!("'{}' stands in '{v}'", bars[0])) && why.contains("take it out first"), "{why}");
    assert_eq!(j.file(), was);
    // Of a vise that the user placed, the pair of CamCraft is CamCraft's too.
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(at(5.0, 30.0, 0.0)));
    j.raise(&v, 5.0);
    j.raise(&v, 6.0);
    assert!(j.bars().len() == 1 && !Fit::stands(&j.w, &v));
    assert!(j.follow(100.0, 70.0).moved.is_empty(), "but the vise follows nothing");
}

/// 2 mm lower than the vise floor the pair carries nothing.
#[test]
fn a_pair_that_does_not_touch_carries_nothing() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let (bars, high) = (j.bars(), listed("125 mm").jaw_height + 5.0 - 30.0);
    let on = j.fact(&v).sound().expect("it lies on them").on.clone();
    assert!(matches!(&on, On::Steel { names, height } if *names == bars && (height - high).abs() < 1e-6), "{on:?}");
    let p = j.pos(&bars[0]);
    j.place(&bars[0], at(p[0], p[1], p[2] - 2.0));
    let f = j.fact(&v);
    assert!(f.sound().is_none() && f.held().is_some(), "{f:?}");
    assert!(j.turn([0.0, 0.0, 90.0]).err().expect("refused").contains(&bars[0]), "they are the user's now");
    // "Put the part in the vise" puts them right, and they stay the user's.
    j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("seats"));
    assert!(j.fact(&v).sound().is_some());
    assert!(RaiseInVise::new(&j.w, j.setup, &v, 6.0).err().expect("refused").to_string().contains(&bars[0]));
}

/// Bars that the user moved by 5 mm stay, whatever happens to the stock.
#[test]
fn moved_parallels_stay_and_so_does_their_vise() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 5.0);
    let bars = j.bars().remove(0);
    let z = j.pos(&bars)[2];
    assert_eq!(j.follow(104.0, 62.0).moved, [bars.clone(), v.clone()], "as raised they go along");
    j.place(&bars, at(0.0, 5.0, z));
    let was = j.pos(&v);
    assert!(j.follow(102.0, 62.0).moved.is_empty());
    assert!(near(j.pos(&bars), [0.0, 5.0, z]) && j.pos(&v) == was);
    // They do not stand against the jaws: a turn does not put them there in silence.
    assert!(j.turn([0.0, 0.0, 90.0]).err().expect("refused").contains(&bars));
}

/// Two vises hold the ends of a bar 400 long. Each alone would let it tip.
#[test]
fn two_vises_that_hold_one_part_are_judged_together() {
    let mut j = Job::new(Some("Setup1"), (400.0, 60.0));
    let p = listed("125 mm").with_opening(60.0);
    let (a, b) = (j.vise(&p, VisePlacement::At(at(-125.0, 30.0, 0.0))), j.vise(&p, VisePlacement::At(at(125.0, 30.0, 0.0))));
    let turn = j.turn([180.0, 0.0, 0.0]).expect("turns over");
    let mut names: Vec<String> = turn.refitted().iter().map(|c| c.vise.clone()).collect();
    names.sort();
    assert_eq!(names, [a.clone(), b.clone()]);
    j.h.execute(&j.w, turn);
    assert!([&a, &b].iter().all(|v| j.fact(v).seat.is_some() && j.fact(v).found.is_empty()));
    // Across the jaws the bar is 400: refused, by name.
    let why = j.turn([0.0, 0.0, 90.0]).err().expect("too wide");
    assert!(why.contains(&a) && why.contains("cannot hold"), "{why}");
}

/// A refused step is not seen in the file, the count of the stock included.
#[test]
fn a_refused_step_leaves_no_trace() {
    let mut j = Job::new(Some("Setup1"), (180.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let was = j.file();
    assert!(j.turn([0.0, 0.0, 90.0]).is_err());
    assert!(RaiseInVise::new(&j.w, j.setup, &v, -5.0).is_err());
    assert!(TurnAndPlace::new(&j.w, "Setup1", &listed("100 mm"), 0.0).is_err());
    assert_eq!(j.file(), was);
    // And neither is a step that is planned and not run.
    let _ = (StockInVise::new(&j.w, j.setup, j.block(180.0, 70.0)), j.turn([180.0, 0.0, 0.0]).expect("turns"));
    assert_eq!(j.file(), was);
}

/// A project that names no setup: the vise goes with its stock as in a named one.
#[test]
fn a_document_without_a_setup_follows_too() {
    let mut j = Job::new(None, (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    assert!(Fit::stands(&j.w, &v) && j.fact(&v).sound().is_some());
    assert_eq!(j.follow(100.0, 80.0).moved, std::slice::from_ref(&v));
    assert!((j.open(&v) - 80.0).abs() < 1e-6 && j.fact(&v).sound().is_some());
    let Some(TurnAdvice::TurnRefused { why, .. }) = advice(&j.w, &listed("125 mm"), None, 90.0).or_else(|| {
        j.follow(180.0, 100.0);
        advice(&j.w, &listed("125 mm"), None, 90.0)
    }) else {
        panic!("a turn is not offered")
    };
    assert!(why.contains("names no setup"), "{why}");
}

/// The words in the dialog come from the step: at 90 degrees the jaws run along Y.
#[test]
fn the_advice_is_where_the_vise_then_stands() {
    let j = Job::new(Some("Setup1"), (180.0, 80.0));
    let p = listed("125 mm");
    let Some(TurnAdvice::FitsTurned { at, .. }) = advice(&j.w, &p, Some("Setup1"), 90.0) else { panic!("it fits turned") };
    let step = TurnAndPlace::new(&j.w, "Setup1", &p, 90.0).expect("places");
    let name = step.vise().to_owned();
    use crate::commands::Command;
    step.apply(&j.w);
    let e = model::find_by_name(&j.w, &name).expect("placed");
    assert_eq!(model::transform_of(&j.w, &e), Some(at));
    let x = crate::geometry::quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    assert!(x.y.abs() > 0.999, "the jaws run along Y: {x:?}");
    assert!(Fit::stands(&j.w, &name), "CamCraft placed it: it goes with the stock");
}

/// 0.002 degrees is a tilt, and reads as one.
#[test]
fn a_small_tilt_is_not_zero() {
    for (axis, word) in [([0.002, 0.0, 0.0], "X 0.002\u{b0}"), ([0.0, 0.0004, 0.0], "Y 0.0004\u{b0}"), ([0.0, 0.0, 0.0004], "Z 0.0004\u{b0}")] {
        let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
        j.h.execute(&j.w, AlignPartToSetup::turn(&j.w, "Setup1", axis, TurnPivot::PartCentre).expect("turned"));
        assert_eq!(part_lies(&j.w, "Setup1"), None, "{axis:?}");
        assert!(part_angles(&j.w, "Setup1").contains(word), "{}", part_angles(&j.w, "Setup1"));
    }
}

/// "Put the part in the vise" makes it a placement of CamCraft again.
#[test]
fn the_vise_that_is_put_on_the_stock_again_follows_again() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -4.0));
    assert!(!Fit::stands(&j.w, &v));
    j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("seats"));
    assert_eq!(j.follow(100.0, 70.0).moved, [v]);
}

/// "Put the part in the vise" is judged as every other step: a block stands over the
/// fixed jaw, where it goes up to, and a shape that was imported over the vise stays.
#[test]
fn a_seat_into_another_fixture_is_refused() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -20.0));
    let top = listed("125 mm").jaw_height - 20.0;
    let block = Accessory::Block { length: 10.0, width: 10.0, height: 10.0 };
    let cmd = InsertAccessory::new(&j.w, &block, j.setup, AccessoryPlacement::At(at(0.0, 36.0, top + 5.0))).expect("a block");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    let was = j.file();
    let why = SeatFixture::new(&j.w, &v).err().expect("refused").to_string();
    assert!(why.contains(&format!("in the space of '{name}'")), "{why}");
    assert_eq!(j.file(), was);
    j.place(&name, at(300.0, 0.0, 0.0));
    let seat = SeatFixture::new(&j.w, &v).expect("seats");
    assert_eq!(seat.moved(), std::slice::from_ref(&v));

    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    let steel = cube(Point3::new(-60.0, -70.0, -5.0), Point3::new(60.0, 0.0, 0.0));
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, steel).expect("imported"));
    let wide = j.block(100.0, 80.0);
    j.h.execute(&j.w, wide);
    assert!(SeatFixture::new(&j.w, &v).err().expect("refused").to_string().contains("has an imported shape"));
}
