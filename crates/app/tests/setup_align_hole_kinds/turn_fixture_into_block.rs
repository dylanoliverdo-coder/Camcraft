//! #9131: a tag puts a body back to its place in the document. In a setup that
//! holds the part turned, this can take it into a block that it was away from.
//! Provenance: the pre-check of #9027, over the parent suite.
use super::turn_fixture_tag::{TURNS, ends, entity, notes, op_of, posts, slot_on_a_jaw, toggle};
use super::*;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{ActivateSetup, MoveModel, TagFixture};
use camcraft_app::schema::{Operation, OperationMeta};

/// What the Slot says after the tag of a clamp that is away from the block before
/// the tag and after it. The clamp is taken out again: a second fixture changes
/// which bodies the block can have as its part.
fn after_a_clamp(world: &World, h: &mut History) -> Vec<String> {
    let clamp = camcraft_app::geometry::cube(Point3::new(300.0, 300.0, 0.0), Point3::new(310.0, 310.0, 10.0));
    h.execute(world, ImportModel::from_mesh("clamp", clamp));
    h.execute(world, TagFixture::new(world, "clamp", Some("Setup1")).expect("tag the clamp"));
    let said = notes(world, "Cut");
    assert!(h.undo(world) && h.undo(world) && model::find_by_name(world, "clamp").is_none(), "the clamp is gone");
    said
}

/// Tags the jaw, and says what is wrong: the Slot asks, or not (`asks`). Its places
/// stay, and the undo and the redo are exact.
fn tag_and_read(world: &World, h: &mut History, asks: bool) -> Option<String> {
    let before = ends(&op_of(world, "Cut"));
    toggle(world, h);
    let said = notes(world, "Cut");
    let stay = ends(&op_of(world, "Cut")) == before;
    let back = h.undo(world) && notes(world, "Cut").is_empty() && ends(&op_of(world, "Cut")) == before;
    let again = h.redo(world) && notes(world, "Cut") == said && ends(&op_of(world, "Cut")) == before;
    let post = posts(world, h).is_ok();
    let want: &[&str] = if asks { &[LOOSE] } else { &[] };
    let right = said == want && stay && back && again && !(asks && post);
    (!right).then(|| format!("{said:?}, stay={stay} undo={back} redo={again} posts={post}"))
}

/// Setup1 has a box round the jaw, and the part is away from it. The turn takes
/// the jaw and the Slot out of the box, and the tag takes only the jaw back. After
/// a half turn the part has a share of the box, so the box said nothing of the jaw.
#[test]
fn a_tag_that_takes_the_body_into_the_block_asks() {
    let mut bad = Vec::new();
    for deg in TURNS {
        let (world, mut h) = slot_on_a_jaw(false, [0.0; 3], -120.0);
        let at = Location { pos: Point3::new(45.0, 0.0, -6.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 30.0, dz: 12.0 }, at).expect("stock"));
        let op = Operation { src: SrcRef::Stock, ..op_of(&world, "Cut") };
        entity(&world, "Cut").entity_view(&world).set(op);
        let before = ends(&op_of(&world, "Cut"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", deg).expect("turn Setup1"));
        assert!(ends(&op_of(&world, "Cut")) != before, "{deg:?}: the Slot goes along with the turn");
        // Only the tag is read here.
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        if deg.contains(&180.0) {
            assert!(after_a_clamp(&world, &mut h).is_empty(), "{deg:?}: the clamp");
        }
        if let Some(why) = tag_and_read(&world, &mut h, true) {
            bad.push(format!("{deg:?}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// Setup2 takes the block of Setup1 and holds it turned. The jaw is away from the
/// block of Setup1, and the tag takes it into the block as Setup2 holds it. With
/// the jaw away from the block in the two setups the tag asks nothing.
#[test]
fn a_tag_that_takes_the_body_into_the_carried_block_asks() {
    let mut bad = Vec::new();
    let turns = [([0.0; 3], TURNS[0]), (TURNS[1], [0.0, 0.0, -90.0])];
    for ((first, second), away) in turns.into_iter().flat_map(|t| [(t, false), (t, true)]) {
        let (world, mut h) = slot_on_a_jaw(false, first, 0.0);
        // The part is 80 x 40. The block is 160 x 40 in Setup1, 40 x 160 in Setup2.
        let at = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 160.0, dy: 40.0, dz: 10.0 }, at).expect("stock"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", second).expect("turn Setup2"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        assert!(camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2")));
        // A quarter turn puts the jaw at X-10..10, Y30..60.
        let half = 0.5_f64.sqrt();
        let x = if away { 300.0 } else { 0.0 };
        let jaw = Location { pos: Point3::new(x, 0.0, 0.0), rot: [0.0, 0.0, half, half] };
        h.execute(&world, MoveModel::new(&world, "jaw", jaw).expect("the jaw"));
        let mut op = Operation { src: SrcRef::Stock, setup: Some("Setup2".into()), ..op_of(&world, "Cut") };
        // The Slot is clear of the part, so no gouge check holds the post.
        let OpParams::Slot { a, b, .. } = &mut op.params else { panic!("expected Slot") };
        ((a.x, a.y), (b.x, b.y)) = ((x, 45.0), (x, 55.0));
        entity(&world, "Cut").entity_view(&world).set(op);
        entity(&world, "Cut").entity_view(&world).set(OperationMeta::default());
        assert!(after_a_clamp(&world, &mut h).is_empty(), "{first:?} {second:?}: the clamp");
        if let Some(why) = tag_and_read(&world, &mut h, !away) {
            bad.push(format!("Setup1 {first:?} Setup2 {second:?} away={away}: {why}"));
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}
