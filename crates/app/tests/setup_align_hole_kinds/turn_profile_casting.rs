//! #9767: a DXF profile that lies on a stock made from a model (a casting) goes along
//! when the setup turns the casting, and a jaw in the casting stands still. So an
//! operation on that profile asks for a review, as one on the casting itself does.
//! Provenance: the job of the issue, over the job of `turn_fixture_casting`.
use super::turn_casting::{HALF, floor, reviewed, tag};
use super::turn_fixture_casting::{SHIFT, casting, program, vise};
use super::version_places::{own_notes, turned, update};
use super::version_places_stock::block;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places, VERSION};
use camcraft_app::commands::{ActivateSetup, ImportDxf, ImportFixture, MoveFixture, MoveModel, SetSetupStockSource, UntagFixture};
use camcraft_app::operation::GeoSel;
use camcraft_app::setup_stock::StockSource;

/// A line from X-34 to X-26.
const LINE: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\ncut\n10\n-34\n20\n0\n11\n-26\n21\n0\n0\nENDSEC\n0\nEOF\n";

/// The Slot is on the line, 3 mm deep in the plate.
pub(super) fn on_the_line(world: &World, h: &mut History) {
    h.execute(world, ImportDxf::from_bytes(world, None, "line.dxf", LINE.as_bytes(), &Default::default()).expect("the line"));
    let e = model::find_by_name(world, "Slot").expect("the slot");
    let mut op = model::operation_of(world, &e).expect("params");
    let (_, line) = camcraft_app::sketch::find(world, "line").expect("the drawing");
    let chain = line.data.chains().by_layer("cut")[0].id();
    op.src = SrcRef::Selection(vec![GeoSel { entity: "line".into(), feature: operation::FeatureSel::SketchChain(chain) }]);
    e.entity_view(world).set(op);
    floor(world, 2.0);
}

fn job() -> (World, History) {
    let (world, mut h) = casting();
    on_the_line(&world, &mut h);
    (world, h)
}

fn turn(world: &World, h: &mut History, by: [f64; 3]) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", by).expect("turn Setup1"));
}

type Step = fn(&World, &mut History);

/// Each change that moves the profile or the jaw, and not the two together.
#[test]
fn a_change_beside_a_jaw_holds_the_operation_on_a_profile_on_the_casting() {
    let rows: [(&str, Step); 6] = [
        ("half turn of the setup", |w, h| turn(w, h, HALF)),
        ("quarter turn of the setup", |w, h| turn(w, h, [0.0, 0.0, 90.0])),
        ("the setup turned over", |w, h| turn(w, h, [180.0, 0.0, 0.0])),
        ("move of the jaw", |w, h| h.execute(w, MoveFixture::new(w, "part", SHIFT).expect("move the jaw"))),
        ("move of the casting", |w, h| h.execute(w, MoveModel::new(w, "blank", SHIFT).expect("move the casting"))),
        ("turn, then the untag", |w, h| {
            turn(w, h, HALF);
            reviewed(w, h);
            h.execute(w, UntagFixture::new(w, "part").expect("no jaw"));
        }),
    ];
    let mut bad = Vec::new();
    for (what, change) in rows {
        let (world, mut h) = job();
        tag(&world, &mut h);
        reviewed(&world, &mut h);
        let first = program(&world, &mut h).expect("posts before");
        h.mark_clean();
        change(&world, &mut h);
        let said = own_notes(&world, "Slot");
        let result = program(&world, &mut h);
        let held = result.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE));
        // The path, then each step of the change.
        while h.is_dirty() && h.undo(&world) {}
        let back = own_notes(&world, "Slot").is_empty() && program(&world, &mut h).is_ok_and(|again| again == first);
        if said != [LOOSE] || !held || !back {
            bad.push(format!("{what}: {said:?}, {}, undo={back}", result.err().unwrap_or_else(|| "it posts".into())));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The setup turns between the copy of the operation and its paste.
#[test]
fn a_paste_of_an_operation_on_a_profile_after_a_turn_beside_a_jaw_asks() {
    for (tagged, by) in [(true, Some(HALF)), (true, Some([180.0, 0.0, 0.0])), (true, None), (false, Some(HALF))] {
        let (world, mut h) = job();
        if tagged {
            tag(&world, &mut h);
        }
        let mut op = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
        let places = Places::copy(&world, &op);
        if let Some(by) = by {
            turn(&world, &mut h, by);
        }
        let mut notes = Vec::new();
        places.place(&world, "Pasted", &mut op, &mut notes).expect("the paste is not refused");
        assert_eq!(notes.iter().any(|n| n == LOOSE), tagged && by.is_some(), "tagged={tagged}, {by:?}: {notes:?}");
    }
}

/// The part turns with the casting, a vise stands beside it, or the profile lies on a
/// box: nothing under the operation moves against another body.
#[test]
fn a_turn_that_moves_no_jaw_against_the_profile_asks_nothing() {
    let (world, mut h) = job();
    turn(&world, &mut h, HALF);
    assert!(own_notes(&world, "Slot").is_empty(), "the part turns with the casting");

    let (world, mut h) = job();
    let import = ImportModel::from_mesh("Vise", Mesh::from_facets(vise(0.0, 50.0)));
    h.execute(&world, ImportFixture::new(&world, import, None).expect("the vise"));
    reviewed(&world, &mut h);
    turn(&world, &mut h, HALF);
    assert!(own_notes(&world, "Slot").is_empty(), "a vise against the casting");

    let (world, mut h) = casting();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
    on_the_line(&world, &mut h);
    tag(&world, &mut h);
    reviewed(&world, &mut h);
    let ends = || model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params").params;
    let before = ends();
    turn(&world, &mut h, HALF);
    assert!(ends() == before, "the box stays, and the profile on it");
    assert!(own_notes(&world, "Slot").is_empty(), "a profile on a box");
}

/// Setup2 takes the casting from Setup1. The drawing lies on the box of Setup2 itself.
/// Setup2 turns, or the jaw moves: the operation asks, and so does a paste of its copy.
#[test]
fn a_profile_in_a_setup_that_takes_the_casting_over_asks_beside_a_jaw() {
    let mut bad = Vec::new();
    for by in [Some(HALF), Some([0.0, 0.0, 90.0]), Some([180.0, 0.0, 0.0]), None] {
        let (world, mut h) = casting();
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.setup = Some("Setup2".into());
        e.entity_view(&world).set(op);
        on_the_line(&world, &mut h);
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
        h.execute(&world, camcraft_app::commands::TagFixture::new(&world, "part", Some("Setup1")).expect("the jaw"));
        reviewed(&world, &mut h);
        let mut copy = model::operation_of(&world, &e).expect("params");
        let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
        match by {
            Some(by) => h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", by).expect("turn Setup2")),
            None => h.execute(&world, MoveFixture::new(&world, "part", SHIFT).expect("move the jaw")),
        }
        places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
        let said = own_notes(&world, "Slot");
        let end = program(&world, &mut h);
        if said != [LOOSE] || pasted != [LOOSE] || !end.as_ref().is_err_and(|why| why.contains("Slot") && why.contains(LOOSE)) {
            bad.push(format!("{by:?}: {:?}, paste {pasted:?}, {end:?}", said));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The setup holds the casting turned, on a jaw. It turns back, and the casting leaves
/// the jaw: the places were stated beside it.
#[test]
fn a_turn_back_that_takes_the_casting_off_a_jaw_asks() {
    let (world, mut h) = job();
    let away = Location { pos: Point3::new(0.0, 200.0, 0.0), ..Default::default() };
    h.execute(&world, MoveModel::new(&world, "blank", away).expect("move the casting"));
    turn(&world, &mut h, HALF);
    let b = model::stock_world_aabb_for(&world, Some("Setup1")).expect("the casting");
    let on = Location { pos: Point3::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0, 0.0), ..Default::default() };
    tag(&world, &mut h);
    h.execute(&world, MoveFixture::new(&world, "part", on).expect("the jaw in the casting"));
    reviewed(&world, &mut h);
    let mut copy = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
    let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
    turn(&world, &mut h, [0.0; 3]);
    places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
    assert_eq!((own_notes(&world, "Slot"), pasted), (vec![LOOSE.to_owned()], vec![LOOSE.to_owned()]));
    assert!(program(&world, &mut h).is_err_and(|why| why.contains("Slot") && why.contains(LOOSE)), "the post is held");
}

/// The same for a casting that Setup2 takes from Setup1, for an operation on the stock
/// and for one on a profile. No stock moves in the document then, and no body. The box
/// of Setup2 holds a part of its own: with none, it can be of each fixture.
#[test]
fn a_turn_back_that_takes_a_carried_casting_off_a_jaw_asks() {
    let mut bad = Vec::new();
    for (profile, boxed, tagged) in [(true, true, true), (false, true, true), (false, false, true), (true, true, false)] {
        let (world, mut h) = casting();
        let away = Location { pos: Point3::new(0.0, 200.0, 0.0), ..Default::default() };
        h.execute(&world, MoveModel::new(&world, "blank", away).expect("move the casting"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        if boxed {
            let in_box = Location { pos: Point3::new(-280.0, 0.0, 0.0), ..Default::default() };
            h.execute(&world, MoveModel::new(&world, "next part", in_box).expect("a part in the box"));
            h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
        }
        let e = model::find_by_name(&world, "Slot").expect("the slot");
        let mut op = model::operation_of(&world, &e).expect("params");
        op.setup = Some("Setup2".into());
        e.entity_view(&world).set(op);
        if profile {
            on_the_line(&world, &mut h);
        }
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
        let angle = |h: &mut History, a: f64| h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, a]).expect("turn Setup2"));
        angle(&mut h, 90.0);
        let held = setup_align::stored(&world, "Setup2").expect("turned");
        if tagged {
            h.execute(&world, camcraft_app::commands::TagFixture::new(&world, "part", Some("Setup1")).expect("the jaw"));
            let on = Location { pos: transform_point(away.pos, held.pos, held.rot), ..Default::default() };
            h.execute(&world, MoveFixture::new(&world, "part", on).expect("the jaw in the casting"));
        }
        reviewed(&world, &mut h);
        let mut copy = model::operation_of(&world, &e).expect("params");
        let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
        angle(&mut h, 0.0);
        places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
        let said = own_notes(&world, "Slot");
        if [&said, &pasted].iter().any(|notes| notes.iter().any(|n| n == LOOSE) != tagged) {
            bad.push(format!("profile={profile}, boxed={boxed}, tagged={tagged}: {said:?}, paste {pasted:?}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The jaw stands beside the casting, and the quarter turn of the setup puts the casting
/// onto it. Only the place after the turn shows it, for the turn and for a paste.
#[test]
fn a_turn_that_puts_the_casting_onto_a_jaw_asks_an_operation_on_a_profile() {
    let (world, mut h) = job();
    let jaw = moved(block(8.0, 8.0, 10.0), Point3::new(0.0, 40.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    h.execute(&world, ImportFixture::new(&world, ImportModel::from_mesh("jaw", Mesh::from_facets(jaw)), Some("Setup2")).expect("the jaw"));
    floor(&world, 6.0);
    reviewed(&world, &mut h);
    program(&world, &mut h).expect("posts before");
    let mut copy = model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params");
    let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
    let quarter = Location { rot: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()], ..Default::default() };
    h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(quarter)).expect("a quarter turn"));
    places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
    assert_eq!((own_notes(&world, "Slot"), pasted), (vec![LOOSE.to_owned()], vec![LOOSE.to_owned()]));
    assert!(program(&world, &mut h).is_err_and(|why| why.contains("Slot") && why.contains(LOOSE)), "the post is held");
}

/// The profile is on the box of Setup2, which holds a part of its own. Setup2 takes the
/// casting from Setup1 and cuts it below the profile. A jaw that comes into the casting
/// as Setup2 holds it asks, and so does a new version of that jaw.
#[test]
fn a_jaw_in_the_casting_below_the_box_of_a_profile_asks() {
    let to = |x, y| Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
    let (world, mut h) = casting();
    h.execute(&world, MoveModel::new(&world, "blank", to(0.0, 200.0)).expect("move the casting"));
    h.execute(&world, MoveModel::new(&world, "next part", to(-280.0, 0.0)).expect("a part in the box"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
    let e = model::find_by_name(&world, "Slot").expect("the slot");
    let mut op = model::operation_of(&world, &e).expect("params");
    op.setup = Some("Setup2".into());
    e.entity_view(&world).set(op);
    on_the_line(&world, &mut h);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("the stock of Setup1"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn Setup2"));
    h.execute(&world, camcraft_app::commands::TagFixture::new(&world, "part", Some("Setup1")).expect("the jaw"));
    h.execute(&world, MoveFixture::new(&world, "part", to(400.0, 400.0)).expect("the jaw away"));
    reviewed(&world, &mut h);
    let held = setup_align::stored(&world, "Setup2").expect("turned");
    let middle = transform_point(Point3::new(0.0, 200.0, 0.0), held.pos, held.rot);
    assert!(middle.x.hypot(middle.y) > 120.0 && middle.x.hypot(middle.y - 200.0) > 120.0, "clear of the box and of Setup1: {middle:?}");
    h.execute(&world, MoveFixture::new(&world, "part", to(middle.x, middle.y)).expect("the jaw in the casting"));
    assert_eq!(own_notes(&world, "Slot"), [LOOSE], "the move");
    reviewed(&world, &mut h);
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Slot"), [VERSION], "the new version");
}

/// The turn of Setup2 makes it take the casting from Setup1. No jaw is there, so the turn
/// asks nothing. The paste asks: the copy was on the box only, and now a second stock is
/// below the profile. This is the strict side.
#[test]
fn a_paste_after_a_turn_that_gives_the_setup_the_casting_asks() {
    let (world, mut h) = casting();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("a box"));
    let e = model::find_by_name(&world, "Slot").expect("the slot");
    let mut op = model::operation_of(&world, &e).expect("params");
    op.setup = Some("Setup2".into());
    e.entity_view(&world).set(op);
    on_the_line(&world, &mut h);
    let carries = || camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2"));
    assert!(!carries(), "its own box");
    let mut copy = model::operation_of(&world, &e).expect("params");
    let (places, mut pasted) = (Places::copy(&world, &copy), Vec::new());
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn Setup2"));
    assert!(carries(), "the casting of Setup1");
    places.place(&world, "Pasted", &mut copy, &mut pasted).expect("the paste is not refused");
    assert_eq!((own_notes(&world, "Slot"), pasted), (Vec::new(), vec![LOOSE.to_owned()]));
}

/// A casting with three corners goes to the other half of its box when the setup is turned
/// over. The box stays, and the profile on it. Only the place before the turn shows that
/// the jaw was in the casting.
#[test]
fn a_setup_turned_over_that_takes_a_casting_off_a_jaw_asks_where_the_profile_stays() {
    for (x, y, asks) in [(20.0, -22.0, true), (20.0, -80.0, false)] {
        let (world, mut h) = job();
        let p = |x: f64, y: f64, z: f64| Point3::new(x * 50.0, y * 30.0, z * 10.0);
        let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0)];
        let mut wedge: Vec<Triangle> = Vec::new();
        for (z, [a, b, c]) in [(1.0, corners), (-1.0, [corners[0], corners[2], corners[1]])] {
            wedge.push(Triangle::new(p(a.0, a.1, z), p(b.0, b.1, z), p(c.0, c.1, z)));
        }
        let side = 1.0 / 34.0_f64.sqrt();
        for (i, normal) in [[0.0, -1.0, 0.0], [3.0 * side, 5.0 * side, 0.0], [-1.0, 0.0, 0.0]].into_iter().enumerate() {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            quad(&mut wedge, [p(a.0, a.1, -1.0), p(b.0, b.1, -1.0), p(b.0, b.1, 1.0), p(a.0, a.1, 1.0)], normal);
        }
        update(&world, &mut h, "blank", wedge);
        let jaw = moved(block(8.0, 8.0, 30.0), Point3::new(x, y, 0.0), [0.0, 0.0, 0.0, 1.0]);
        h.execute(&world, ImportFixture::new(&world, ImportModel::from_mesh("jaw", Mesh::from_facets(jaw)), Some("Setup2")).expect("the jaw"));
        reviewed(&world, &mut h);
        let ends = || model::operation_of(&world, &model::find_by_name(&world, "Slot").expect("op")).expect("params").params;
        let before = ends();
        turn(&world, &mut h, [180.0, 0.0, 0.0]);
        assert!(ends() == before, "the box stays, and the profile on it");
        assert_eq!(own_notes(&world, "Slot").iter().any(|n| n == LOOSE), asks, "the jaw at X{x} Y{y}");
    }
}

/// The setup goes from a half turn to a quarter turn. The jaw stands where the casting is
/// in the document, and at neither of the two places in the setup. A fixture can be the
/// part also there, so the turn asks, as for an operation on the casting itself. This is
/// the strict side.
#[test]
fn a_turn_between_two_turned_places_asks_for_a_jaw_at_the_place_in_the_document() {
    for profile in [true, false] {
        for (x, asks) in [(0.0, true), (400.0, false)] {
            let (world, mut h) = if profile { job() } else { casting() };
            let to = |x, y| Location { pos: Point3::new(x, y, 0.0), ..Default::default() };
            h.execute(&world, MoveModel::new(&world, "blank", to(0.0, 200.0)).expect("move the casting"));
            turn(&world, &mut h, HALF);
            let jaw = moved(block(8.0, 8.0, 30.0), Point3::new(x, 200.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
            h.execute(&world, ImportFixture::new(&world, ImportModel::from_mesh("jaw", Mesh::from_facets(jaw)), Some("Setup2")).expect("the jaw"));
            reviewed(&world, &mut h);
            turn(&world, &mut h, [0.0, 0.0, 90.0]);
            assert_eq!(own_notes(&world, "Slot").iter().any(|n| n == LOOSE), asks, "profile={profile}, the jaw at X{x} Y200");
        }
    }
}
