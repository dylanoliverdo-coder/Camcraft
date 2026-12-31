//! #8952: a stock names a body that the operation does not cut: a block left over
//! from another body, or a box with a second body in it. The operation went with
//! that body, or stayed behind when the real part moved, and posted.
//! Provenance: the rows of the issue, over the analytic plate of the parent suite.
use super::*;
use camcraft_app::geometry::cube;

#[path = "turn_long_box.rs"]
mod long_box;
#[path = "turn_box_beside_fixture.rs"]
mod box_beside_fixture;

fn at(x: f64, y: f64) -> Location {
    Location { pos: Point3::new(x, y, 0.0), ..Default::default() }
}

fn import(world: &World, h: &mut History, name: &str, lo: [f64; 3], hi: [f64; 3]) {
    let mesh = cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]));
    h.execute(world, ImportModel::from_mesh(name, mesh));
}

/// Away from the box of Setup1, and in it.
const FAR: [[f64; 3]; 2] = [[300.0, 0.0, 0.0], [310.0, 10.0, 10.0]];
const INSIDE: [[f64; 3]; 2] = [[-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]];

/// Setup1 has the box with the plate in it, and there is a second body, `other`.
/// Setup2 holds the part turned by 90 degrees, so it takes what Setup1 leaves. It
/// has a block made from `source`. `Cut` is on the stock of Setup2.
fn left_over(drill: bool, source: &str, [lo, hi]: [[f64; 3]; 2]) -> (World, History) {
    let (p, tool) = if drill { params(OpType::Drill) } else { a_slot() };
    let (world, mut h) = document(Case::Baked, tool);
    import(&world, &mut h, "other", lo, hi);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
    activate(&world, &mut h, "Setup2");
    let block = StockShape::FromModel { source: source.into() };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("a block of its own"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 90.0]).expect("turn the setup"));
    assert!(camcraft_app::setup_stock::uses_carried_stock(&world, Some("Setup2")));
    let p = if drill {
        let mut found = operation::detect_holes(&world, "Cut", &p, Some("Setup2"), &SrcRef::Entity("part".into())).expect("holes").params;
        let OpParams::Drill { holes, .. } = &mut found else { panic!("expected Drill") };
        // The hole at X-20 of the plate.
        holes.retain(|q| q.radius < 4.0);
        assert_eq!(holes.len(), 1);
        found
    } else {
        p
    };
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    (world, h)
}

/// The first case of the issue. A move of 0.2 mm and one of 45 mm pass the gouge
/// check, so only the hold stops the old place of the Slot. For the Drill a check of
/// the carried stock beside the block of Setup2 holds the post before the move too.
#[test]
fn a_block_left_over_from_a_body_beside_the_carried_box_names_no_part() {
    for (drill, mover, to) in [false, true].into_iter().flat_map(|d| {
        ["part", "other"].into_iter().flat_map(move |m| [at(0.2, 0.0), at(4.0, 1.0), at(45.0, 0.0)].map(|to| (d, m, to)))
    }) {
        let row = format!("drill={drill}, {mover} moves by {:?}", to.pos);
        let (world, mut h) = left_over(drill, "other", FAR);
        if !drill {
            posts(&world, &mut h).unwrap_or_else(|why| panic!("{row}: before the move: {why}"));
        }
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, mover, to).expect("move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}");
        assert!(cut(&world) == before, "{row}: nothing shows where the places go");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty() && cut(&world) == before, "{row}: undo");
        assert!(h.redo(&world) && notes(&world, "Cut") == [LOOSE], "{row}: redo");
        assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{row}: held");
    }
}

/// Across the edge of the box of Setup1 by 1 mm.
fn over_the_edge() -> [[f64; 3]; 2] {
    let (_, tool) = a_slot();
    let hi = model::stock_world_aabb_for(&document(Case::Baked, tool).0, Some("Setup1")).expect("the stock").max;
    [[hi.x - 3.0, -2.0, -2.0], [hi.x + 1.0, 2.0, 2.0]]
}

/// Both bodies are in the carried box, or one stands out of it. The block can name
/// the wrong one of them, so the move of each one asks. The places go along with
/// the named one only.
#[test]
fn each_of_two_bodies_in_the_carried_box_asks() {
    for (place, source, mover, to) in [INSIDE, over_the_edge()].into_iter().flat_map(|place| {
        [("other", "part"), ("part", "other"), ("other", "other"), ("part", "part")]
            .into_iter()
            .flat_map(move |(s, m)| [at(0.2, 0.0), at(4.0, 1.0), at(45.0, 0.0)].map(|to| (place, s, m, to)))
    }) {
        let row = format!("other at {place:?}, the block of {source}, {mover} moves by {:?}", to.pos);
        let (world, mut h) = left_over(false, source, place);
        let before = cut(&world);
        h.execute(&world, MoveModel::new(&world, mover, to).expect("move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}");
        assert_eq!(cut(&world) != before, mover == source, "{row}: the places go with the named body only");
        assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{row}: held");
        while !notes(&world, "Cut").is_empty() {
            assert!(h.undo(&world), "{row}: undo");
        }
        assert!(cut(&world) == before, "{row}: undo");
    }
}

/// #8877: Setup2 holds the part turned, so a tag or an untag moves a body there too.
/// Each of the two bodies asks for it, and a paste after it. The places stay.
#[test]
fn a_tag_of_each_of_two_bodies_in_the_carried_box_asks() {
    for (source, tagged) in [("other", "part"), ("part", "other"), ("other", "other"), ("part", "part")] {
        let row = format!("the block of {source}, a tag of {tagged}");
        let (world, mut h) = left_over(false, source, INSIDE);
        let before = cut(&world);
        let places = Places::copy(&world, &before);
        h.execute(&world, TagFixture::new(&world, tagged, Some("Setup2")).expect("tag"));
        assert!(cut(&world) == before, "{row}: the places stay");
        let (said, post) = (notes(&world, "Cut"), posts(&world, &mut h));
        assert!(said == [LOOSE] && post.as_ref().is_err_and(|why| why.contains(LOOSE)), "{row}: {said:?}, posts={}", post.is_ok());
        let (mut op, mut said) = (before.clone(), Vec::new());
        places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
        assert_eq!(said, [LOOSE], "{row}: the paste");
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        h.execute(&world, UntagFixture::new(&world, tagged).expect("untag"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}: the untag");
        // The post wrote its stamp, so only the places are compared.
        assert!(cut(&world).params == before.params, "{row}: the places stay at the untag");
        assert!(h.undo(&world) && notes(&world, "Cut").is_empty(), "{row}: undo");
    }
}

/// The two bodies are in one model group, so they move together. The places go
/// along with the body of the block, and the question stays, in each order of the
/// members: the move of the second body does not write over that of the first.
#[test]
fn the_order_of_the_members_of_a_group_decides_nothing() {
    use camcraft_app::commands::{CreateModelGroup, MoveModelGroup, RotateModelGroup};
    for (source, turn) in [("other", false), ("part", false), ("other", true), ("part", true)] {
        let ends = [["part", "other"], ["other", "part"]].map(|members| {
            let row = format!("the block of {source}, turn={turn}, members {members:?}");
            let (world, mut h) = left_over(false, source, INSIDE);
            let group = CreateModelGroup::new(&world, None, &members.map(str::to_owned)).expect("group");
            let key = group.name().to_owned();
            h.execute(&world, group);
            let before = cut(&world);
            if turn {
                h.execute(&world, RotateModelGroup::new(&world, &key, None, 2, 0.1).expect("turn the group"));
            } else {
                h.execute(&world, MoveModelGroup::new(&world, &key, None, 0, 45.0).expect("move the group"));
            }
            let after = cut(&world);
            assert!(after != before, "{row}: the places go along");
            assert_eq!(notes(&world, "Cut"), [LOOSE], "{row}");
            assert!(h.undo(&world) && cut(&world) == before && notes(&world, "Cut").is_empty(), "{row}: undo");
            assert!(h.redo(&world) && cut(&world) == after && notes(&world, "Cut") == [LOOSE], "{row}: redo");
            assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{row}: held");
            after
        });
        assert!(ends[0] == ends[1], "the block of {source}, turn={turn}: one end for the two orders");
    }
}

/// The block names the correct part. While the part has a share of the carried box,
/// the places go along and nothing asks. The move that takes it out of the box asks,
/// because the box stays: no later move brings the places back.
#[test]
fn the_part_asks_when_it_leaves_the_carried_box() {
    let (world, mut h) = left_over(false, "part", FAR);
    // The setup turns the part by 90 degrees, so X of the document is Y here.
    let y = |world: &World| match cut(world).params {
        OpParams::Slot { a, .. } => a.y,
        other => panic!("expected Slot, got {other:?}"),
    };
    let start = y(&world);
    for x in [45.0, 45.2, 0.0] {
        h.execute(&world, MoveModel::new(&world, "part", at(x, 0.0)).expect("move"));
        assert!(notes(&world, "Cut").is_empty(), "X{x}: it has a share of the box");
        assert!((y(&world) - start - x).abs() < 1e-9, "X{x}: the places go along");
    }
    h.execute(&world, MoveModel::new(&world, "part", at(100.0, 0.0)).expect("move out"));
    assert_eq!(notes(&world, "Cut"), [LOOSE], "out of the box");
    let out = cut(&world).params;
    assert!((y(&world) - start - 100.0).abs() < 1e-9, "the places go along");
    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "held");
    // A confirmation covers one move only: the way back asks again.
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    h.execute(&world, MoveModel::new(&world, "part", at(0.0, 0.0)).expect("move back"));
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the way back");
    assert!(cut(&world).params == out, "nothing shows where the places go");
    assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "held on the way back");
}

/// The body of the block has a tag now, so the part is the only body without a tag in
/// the carried box. A third body stands away, so the box names no part. The move of
/// the part takes nothing along, and asks.
#[test]
fn the_part_asks_when_the_body_of_the_block_is_a_fixture() {
    let (world, mut h) = left_over(false, "other", INSIDE);
    import(&world, &mut h, "third", FAR[0], FAR[1]);
    h.execute(&world, TagFixture::new(&world, "other", Some("Setup2")).expect("tag"));
    // The setup is turned, so the tag moves the body there (#8877).
    assert_eq!(notes(&world, "Cut"), [LOOSE], "the tag");
    h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
    let before = cut(&world);
    assert!(notes(&world, "Cut").is_empty());
    h.execute(&world, MoveModel::new(&world, "part", at(0.2, 0.0)).expect("move the part"));
    assert_eq!(notes(&world, "Cut"), [LOOSE]);
    assert!(cut(&world) == before, "the places stay");
}

/// The paste asks where the move asks, and a paste with no move is silent.
#[test]
fn a_paste_asks_when_a_body_in_the_carried_box_moved() {
    for source in ["other", "part"] {
        for (mover, x) in [("other", 0.0), ("other", 0.2), ("other", 45.0), ("part", 0.2), ("part", 45.0)] {
            let (world, mut h) = left_over(false, source, INSIDE);
            let mut op = cut(&world);
            let (places, mut said) = (Places::copy(&world, &op), Vec::new());
            if x > 0.0 {
                h.execute(&world, MoveModel::new(&world, mover, at(x, 0.0)).expect("move"));
            }
            places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
            assert_eq!(said, vec![LOOSE; usize::from(x > 0.0)], "the block of {source}, {mover} moves by X{x}");
        }
    }
}

/// The box of Setup1 with a small body in it. The block of Setup2 is made from the
/// plate, and Setup3 has none.
fn small_body_in_the_box(setup: &str) -> (World, History) {
    let (p, tool) = a_slot();
    let (world, mut h) = document(Case::Baked, tool);
    import(&world, &mut h, "other", INSIDE[0], INSIDE[1]);
    for name in &SETUPS[1..] {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("a setup"));
        activate(&world, &mut h, name);
        if *name == "Setup2" {
            let block = StockShape::FromModel { source: "part".into() };
            h.execute(&world, SetStock::new(&world, block, Location::default()).expect("a block of its own"));
        }
        h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::FromPrevious).expect("what is left"));
    }
    activate(&world, &mut h, setup);
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p).expect("create"));
    (world, h)
}

/// The second case of the issue. While the part has a tag, the small body is the
/// only one without a tag, and the box names it.
#[test]
fn a_part_that_turns_as_a_fixture_asks_also_with_a_small_body_in_its_box() {
    for setup in SETUPS {
        let (world, mut h) = small_body_in_the_box(setup);
        let before = cut(&world);
        turn_part(&world, &mut h);
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{setup}: the turn");
        assert!(cut(&world).params == before.params, "{setup}: a fixture takes no slot along");
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("checked"));
        // The turned plate stands out of the box, and is still the part.
        let turned = model::transform_of(&world, &model::find_by_name(&world, "part").unwrap()).unwrap();
        let to = Location { pos: Point3::new(turned.pos.x + 0.2, turned.pos.y, turned.pos.z), ..turned };
        h.execute(&world, MoveFixture::new(&world, "part", to).expect("a small move"));
        assert_eq!(notes(&world, "Cut"), [LOOSE], "{setup}: the move of 0.2 mm");
        h.execute(&world, UntagFixture::new(&world, "part").expect("untag"));
        assert!(posts(&world, &mut h).is_err_and(|why| why.contains(LOOSE)), "{setup}: held after the tag is gone");
    }
}

/// The part moves as a fixture between the copy and the paste.
#[test]
fn a_paste_asks_when_the_tagged_part_moved_beside_a_small_body() {
    for moved in [false, true] {
        let (world, mut h) = small_body_in_the_box("Setup1");
        h.execute(&world, TagFixture::new(&world, "part", Some("Setup1")).expect("tag"));
        let mut op = cut(&world);
        let (before, places, mut said) = (op.clone(), Places::copy(&world, &op), Vec::new());
        if moved {
            h.execute(&world, MoveFixture::new(&world, "part", at(0.2, 0.0)).expect("move"));
        }
        places.place(&world, "Cut2", &mut op, &mut said).expect("a paste");
        assert!(op == before, "moved={moved}: the slot stays");
        assert_eq!(said, vec![LOOSE; usize::from(moved)], "moved={moved}");
    }
}

/// An imported vise stands round the block: its box holds the block, and its solid
/// only touches it. Its move asks nothing while the part is in the block. A solid
/// that sinks into the block asks.
#[test]
fn a_vise_round_the_block_asks_nothing() {
    let (p, tool) = a_slot();
    let block = model::stock_world_aabb_for(&document(Case::Baked, tool).0, Some("Setup1")).expect("the stock");
    let (lo, hi) = (block.min, block.max);
    for (gap, asks) in [(0.0, false), (-1.0, true)] {
        let (world, mut h) = document(Case::Baked, tool);
        let jaw = |from: f64, to: f64| cube(Point3::new(lo.x - 5.0, from, lo.z - 5.0), Point3::new(hi.x + 5.0, to, hi.z - 2.0));
        let mut steel = jaw(lo.y - 20.0, lo.y - gap).facets.to_vec();
        steel.extend_from_slice(&jaw(hi.y + gap, hi.y + 20.0).facets);
        h.execute(&world, ImportModel::from_mesh("vise", Mesh::from_facets(steel)));
        h.execute(&world, TagFixture::new(&world, "vise", Some("Setup1")).expect("tag"));
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, SrcRef::Stock, p.clone()).expect("create"));
        h.execute(&world, MoveFixture::new(&world, "vise", at(3.0, 0.0)).expect("move the vise"));
        assert_eq!(notes(&world, "Cut"), vec![LOOSE; usize::from(asks)], "gap={gap}");
    }
}
