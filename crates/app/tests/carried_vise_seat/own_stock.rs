//! #8378: a setup's own stock changes after the workholding was placed at it. The
//! fixtures stay, so the post is held with the distance, and one command (one undo
//! step) seats them again. The block is 64 x 53.72 x 29, Z 0 to 29.
//! Provenance: our own fixtures; the numbers are those of the issue.

use super::*;

use camcraft_app::commands::MoveFixture;

pub(super) type Job = (World, History);

pub(super) const VISE: &str = "Vise 125 mm";

/// The part and the block in a document with one declared setup, or with none.
pub(super) fn own(declared: bool) -> Job {
    let world = new_world();
    let mut h = History::default();
    let mesh = cube(Point3::new(-28.0, -20.0, 4.0), Point3::new(28.0, 20.0, 29.0));
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let mut j = (world, h);
    stock(&mut j, RAW, 0.0);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    j.1.execute(&j.0, AddTool::new(&j.0, TOOL, tool).expect("tool"));
    if declared {
        j.1.execute(&j.0, CreateSetup::new(&j.0, Some("Setup1"), None).expect("Setup1"));
        activate(&j.0, &mut j.1, "Setup1");
    }
    j
}

pub(super) fn stock(j: &mut Job, shape: StockShape, z: f64) {
    j.1.execute(&j.0, SetStock::new(&j.0, shape, at(0.0, 0.0, z)).expect("stock"));
}

pub(super) fn block(dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx: 64.0, dy, dz }
}

/// The vise closed on the stock as it is now, on parallels when `bars`: the stock
/// then stands 10 mm over the jaws.
pub(super) fn hold(j: &mut Job, bars: bool) {
    let p = vise::size("125 mm").expect("125 mm").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::FitStock).expect("vise"));
    if bars {
        let pair = Accessory::Parallels { height: 25.0, thickness: 3.175, length: 152.4, spacing: 40.0 };
        let to = AccessoryPlacement::UnderStockInVise { vise: VISE.into(), above: 10.0 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &pair, None, to).expect("parallels"));
    }
}

pub(super) fn holds(world: &World) -> Vec<String> {
    seat_check::findings(world).iter().filter(|f| f.level == Level::Hold).map(seat_check::Finding::text).collect()
}

fn gate(world: &World) -> Vec<String> {
    posting::verification_gate(world)
}

/// The one hold has `words`, and the post is held by it.
pub(super) fn held_by(j: &Job, words: &str) {
    let holds = holds(&j.0);
    assert!(holds.len() == 1 && holds[0].contains(words), "{words}: {holds:?}");
    assert!(gate(&j.0).contains(&holds[0]), "the post is held: {:?}", gate(&j.0));
    assert!(posting::post_setup_unwritten(&j.0).is_err());
}

fn seat_again(j: &mut Job, name: &str) {
    j.1.execute(&j.0, SeatFixture::new(&j.0, name).expect("seats"));
    assert!(holds(&j.0).is_empty(), "seated: {:?}", holds(&j.0));
}

/// The unsafe program of the issue: 2 mm of air over the parallels, and a contour
/// 1 mm over the jaws as the model shows them.
fn lifted_stock_holds_the_post(declared: bool) {
    let mut j = own(declared);
    hold(&mut j, true);
    op(&j.0, &mut j.1, "Outline", part(), contour(29.0, 20.0));
    assert!(holds(&j.0).is_empty() && gate(&j.0).is_empty(), "as fitted: {:?} {:?}", holds(&j.0), gate(&j.0));

    stock(&mut j, block(53.72, 27.0), 2.0);
    h_generate(&mut j, "Outline");
    held_by(&j, "2.000 mm over the parallels");
    let said = holds(&j.0);
    assert_eq!(said[0].starts_with("setup 'Setup1': "), declared, "{said:?}");

    let before = pose(&j.0, VISE);
    seat_again(&mut j, VISE);
    assert!(near(pose(&j.0, VISE).z - before.z, 2.0) && near(pose(&j.0, "Parallels").z, -19.0));
    h_generate(&mut j, "Outline");
    assert!(gate(&j.0).iter().any(|p| p.contains("strikes a fixture")), "the real jaw is in the way: {:?}", gate(&j.0));
    // The generate, then the seat: one step for the vise and the parallels.
    j.1.undo(&j.0);
    j.1.undo(&j.0);
    assert!(near(pose(&j.0, VISE).z, before.z) && near(pose(&j.0, "Parallels").z, -21.0));
    held_by(&j, "2.000 mm over the parallels");
}

fn h_generate(j: &mut Job, name: &str) {
    j.1.execute(&j.0, GenerateOperation::new(&j.0, name).expect(name));
}

#[test]
fn a_lifted_own_stock_holds_the_post_in_a_declared_setup() {
    lifted_stock_holds_the_post(true);
}

#[test]
fn a_lifted_own_stock_holds_the_post_in_a_document_with_no_setup() {
    lifted_stock_holds_the_post(false);
}

#[test]
fn a_narrower_stock_holds_and_the_seated_vise_is_struck_again() {
    let mut j = own(false);
    hold(&mut j, false);
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
    assert!(gate(&j.0).iter().any(|p| p.contains("strikes a fixture")), "the jaws stand over the block");
    stock(&mut j, block(49.72, 29.0), 0.0);
    h_generate(&mut j, "Top");
    held_by(&j, "off the stock");
    seat_again(&mut j, VISE);
    assert!(near(opening(&j.0, VISE), 49.72), "{}", opening(&j.0, VISE));
    h_generate(&mut j, "Top");
    assert!(gate(&j.0).iter().any(|p| p.contains("strikes a fixture")), "{:?}", gate(&j.0));
}

#[test]
fn each_change_of_the_issue_is_held_and_a_stock_that_did_not_change_is_not() {
    // (parallels, the new stock, its lowest Z, the words)
    let rows = [
        (true, block(53.72, 31.0), -2.0, "2.000 mm under the top of the parallels"),
        (true, block(49.72, 29.0), 0.0, "off the stock"),
        (true, block(57.72, 29.0), 0.0, "in the stock"),
        (false, block(49.72, 29.0), 0.0, "off the stock"),
        (false, block(29.0, 53.72), -12.36, "12.360 mm under the top of its floor"),
    ];
    for (bars, shape, z, words) in rows {
        let mut j = own(true);
        hold(&mut j, bars);
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
        assert!(holds(&j.0).is_empty(), "{words}: {:?}", holds(&j.0));
        stock(&mut j, shape, z);
        let all = holds(&j.0);
        assert!(all.iter().any(|t| t.contains(words)), "{words}: {all:?}");
        assert!(all.iter().all(|t| gate(&j.0).contains(t)), "{words}: {:?}", gate(&j.0));
    }
}

#[test]
fn a_plate_and_a_block_under_the_stock_are_held_both_ways() {
    for plated in [true, false] {
        for (shape, z, words) in [(block(53.72, 27.0), 2.0, "2.000 mm over its top"), (block(53.72, 31.0), -2.0, "2.000 mm under its top")] {
            let mut j = own(false);
            if plated {
                let p = plate::preset("300 x 300 mm").expect("preset").params();
                let to = PlatePlacement::At(at(-150.0, -150.0, 0.0));
                j.1.execute(&j.0, InsertPlate::new(&j.0, &p, None, to).expect("plate"));
            } else {
                let a = Accessory::Block { length: 76.2, width: 50.8, height: 25.4 };
                j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, -25.4))).expect("block"));
            }
            op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
            assert!(holds(&j.0).is_empty(), "plate {plated}: {:?}", holds(&j.0));
            stock(&mut j, shape, z);
            held_by(&j, words);
        }
    }
}

#[test]
fn a_chuck_that_did_not_follow_its_bar_is_held() {
    let bar = |height: f64| StockShape::Cylinder { diameter: 60.0, height };
    let mut j = own(false);
    stock(&mut j, bar(40.0), 0.0);
    let a = Accessory::default_of("three_jaw_chuck").expect("chuck");
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::OnStock).expect("fits"));
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(39.0));
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
    stock(&mut j, bar(38.0), 2.0);
    held_by(&j, "2.000 mm over its seat");
}

#[test]
fn a_bar_that_runs_through_the_bore_of_a_chuck_has_no_wrong_seat() {
    // 20 mm in the 40 mm bore. (how far under the seat it ends, the words)
    for (down, words) in [(30.0, None), (-2.0, Some("2.000 mm over its seat"))] {
        let mut j = own(false);
        stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 80.0 }, -45.0);
        let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
        let a = Accessory::ThreeJawChuck(c.gripping(20.0));
        let z = down - 45.0 - if c.stepped() { c.step_height } else { 0.0 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, z))).expect("chuck"));
        op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(34.0));
        match words {
            Some(words) => held_by(&j, words),
            None => assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0)),
        }
    }
}

#[test]
fn an_imported_fixture_and_a_tilted_vise_do_not_hold_an_own_stock() {
    let mut j = own(true);
    let base = cube(Point3::new(-50.0, -50.0, -30.0), Point3::new(50.0, 50.0, -5.0));
    j.1.execute(&j.0, ImportModel::from_mesh("My vise", base));
    j.1.execute(&j.0, TagFixture::new(&j.0, "My vise", None).expect("tag"));
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
    assert!(seat_check::findings(&j.0).is_empty(), "as before: {:?}", seat_check::findings(&j.0));

    let mut j = own(true);
    let p = low_vise(12.0).with_opening(53.72);
    // Under the block and at it: steel in the stock holds, tilted or not, and so does a
    // vise that is not at the stock (`own_moved`).
    let tilted = Location { pos: Point3::new(0.0, 26.86, -90.0), rot: camcraft_app::geometry::quat_from_axis_angle(0, 0.2) };
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(tilted)).expect("vise"));
    let name = seat_check::findings(&j.0)[0].fixture.clone();
    let high = model::entity_world_aabb(&j.0, &model::find_by_name(&j.0, &name).expect("vise")).expect("box").max.z;
    let to = Location { pos: Point3::new(0.0, 26.86, -90.0 - high), ..tilted };
    j.1.execute(&j.0, MoveFixture::new(&j.0, &name, to).expect("up to the block"));
    let all = seat_check::findings(&j.0);
    assert!(all.len() == 1 && all[0].level == Level::Unchecked && all[0].text().contains("tilted"), "{all:?}");
}
