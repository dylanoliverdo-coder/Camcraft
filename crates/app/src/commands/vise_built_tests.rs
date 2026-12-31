//! An import over a vise or over parallels makes it steel of the user: its sizes say nothing
//! of it any more. And a touch of the user is a touch, also when nothing moves by it.
//! Provenance: our own tests.

use super::*;
use crate::commands::{ImportFixture, InsertPlate, PlaceOnPlate, PlatePlacement, SetAccessory, TagFixture, UntagFixture};
use crate::plate::MountAt;
use crate::vise_print::owns;

fn import(j: &mut Job, name: &str, block: Mesh) {
    j.h.execute(&j.w, UpdateModel::new(&j.w, name, block).expect("imported"));
}

/// A block 5 mm high in place of the pair, which was 15 mm high: 10 mm of air.
#[test]
fn no_word_and_no_step_on_an_imported_pair() {
    let (mut j, v, bars) = raised();
    import(&mut j, &bars, cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 5.0)));
    assert!(j.fact(&v).seat.is_none() && j.fact(&v).sound().is_none(), "{:?}", j.fact(&v));
    refused(&j, &v, &bars, "an imported pair");
    let to = stands(&j, &v);
    j.place(&v, Location { pos: Point3::new(to.pos.x, to.pos.y, to.pos.z - 2.0), ..to });
    let was = j.file();
    let why = SeatFixture::new(&j.w, &v).err().expect("refused").to_string();
    assert!(why.contains(&bars) && why.contains("imported shape"), "{why}");
    assert!(j.file() == was && j.fact(&v).sound().is_none());
}

/// A small block below the stock in place of the vise. The part turns: the block stays, as
/// each other steel of the user, and is named.
#[test]
fn an_imported_vise_stays_when_the_part_turns() {
    for deg in [[0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 0.0, 90.0]] {
        let mut j = Job::new(Some("Setup1"), (120.0, 60.0));
        let set = SetStock::new(&j.w, StockShape::Box { dx: 120.0, dy: 60.0, dz: 30.0 }, at(10.0, 0.0, 0.0)).expect("a stock");
        j.h.execute(&j.w, set);
        let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
        import(&mut j, &v, cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0)));
        let was = j.pos(&v);
        let turn = j.turn(deg).expect("turns");
        assert!(turn.refitted().is_empty() && turn.moved().is_empty() && turn.left() == [v.clone()], "{deg:?}: {:?}", turn.moved());
        j.h.execute(&j.w, turn);
        assert_eq!(j.pos(&v), was, "{deg:?}");
        let f = j.fact(&v);
        assert!(!f.built && f.wide.is_none() && f.above.is_none() && f.seat.is_none(), "no number of a vise that is not there: {f:?}");
        let why = RaiseInVise::new(&j.w, j.setup, &v, 5.0).err().expect("refused").to_string();
        assert!(why.contains("imported shape"), "{why}");
        let bars = Accessory::default_of("parallels").expect("parallels");
        let why = InsertAccessory::new(&j.w, &bars, j.setup, AccessoryPlacement::UnderStockInVise { vise: v.clone(), above: 5.0 }).err().expect("refused").to_string();
        assert!(why.contains("imported shape"), "{why}");
    }
}

/// Steel of a file in the vise, beside the stock: no check reads what it carries.
#[test]
fn no_word_beside_steel_of_a_file() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    j.place(&v, at(0.0, 30.0, -4.0));
    j.h.execute(&j.w, ImportModel::from_mesh("Stop", cube(Point3::new(55.0, -10.0, 0.0), Point3::new(60.0, 10.0, 10.0))));
    j.h.execute(&j.w, TagFixture::new(&j.w, "Stop", j.setup).expect("a fixture"));
    if let Ok(seat) = SeatFixture::new(&j.w, &v) {
        j.h.execute(&j.w, seat);
    }
    let f = j.fact(&v);
    assert!(f.steel.contains(&"Stop".to_owned()) && f.sound().is_none(), "{f:?}");
}

/// The hole C3 of this plate is where the pair stands already: nothing moves, and it is the
/// user who put it there.
#[test]
fn a_mount_that_moves_nothing_ends_the_mark() {
    let (mut j, v, bars) = raised();
    let home = stands(&j, &bars);
    let plate = crate::plate::preset("400 x 300 mm").expect("listed").params();
    let cmd = InsertPlate::new(&j.w, &plate, j.setup, PlatePlacement::At(at(-125.0, -125.0, home.pos.z))).expect("a plate");
    let plate = cmd.name().to_owned();
    j.h.execute(&j.w, cmd);
    j.h.execute(&j.w, PlaceOnPlate::new(&j.w, &bars, &plate, MountAt::Hole("C3".into()), 0.0).expect("C3"));
    assert!(near(j.pos(&bars), [home.pos.x, home.pos.y, home.pos.z]), "the input state: {:?}", j.pos(&bars));
    assert!(def(&j, &bars).fitted.is_none() && !owns(&j.w, &v, &bars) && !Fit::stands(&j.w, &v));
    let why = RaiseInVise::new(&j.w, j.setup, &v, FLOOR).err().expect("refused").to_string();
    assert!(why.contains(&bars), "{why}");
}

/// Placed, sized, opened or marked as a fixture with the very numbers that stand there.
#[test]
fn a_touch_with_the_same_numbers_is_a_touch() {
    type Door = fn(&mut Job, &str);
    let doors: [(&str, Door); 3] = [
        ("placed", |j, n| j.place(n, stands(j, n))),
        ("marked again", |j, n| j.h.execute(&j.w, TagFixture::new(&j.w, n, j.setup).expect("a fixture"))),
        ("unmarked and marked", |j, n| {
            j.h.execute(&j.w, UntagFixture::new(&j.w, n).expect("no fixture"));
            j.h.execute(&j.w, TagFixture::new(&j.w, n, j.setup).expect("a fixture"));
        }),
    ];
    for (what, door) in doors {
        let (mut j, v, bars) = raised();
        door(&mut j, &bars);
        assert!(!Fit::stands(&j.w, &v), "the vise that had them, {what}");
        refused(&j, &v, &bars, what);
        let (mut j, v, _) = raised();
        door(&mut j, &v);
        assert!(!Fit::stands(&j.w, &v), "the vise, {what}");
        assert!(j.follow(100.0, 70.0).moved.is_empty(), "{what}");
    }
    let (mut j, v, bars) = raised();
    let same = def(&j, &bars).accessory.expect("bars");
    j.h.execute(&j.w, SetAccessory::new(&j.w, &bars, same).expect("the same sizes"));
    assert!(!Fit::stands(&j.w, &v));
    refused(&j, &v, &bars, "the same sizes");
    let (mut j, v, bars) = raised();
    j.h.execute(&j.w, SetVise::opening(&j.w, &v, 60.0).expect("the same opening"));
    assert!(!Fit::stands(&j.w, &v) && owns(&j.w, &v, &bars), "the pair was made for it still");
    assert!(j.h.undo(&j.w) && Fit::stands(&j.w, &v));
}

/// The mark in a file: none of its keys is a key of the fixture itself, such as `vise`, which
/// `main` has for the sizes. A file without marks, as `main` writes it, opens to the same
/// fixtures, and nothing in it is CamCraft's.
#[test]
fn the_mark_has_keys_of_its_own_in_the_file() {
    fn keys(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| {
                out.push(k.clone());
                keys(v, out);
            }),
            serde_json::Value::Array(a) => a.iter().for_each(|v| keys(v, out)),
            _ => {}
        }
    }
    fn strip(v: &mut serde_json::Value, marks: &mut Vec<String>, own: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(o) => {
                if let Some(mark) = o.remove("fitted") {
                    own.extend(o.keys().cloned());
                    keys(&mark, marks);
                }
                o.values_mut().for_each(|v| strip(v, marks, own));
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(|v| strip(v, marks, own)),
            _ => {}
        }
    }
    let (j, v, bars) = raised();
    let mut file: serde_json::Value = serde_json::from_str(&j.file()).expect("json");
    let (mut marks, mut own) = (Vec::new(), Vec::new());
    strip(&mut file, &mut marks, &mut own);
    assert!(own.contains(&"vise".to_owned()) && own.contains(&"accessory".to_owned()), "the marks of a vise and of a pair: {own:?}");
    assert!(marks.iter().all(|k| !own.contains(k)), "{marks:?} in {own:?}");
    let w = new_world();
    project::open(&w, &file.to_string()).expect("opens");
    for n in [&v, &bars] {
        let (now, was) = (fixture::def_of(&w, &model::find_by_name(&w, n).expect("there")).expect("a fixture"), def(&j, n));
        assert_eq!(now, crate::schema::FixtureDef { fitted: None, ..was }, "{n}");
        assert!(!Fit::stands(&w, n));
    }
    assert!(!owns(&w, &v, &bars));
}

/// A vise of a file (a STEP or a mesh), marked as a fixture: it has no sizes, so it is no
/// built-in vise that somebody changed. The answers are those of `main`: the document does
/// not know its seat, nobody holds the post for it, and a turn of the part leaves it.
#[test]
fn a_vise_of_a_file_has_the_answers_of_main() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let steel = Mesh::from_facets(listed("125 mm").with_opening(60.0).mesh().expect("a mesh"));
    j.h.execute(&j.w, ImportFixture::new(&j.w, ImportModel::from_mesh("My vise", steel), j.setup).expect("a fixture"));
    j.place("My vise", at(0.0, 30.0, -5.0));
    let e = model::find_by_name(&j.w, "My vise").expect("there");
    assert!(!crate::vise_print::reshaped(&j.w, &e));
    let was = j.file();
    let why = SeatFixture::new(&j.w, "My vise").err().expect("refused").to_string();
    assert!(why.contains("does not know the seat of 'My vise'") && !why.contains("imported shape"), "{why}");
    assert!(crate::seat_check::findings(&j.w).iter().all(|f| f.level != crate::seat_check::Level::Hold));
    assert_eq!(j.turn([0.0, 0.0, 90.0]).expect("turns").left(), ["My vise".to_owned()]);
    assert_eq!(j.file(), was);
}
