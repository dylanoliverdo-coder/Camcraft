//! #8877: a setup that turns the part turns no fixture. So a tag or an untag
//! in such a setup moves the body, and a turn of the setup moves no place on a
//! fixture. Provenance: the break test of #8726, over the parent suite.
use super::turn_carried::on_the_part;
use super::turn_pattern::DIRECTION;
use super::*;
use camcraft_app::commands::turn_places::{LOOSE, Places};
use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportFixture, MarkOperationReviewed, SetOperationSetup, SetSetupStockSource, TagFixture, UntagFixture};
use camcraft_app::schema::Operation;
use camcraft_app::setup_stock::StockSource;

const TOOL: &str = "EM-0400-2FL";
const ENDS: [f64; 4] = [35.0, 0.0, 55.0, 0.0];

pub(super) fn entity(world: &World, name: &str) -> flecs_ecs::prelude::Entity {
    model::find_by_name(world, name).expect("the entity")
}

pub(super) fn op_of(world: &World, name: &str) -> Operation {
    model::operation_of(world, &entity(world, name)).expect("an operation")
}

pub(super) fn ends(op: &Operation) -> [f64; 4] {
    let OpParams::Slot { a, b, .. } = &op.params else { panic!("expected Slot") };
    [a.x, a.y, b.x, b.y]
}

pub(super) fn notes(world: &World, name: &str) -> Vec<String> {
    camcraft_app::commands::turn_places::review_notes(world, &entity(world, name))
}

/// Where the Slot must be: its two ends on the jaw, as the setup holds the jaw.
fn on_the_jaw(world: &World, setup: &str) -> [f64; 4] {
    let at = setup_align::pose_in(world, &entity(world, "jaw"), Some(setup)).expect("the jaw");
    let p = |x, y| transform_point(Point3::new(x, y, 0.0), at.pos, at.rot);
    let (a, b) = (p(ENDS[0], ENDS[1]), p(ENDS[2], ENDS[3]));
    [a.x, a.y, b.x, b.y]
}

fn near(a: [f64; 4], b: [f64; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
}

fn turn(world: &World, h: &mut History, deg: [f64; 3]) {
    h.execute(world, AlignPartToSetup::angles(world, "Setup1", deg).expect("turn the part"));
}

pub(super) fn toggle(world: &World, h: &mut History) {
    if model::is_fixture(world, &entity(world, "jaw")) {
        h.execute(world, UntagFixture::new(world, "jaw").expect("untag"));
    } else {
        h.execute(world, TagFixture::new(world, "jaw", Some("Setup1")).expect("tag"));
    }
}

/// A part, a jaw, and a Slot on the jaw in Setup1, which holds the part turned
/// by `deg`. Setup2 holds it as modelled. The part stands `away` from the jaw.
pub(super) fn slot_on_a_jaw(tagged: bool, deg: [f64; 3], away: f64) -> (World, History) {
    let (world, mut h) = document(Case::Baked, TOOL);
    let jaw = camcraft_app::geometry::cube(Point3::new(30.0, -10.0, -5.0), Point3::new(60.0, 10.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("jaw", jaw));
    if away != 0.0 {
        let at = Location { pos: Point3::new(0.0, away, 0.0), ..Default::default() };
        h.execute(&world, camcraft_app::commands::MoveModel::new(&world, "part", at).expect("the part"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
    let p = retype_params(&contour_params(), OpType::Slot as usize);
    h.execute(&world, CreateOperation::new(&world, "Cut", TOOL, SrcRef::Entity("jaw".into()), p).expect("create"));
    if tagged {
        toggle(&world, &mut h);
    }
    if deg != [0.0; 3] {
        turn(&world, &mut h, deg);
    }
    let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 160.0, dy: 160.0, dz: 10.0 }, at).expect("stock"));
    // The ends are stated last, where the jaw is now.
    let mut op = op_of(&world, "Cut");
    let [ax, ay, bx, by] = on_the_jaw(&world, "Setup1");
    let OpParams::Slot { a, b, width, .. } = &mut op.params else { panic!("expected Slot") };
    ((a.x, a.y), (b.x, b.y), *width) = ((ax, ay), (bx, by), 6.0);
    entity(&world, "Cut").entity_view(&world).set(op);
    assert!(notes(&world, "Cut").is_empty());
    (world, h)
}

pub(super) fn posts(world: &World, h: &mut History) -> Result<String, String> {
    h.execute(world, GenerateOperation::new(world, "Cut").map_err(|e| e.to_string())?);
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

pub(super) const TURNS: [[f64; 3]; 4] = [[0.0, 0.0, 90.0], [0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 0.0, 30.0]];

/// A tag and an untag move the jaw in a turned setup. The Slot goes along and
/// asks for a check, and the post waits. The undo and the redo are exact.
#[test]
fn a_tag_or_an_untag_in_a_turned_setup_takes_the_places_along_and_asks() {
    let mut bad = Vec::new();
    for (tagged, deg) in [false, true].into_iter().flat_map(|t| TURNS.map(|d| (t, d))) {
        let (world, mut h) = slot_on_a_jaw(tagged, deg, 0.0);
        let before = ends(&op_of(&world, "Cut"));
        toggle(&world, &mut h);
        let (after, said) = (ends(&op_of(&world, "Cut")), notes(&world, "Cut"));
        let right = near(after, on_the_jaw(&world, "Setup1"));
        let back = h.undo(&world) && ends(&op_of(&world, "Cut")) == before && notes(&world, "Cut").is_empty();
        let again = h.redo(&world) && ends(&op_of(&world, "Cut")) == after && notes(&world, "Cut") == said;
        let post = posts(&world, &mut h);
        if !(right && said.len() == 1 && back && again && post.is_err()) {
            bad.push(format!("tagged={tagged} {deg:?}: {before:?} to {after:?}, {said:?}, undo={back} redo={again} posts={}", post.is_ok()));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// In a setup that holds the part as modelled a tag moves nothing.
#[test]
fn a_tag_or_an_untag_in_a_setup_as_modelled_asks_nothing() {
    for tagged in [false, true] {
        let (world, mut h) = slot_on_a_jaw(tagged, [0.0; 3], 0.0);
        toggle(&world, &mut h);
        assert!(ends(&op_of(&world, "Cut")) == ENDS && notes(&world, "Cut").is_empty(), "tagged={tagged}");
    }
}

/// The setup turns, turns again, or goes back to as modelled. A jaw with a tag
/// stands still, and so does its Slot. A jaw without one goes along.
#[test]
fn a_turn_of_the_setup_moves_only_the_places_on_a_part() {
    let mut bad = Vec::new();
    let pairs = [([0.0; 3], TURNS[0]), (TURNS[0], TURNS[1]), (TURNS[0], [0.0; 3]), ([0.0; 3], TURNS[2])];
    for (tagged, away, (from, to)) in [(false, 0.0), (true, 0.0), (true, -120.0)].into_iter().flat_map(|(t, a)| pairs.map(|p| (t, a, p))) {
        let (world, mut h) = slot_on_a_jaw(tagged, from, away);
        let before = ends(&op_of(&world, "Cut"));
        turn(&world, &mut h, to);
        let (after, said) = (ends(&op_of(&world, "Cut")), notes(&world, "Cut"));
        let right = near(after, on_the_jaw(&world, "Setup1")) && (!tagged || after == before);
        let back = h.undo(&world) && ends(&op_of(&world, "Cut")) == before;
        let again = h.redo(&world) && ends(&op_of(&world, "Cut")) == after;
        // A program can only have the ends that are on the jaw.
        let wrong = tagged && posts(&world, &mut h).is_ok_and(|nc| !nc.contains("X35.") && !nc.contains("X55."));
        if !(right && said.is_empty() && back && again && !wrong) {
            bad.push(format!("tagged={tagged} away={away} {from:?} to {to:?}: {before:?} to {after:?}, {said:?}, posts beside the jaw={wrong}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// A copy goes into Setup2 or back into Setup1, by a paste or by the change of
/// the setup, with a tag or an untag before the paste or not.
#[test]
fn a_paste_reads_the_pose_of_a_fixture_without_the_turn_of_its_setup() {
    let mut bad = Vec::new();
    let ways = [("Setup2", "paste"), ("Setup1", "paste"), ("Setup2", "move")];
    for ((tagged, toggles), (to, way)) in [(false, false), (true, false), (false, true), (true, true)].into_iter().flat_map(|t| ways.map(|w| (t, w))) {
        if way == "move" && toggles {
            continue;
        }
        let (world, mut h) = slot_on_a_jaw(tagged, TURNS[0], 0.0);
        let mut op = op_of(&world, "Cut");
        let places = Places::copy(&world, &op);
        if toggles {
            toggle(&world, &mut h);
        }
        // A paste on a body with a tag is refused, and an untag can come after
        // the copy is placed: so the placed copy is read here.
        let (got, said) = if way == "move" {
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some(to)).expect("the other setup"));
            (ends(&op_of(&world, "Cut")), notes(&world, "Cut"))
        } else {
            op.setup = Some(to.into());
            let mut said = Vec::new();
            places.place(&world, "Cut2", &mut op, &mut said).expect("place");
            (ends(&op), said)
        };
        if !near(got, on_the_jaw(&world, to)) || said.is_empty() == toggles {
            bad.push(format!("tagged={tagged} toggles={toggles} {way} to {to}: {got:?} for {:?}, {said:?}", on_the_jaw(&world, to)));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The source of the Slot is the stock of each setup: made from the jaw, or a
/// box with the jaw in it and the part away from it. One of the setups is turned.
/// A jaw with a tag does not turn, so its places stay. Setup2 takes the block of
/// Setup1, and that turns, so they ask. With a part that turns too, they go along
/// and ask, as at a turn of the setup.
#[test]
fn a_new_setup_reads_the_fixture_in_its_stock_without_the_turn() {
    let mut bad = Vec::new();
    let kinds = [(true, 0.0), (true, -120.0), (false, 0.0)];
    for ((tagged, away), turned, way) in kinds.into_iter().flat_map(|k| ["Setup1", "Setup2"].into_iter().flat_map(move |t| ["paste", "move"].map(|w| (k, t, w)))) {
        let (world, mut h) = slot_on_a_jaw(tagged, if turned == "Setup1" { TURNS[0] } else { [0.0; 3] }, away);
        if turned == "Setup2" {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[0]).expect("turn Setup2"));
        }
        for setup in ["Setup1", "Setup2"] {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            let (shape, at) = if away == 0.0 {
                (StockShape::FromModel { source: "jaw".into() }, Location::default())
            } else {
                (StockShape::Box { dx: 160.0, dy: 160.0, dz: 10.0 }, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() })
            };
            h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
        }
        let mut op = op_of(&world, "Cut");
        op.src = SrcRef::Stock;
        entity(&world, "Cut").entity_view(&world).set(op.clone());
        entity(&world, "Cut").entity_view(&world).set(camcraft_app::schema::OperationMeta::default());
        let before = ends(&op);
        let (got, said) = if way == "move" {
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("Setup2"));
            (ends(&op_of(&world, "Cut")), notes(&world, "Cut"))
        } else {
            let places = Places::copy(&world, &op);
            op.setup = Some("Setup2".into());
            let mut said = Vec::new();
            places.place(&world, "Cut2", &mut op, &mut said).expect("place");
            (ends(&op), said)
        };
        let right = if away == 0.0 {
            near(got, on_the_jaw(&world, "Setup2")) && near(got, before) == tagged && said == if tagged { vec![LOOSE] } else { vec![] }
        } else {
            !near(got, before) && said == [LOOSE]
        };
        let held = said.is_empty() || way == "paste" || posts(&world, &mut h).is_err();
        if !(right && held) {
            bad.push(format!("tagged={tagged} away={away} {turned} turned, {way}: {before:?} to {got:?}, {said:?}, held={held}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The source of the Slot is the stock, or a face of the part and one of the
/// jaw. The tag moves only one of the bodies: the places stay, and the user is
/// asked. A clamp beside the stock has no operation, so its tag asks nothing.
#[test]
fn a_tag_asks_where_the_places_can_belong_to_the_body_and_only_there() {
    let top = |world: &World, name: &str| {
        let found = model::features_of(world, &entity(world, name)).expect("its faces");
        let up = found.faces.iter().filter(|f| f.normal[2].abs() > 0.9).max_by(|a, b| a.offset.total_cmp(&b.offset)).expect("a top");
        operation::GeoSel { entity: name.into(), feature: operation::FeatureSel::Face(up.id) }
    };
    for by_picks in [false, true] {
        let (world, mut h) = slot_on_a_jaw(false, TURNS[0], 0.0);
        let mut op = op_of(&world, "Cut");
        op.src = if by_picks { SrcRef::Selection(vec![top(&world, "part"), top(&world, "jaw")]) } else { SrcRef::Stock };
        entity(&world, "Cut").entity_view(&world).set(op);
        let clamp = camcraft_app::geometry::cube(Point3::new(300.0, 0.0, 0.0), Point3::new(310.0, 10.0, 10.0));
        h.execute(&world, ImportModel::from_mesh("clamp", clamp));
        h.execute(&world, TagFixture::new(&world, "clamp", Some("Setup1")).expect("tag the clamp"));
        assert!(notes(&world, "Cut").is_empty(), "by_picks={by_picks}: the clamp");
        h.execute(&world, UntagFixture::new(&world, "clamp").expect("untag the clamp"));
        assert!(notes(&world, "Cut").is_empty(), "by_picks={by_picks}: the clamp has no tag");
        let before = ends(&op_of(&world, "Cut"));
        toggle(&world, &mut h);
        assert_eq!(notes(&world, "Cut"), [LOOSE], "by_picks={by_picks}");
        assert_eq!(ends(&op_of(&world, "Cut")), before, "by_picks={by_picks}: no one move");
        assert!(posts(&world, &mut h).is_err(), "by_picks={by_picks}: held");
    }
}

/// The stock of Setup1 is made from the jaw, which has a tag. Setup2 has a box
/// with the jaw in it and the part away from it. No body turned in Setup1. Where
/// Setup2 is turned, the part turns there, so the places go along and ask. Where
/// it is not, the places stay, and they ask when Setup2 takes the turned block.
#[test]
fn a_new_setup_with_a_second_body_asks() {
    let rows = [(false, true, false), (true, true, false), (true, false, false), (true, false, true)];
    for (first, second, own, way) in rows.into_iter().flat_map(|(a, b, o)| ["paste", "move"].map(|w| (a, b, o, w))) {
        let (world, mut h) = slot_on_a_jaw(true, if first { TURNS[0] } else { [0.0; 3] }, -120.0);
        if second {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", TURNS[0]).expect("turn Setup2"));
        }
        let made = (StockShape::FromModel { source: "jaw".into() }, Location::default());
        let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
        let block = (StockShape::Box { dx: 160.0, dy: 160.0, dz: 10.0 }, at);
        for (setup, (shape, at)) in [("Setup1", made), ("Setup2", block)] {
            h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
            h.execute(&world, SetStock::new(&world, shape, at).expect("stock"));
        }
        if own {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock"));
        }
        let mut op = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(op.clone());
        entity(&world, "Cut").entity_view(&world).set(camcraft_app::schema::OperationMeta::default());
        let before = ends(&op);
        let (got, said) = if way == "move" {
            h.execute(&world, SetOperationSetup::new(&world, "Cut", Some("Setup2")).expect("Setup2"));
            (ends(&op_of(&world, "Cut")), notes(&world, "Cut"))
        } else {
            let places = Places::copy(&world, &op);
            op.setup = Some("Setup2".into());
            let mut said = Vec::new();
            places.place(&world, "Cut2", &mut op, &mut said).expect("place");
            (ends(&op), said)
        };
        let row = format!("turned: Setup1={first} Setup2={second}, own={own}, {way}: {before:?} to {got:?}, {said:?}");
        assert_eq!(said, if own { vec![] } else { vec![LOOSE] }, "{row}");
        assert_eq!(near(got, before), !second, "{row}");
    }
}

/// The jaw stands out of the block, and a different body lies in it. The jaw can
/// still be the part of an operation on the block, so its tag asks (#8906).
#[test]
fn a_tag_of_a_body_that_stands_out_of_the_block_asks() {
    let (world, mut h) = slot_on_a_jaw(false, TURNS[1], 0.0);
    let mut op = op_of(&world, "Cut");
    op.src = SrcRef::Stock;
    entity(&world, "Cut").entity_view(&world).set(op);
    let small = camcraft_app::geometry::cube(Point3::new(-2.0, -2.0, -2.0), Point3::new(2.0, 2.0, 2.0));
    h.execute(&world, ImportModel::from_mesh("small", small));
    let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 10.0 }, at).expect("stock"));
    entity(&world, "Cut").entity_view(&world).set(camcraft_app::schema::OperationMeta::default());
    assert!(notes(&world, "Cut").is_empty());
    toggle(&world, &mut h);
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
}

/// Picks on a part and on a fixture: a turn of the setup moves the one and not
/// the other, so the places go along and the user is asked.
#[test]
fn a_turn_of_the_setup_asks_when_only_some_of_the_bodies_go_along() {
    let (world, mut h) = slot_on_a_jaw(false, [0.0; 3], 0.0);
    let mut op = op_of(&world, "Cut");
    let face = |name: &str| {
        let id = model::features_of(&world, &entity(&world, name)).expect("its faces").faces[0].id;
        operation::GeoSel { entity: name.into(), feature: operation::FeatureSel::Face(id) }
    };
    op.src = SrcRef::Selection(vec![face("part"), face("jaw")]);
    entity(&world, "Cut").entity_view(&world).set(op);
    toggle(&world, &mut h);
    assert!(notes(&world, "Cut").is_empty(), "as modelled a tag moves nothing");
    turn(&world, &mut h, TURNS[0]);
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty() && ends(&op_of(&world, "Cut")) == ENDS, "undo");
}

/// The holes of a Drill go along with the tag and the untag, and its pattern
/// folder asks for the direction of the copies each time.
#[test]
fn a_tag_in_a_turned_setup_asks_for_the_direction_of_the_folder() {
    let (world, mut h, _) = super::turn_pattern::patterned(2);
    turn(&world, &mut h, TURNS[0]);
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the turn is checked"));
    let holes = super::turn::drill_holes(&world);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    assert_eq!(notes(&world, "Cut"), [LOOSE, DIRECTION]);
    assert_ne!(super::turn::drill_holes(&world), holes, "the part went back to as modelled");
    assert!(h.undo(&world) && notes(&world, "Cut").is_empty() && super::turn::drill_holes(&world) == holes, "undo");
    assert!(h.redo(&world));
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("the tag is checked"));
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    assert_eq!(notes(&world, "Cut"), [LOOSE, DIRECTION]);
}

/// Both holes of a Drill are on the part after a tag and an untag.
#[test]
fn the_holes_of_a_drill_are_on_the_part_after_a_tag_and_an_untag() {
    let (world, mut h) = super::turn::upright_drill();
    turn(&world, &mut h, TURNS[3]);
    h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
    h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
    on_the_part(&world);
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
}

/// An import as a fixture over a model that an operation cuts would tag it in
/// the same step. It is refused by name in a turned setup, and after the tag it
/// is accepted.
#[test]
fn an_import_as_a_fixture_does_not_move_a_body_silently() {
    let jaw = || ImportModel::from_mesh("jaw", camcraft_app::geometry::cube(Point3::new(30.0, -10.0, -5.0), Point3::new(60.0, 10.0, 6.0)));
    let (world, mut h) = slot_on_a_jaw(false, TURNS[0], 0.0);
    let why = ImportFixture::new(&world, jaw(), Some("Setup1")).err().map(|e| e.to_string()).expect("refused");
    assert!(why.contains("mark 'jaw' as a fixture first"), "{why}");
    toggle(&world, &mut h);
    assert!(ImportFixture::new(&world, jaw(), Some("Setup1")).is_ok(), "it has the tag");
    let (world, _) = slot_on_a_jaw(false, [0.0; 3], 0.0);
    assert!(ImportFixture::new(&world, jaw(), Some("Setup1")).is_ok(), "a setup as modelled");
}
