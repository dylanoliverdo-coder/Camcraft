//! Whose the steel in a vise is: only what a step of CamCraft made for this very vise, and
//! what nobody touched since. Steel of the user with the same place and the same sizes is
//! the user's, and no step moves it or takes it out.
//! Provenance: our own tests.

use super::*;
use crate::commands::{ActivateSetup, Command, DeleteEntity, DuplicateModel, InsertFixture};
use crate::fixture_library::{DatumChoice, entry_from_model};

#[path = "vise_built_tests.rs"]
mod built;
#[path = "vise_guards_tests.rs"]
mod guards;

/// A stock 100 x 60 x 50 at Z 0. The jaws of the vise are 40 high: on its floor the top of
/// the stock stands 10 over them.
fn high(j: &mut Job) {
    let set = SetStock::new(&j.w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 50.0 }, Location::default()).expect("a stock");
    j.h.execute(&j.w, set);
}

const FLOOR: f64 = 10.0;

/// The stock 25 over the jaws, on a pair that CamCraft made.
fn raised() -> (Job, String, String) {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    high(&mut j);
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.raise(&v, 25.0);
    let bars = j.bars().remove(0);
    (j, v, bars)
}

fn delete(j: &mut Job, name: &str) {
    j.h.execute(&j.w, DeleteEntity::unreferenced(&j.w, name).expect("deletes"));
}

fn def(j: &Job, name: &str) -> crate::schema::FixtureDef {
    fixture::def_of(&j.w, &model::find_by_name(&j.w, name).expect("there")).expect("a fixture")
}

fn stands(j: &Job, name: &str) -> Location {
    model::transform_of(&j.w, &model::find_by_name(&j.w, name).expect("there")).expect("placed")
}

/// The steps on `v` are refused with the name of `bars`, and leave the file as it was.
fn refused(j: &Job, v: &str, bars: &str, what: &str) {
    let was = j.file();
    for above in [FLOOR, 20.0, 30.0] {
        let why = RaiseInVise::new(&j.w, j.setup, v, above).err().unwrap_or_else(|| panic!("{what}: {above} moves the bars of the user")).to_string();
        assert!(why.contains(&format!("'{bars}'")) && why.contains("first"), "{what}: {why}");
    }
    let why = j.turn([0.0, 0.0, 90.0]).err().unwrap_or_else(|| panic!("{what}: a turn takes them along"));
    assert!(why.contains(&format!("'{bars}'")), "{what}: {why}");
    let step = StockInVise::new(&j.w, j.setup, j.block(100.0, 70.0));
    assert!(step.moved().is_empty(), "{what}: a stock takes {:?} along", step.moved());
    assert_eq!(j.file(), was, "{what}");
}

/// Bars that stood there before the vise came, and before a height was typed.
#[test]
fn bars_that_stood_there_before_are_not_taken() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    high(&mut j);
    let bars = pair(&mut j, at(130.0, 0.0, 0.0), 54.0);
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    refused(&j, &v, &bars, "before the vise");
}

fn pair(j: &mut Job, to: Location, spacing: f64) -> String {
    let bars = Accessory::Parallels { height: 15.0, thickness: 3.0, length: 150.0, spacing };
    let cmd = InsertAccessory::new(&j.w, &bars, j.setup, AccessoryPlacement::At(to)).expect("bars");
    let name = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    name
}

/// The pair of CamCraft is deleted, and the user makes one that is equal to it: the same
/// name, place, sizes and mesh.
#[test]
fn an_equal_pair_that_the_user_made_is_the_users() {
    type Make = fn(&mut Job, &str, &Accessory, Location);
    let by_hand: Make = |j, _, a, to| {
        let cmd = InsertAccessory::new(&j.w, a, j.setup, AccessoryPlacement::At(to)).expect("bars");
        j.h.execute(&j.w, cmd);
    };
    let (mut j, v, bars) = raised();
    let (a, to) = (def(&j, &bars).accessory.expect("bars"), stands(&j, &bars));
    let steel = model::facets_of(&j.w, &model::find_by_name(&j.w, &bars).expect("there")).expect("steel");
    delete(&mut j, &bars);
    by_hand(&mut j, &bars, &a, to);
    let now = model::facets_of(&j.w, &model::find_by_name(&j.w, &bars).expect("the same name")).expect("steel");
    assert!(stands(&j, &bars) == to && now[..] == steel[..] && def(&j, &bars).accessory.as_ref() == Some(&a), "the input state");
    refused(&j, &v, &bars, "made again");
    // The undo of both brings the pair of CamCraft itself back, and the redo the user's.
    assert!(j.h.undo(&j.w) && j.h.undo(&j.w));
    j.raise(&v, 20.0);
    assert!(j.h.undo(&j.w) && j.h.redo(&j.w));
    j.raise(&v, FLOOR);
    assert!(j.bars().is_empty());
}

/// A pair from the library, which was saved from the one of CamCraft, is a new thing. And
/// there is no other way to copy a fixture.
#[test]
fn a_copy_has_no_mark() {
    let (mut j, v, bars) = raised();
    assert!(DuplicateModel::new(&j.w, &bars, None).is_err(), "a fixture is not duplicated");
    let (to, entry) = (stands(&j, &bars), entry_from_model(&j.w, &bars, DatumChoice::ModelOrigin, None).expect("an entry"));
    delete(&mut j, &bars);
    let cmd = InsertFixture::new(&j.w, &entry, j.setup, to).expect("from the library");
    assert_eq!(cmd.name(), bars, "the old name");
    j.h.execute(&j.w, cmd);
    assert!(def(&j, &bars).fitted.is_none());
    refused(&j, &v, &bars, "from the library");
}

/// Each door of the user makes the pair the user's, also with the old numbers.
#[test]
fn a_touch_of_the_user_ends_the_mark() {
    type Door = fn(&mut Job, &str, &str);
    let doors: [(&str, Door); 4] = [
        ("moved and moved back", |j, _, bars| {
            let to = stands(j, bars);
            j.place(bars, Location { pos: Point3::new(to.pos.x + 3.0, to.pos.y, to.pos.z), ..to });
            j.place(bars, to);
        }),
        ("another size and back", |j, _, bars| {
            let Some(Accessory::Parallels { height, thickness, length, spacing }) = def(j, bars).accessory else { panic!("bars") };
            for length in [length - 20.0, length] {
                let a = Accessory::Parallels { height, thickness, length, spacing };
                let cmd = crate::commands::SetAccessory::new(&j.w, bars, a).expect("a size");
                j.h.execute(&j.w, cmd);
            }
        }),
        ("an import of the same shape", |j, _, bars| {
            let steel = model::facets_of(&j.w, &model::find_by_name(&j.w, bars).expect("there")).expect("steel").to_vec();
            j.h.execute(&j.w, UpdateModel::new(&j.w, bars, Mesh::from_facets(steel)).expect("imported"));
        }),
        // It moves the steel in the vise, as before; what is the user's stays so.
        ("moved, and the part put in the vise", |j, v, bars| {
            let to = stands(j, bars);
            j.place(bars, Location { pos: Point3::new(to.pos.x, to.pos.y, to.pos.z - 2.0), ..to });
            j.h.execute(&j.w, SeatFixture::new(&j.w, v).expect("seats"));
            assert!(j.fact(v).sound().is_some(), "{:?}", j.fact(v));
        }),
    ];
    for (what, door) in doors {
        let (mut j, v, bars) = raised();
        door(&mut j, &v, &bars);
        refused(&j, &v, &bars, what);
    }
}

/// The vise moves, by hand or with its button: the pair in it was made for it still.
#[test]
fn the_pair_stays_with_its_vise() {
    let (mut j, v, bars) = raised();
    let to = stands(&j, &v);
    j.place(&v, Location { pos: Point3::new(4.0, to.pos.y, to.pos.z), ..to });
    assert!(!Fit::stands(&j.w, &v));
    j.raise(&v, 24.0);
    assert!(!Fit::stands(&j.w, &v) && j.bars() == [bars.clone()]);
    j.place(&v, Location { pos: Point3::new(4.0, to.pos.y, to.pos.z - 3.0), ..to });
    let seat = SeatFixture::new(&j.w, &v).expect("seats");
    j.h.execute(&j.w, seat);
    assert!(Fit::stands(&j.w, &v));
    // The file has the mark.
    let w = new_world();
    project::open(&w, &j.file()).expect("opens");
    let step = RaiseInVise::new(&w, j.setup, &v, FLOOR).expect("takes them out");
    step.apply(&w);
    assert!(model::find_by_name(&w, &bars).is_none());
    // Another vise, also one with the old name, did not make them.
    delete(&mut j, &v);
    let new = j.vise(&listed("125 mm"), VisePlacement::At(at(0.0, to.pos.y, 0.0)));
    assert!(new == v && !crate::vise_print::owns(&j.w, &new, &bars));
    let lower = stands(&j, &bars).pos.z;
    j.place(&new, at(0.0, to.pos.y, lower));
    let cmd = SetVise::opening(&j.w, &new, 60.0).expect("opens");
    j.h.execute(&j.w, cmd);
    refused(&j, &new, &bars, "a new vise with the old name");
}

/// Two vises with one number: a file that a hand changed. Nobody knows whose the pair is.
#[test]
fn one_number_on_two_vises_gives_nothing_away() {
    use flecs_ecs::core::EntityViewGet;
    let (mut j, v, bars) = raised();
    let other = j.vise(&listed("125 mm"), VisePlacement::At(at(500.0, 0.0, 0.0)));
    assert!(crate::vise_print::owns(&j.w, &v, &bars) && !crate::vise_print::owns(&j.w, &other, &bars));
    let same = def(&j, &v).fitted;
    model::find_by_name(&j.w, &other).expect("there").entity_view(&j.w).try_get::<&mut crate::schema::FixtureDef>(|d| d.fitted = same);
    refused(&j, &v, &bars, "two vises");
}

/// The pair of CamCraft is the stock of another setup: a step would change or take away
/// that stock.
#[test]
fn a_pair_that_is_the_stock_of_a_setup_stays() {
    let (mut j, v, bars) = raised();
    j.h.execute(&j.w, CreateSetup::new(&j.w, Some("Setup2"), None).expect("Setup2"));
    j.h.execute(&j.w, ActivateSetup::new(&j.w, Some("Setup2")).expect("active"));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: bars.clone() }, Location::default()).expect("a stock"));
    j.h.execute(&j.w, ActivateSetup::new(&j.w, Some("Setup1")).expect("active"));
    refused(&j, &v, &bars, "a stock of Setup2");
}

/// No command lets an operation cut a fixture; a file that a hand changed can name one.
/// The pair gets another height, and is not taken out: the delete is the one of the user.
#[test]
fn a_pair_that_an_operation_names_is_not_taken_out() {
    use crate::operation::{Height, OpParams, SrcRef};
    let (mut j, v, bars) = raised();
    let (tool, mill) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("a tool");
    j.h.execute(&j.w, crate::commands::AddTool::new(&j.w, tool, mill).expect("a tool"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 2.0,
        clearance_z: Height::fixed(70.0),
        cut_z: Height::fixed(49.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    j.h.execute(&j.w, crate::commands::CreateOperation::new(&j.w, "Bars", tool, SrcRef::Stock, face).expect("an operation"));
    let e = model::find_by_name(&j.w, "Bars").expect("there");
    let mut op = model::operation_of(&j.w, &e).expect("an operation");
    op.src = SrcRef::Entity(bars.clone());
    e.entity_view(&j.w).set(op);
    let was = j.file();
    let why = RaiseInVise::new(&j.w, j.setup, &v, FLOOR).err().expect("refused").to_string();
    assert!(why.contains(&bars) && why.contains("operation 'Bars'"), "{why}");
    assert_eq!(j.file(), was);
    j.raise(&v, 20.0);
    assert_eq!(j.bars(), [bars]);
}

/// A shape that was imported over the vise is steel of the user: the button does not move it,
/// nobody says how it holds, and it follows nothing.
#[test]
fn an_imported_shape_is_not_put_on_the_stock() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -5.0));
    j.h.execute(&j.w, UpdateModel::new(&j.w, &v, cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0))).expect("imported"));
    let was = j.file();
    let why = SeatFixture::new(&j.w, &v).err().expect("refused").to_string();
    assert!(why.contains("imported shape") && why.contains("place it by hand"), "{why}");
    assert!(j.file() == was && j.fact(&v).sound().is_none() && !Fit::stands(&j.w, &v), "{:?}", j.fact(&v));
    assert!(j.follow(100.0, 70.0).moved.is_empty());
}
