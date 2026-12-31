//! #8636: a new version of a part (`UpdateModel`) can hold its shape turned.
//! The direction of a pattern folder stays where it was, as after a turn of
//! the part (#8412), so the folder asks for a review of the direction. A turn
//! cannot be read safely from a new mesh, so each new shape asks.
//! Provenance: the steps of the issue, over the plate of the parent suite.
use super::turn_pattern::{DIRECTION, notes, patterned};
use super::turn_pattern_older_part::older_quiet;
use super::version_places::post;
use super::*;
use camcraft_app::commands::turn_places::{SHAPE, VERSION};
use camcraft_app::commands::{MarkOperationReviewed, TurnFixture, UpdateModel};
use camcraft_app::project::{open, save_text};

/// The plate turned about Z through its centre (the origin), by `deg`.
fn turned(deg: f64) -> Vec<Triangle> {
    let rot = setup_align::rotation_from_angles([0.0, 0.0, deg]).expect("turn");
    moved(target(), Point3::new(0.0, 0.0, 0.0), rot)
}

fn update(world: &World, h: &mut History, name: &str, tris: Vec<Triangle>) {
    h.execute(world, UpdateModel::new(world, name, Mesh::from_facets(tris)).expect("the new version"));
}

/// The member asks for its own places too (#8811), and one review clears both.
fn assert_held(world: &World, h: &mut History, what: &str) {
    assert_eq!(notes(world, "Cut"), [VERSION, DIRECTION], "{what}");
    let why = post(world, h).expect_err("the copies are not on the part");
    assert!(why.contains("direction of the copies"), "{what}: {why}");
}

/// The steps of the issue: on `main` both turns posted with no note, and the
/// hole that was at X-20 is at X20 in the version turned by 180.
#[test]
fn a_new_version_with_the_shape_turned_holds_its_pattern_folder() {
    for deg in [90.0, 180.0] {
        let (world, mut h, _) = patterned(2);
        assert!(notes(&world, "Cut").is_empty(), "{deg}: no note before the new version");
        update(&world, &mut h, "part", turned(deg));
        assert_held(&world, &mut h, &format!("a new version turned by {deg}"));
        // The user states that the direction is right: the note goes.
        h.execute(&world, MarkOperationReviewed::new(&world, "Cut").expect("a note, not a refusal"));
        assert!(notes(&world, "Cut").is_empty(), "{deg}: reviewed");
        // Undo of the review and of the new version: the old shape asks nothing.
        assert!(h.undo(&world) && h.undo(&world) && h.undo(&world), "{deg}: the review, the path and the version");
        assert!(notes(&world, "Cut").is_empty(), "{deg}: undo removes the hold");
    }
}

/// The note stays in a saved file and goes only with a review there.
#[test]
fn the_note_of_a_new_version_stays_in_the_file() {
    let (world, mut h, _) = patterned(2);
    update(&world, &mut h, "part", turned(90.0));
    let read = new_world();
    open(&read, &save_text(&world).expect("save")).expect("open");
    assert_eq!(notes(&read, "Cut"), [VERSION, DIRECTION], "the file keeps the hold");
    let mut h = History::default();
    h.execute(&read, MarkOperationReviewed::new(&read, "Cut").expect("reviewed"));
    let again = new_world();
    open(&again, &save_text(&read).expect("save")).expect("open");
    assert!(notes(&again, "Cut").is_empty(), "the file keeps the review");
}

/// The same shape again asks nothing. A folder with one copy has no direction
/// to check: only its member asks (#8811).
#[test]
fn a_new_version_that_moves_no_member_asks_nothing() {
    let (world, mut h, _) = patterned(2);
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape");
    let (world, mut h, _) = patterned(1);
    update(&world, &mut h, "part", turned(90.0));
    assert_eq!(notes(&world, "Cut"), [VERSION], "one copy is the member itself");
}

/// A new version of a fixture asks as its turn does (#8605, `Changes::model`):
/// a tagged body can be the part, so it asks; a plate that CamCraft made asks
/// only when an operation cuts it.
#[test]
fn a_new_version_of_a_fixture_asks_as_its_turn_does() {
    use camcraft_app::commands::{InsertPlate, PlatePlacement, TagFixture, UntagFixture};
    let (world, mut h, _) = patterned(2);
    h.execute(&world, TagFixture::new(&world, "part", None).expect("the part is a fixture now"));
    update(&world, &mut h, "part", turned(180.0));
    h.execute(&world, UntagFixture::new(&world, "part").expect("a part again"));
    assert_held(&world, &mut h, "a new version turned by 180 while the part was a fixture");

    let (world, mut h, _) = patterned(2);
    h.execute(&world, ImportModel::from_mesh("vise", Mesh::from_facets(moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]))));
    h.execute(&world, TagFixture::new(&world, "vise", None).expect("a fixture"));
    update(&world, &mut h, "vise", turned(90.0));
    assert_eq!(notes(&world, "Cut"), [DIRECTION], "an imported body can be a part: once too many here, as after its turn");

    for cut in [false, true] {
        let (world, mut h, _) = patterned(2);
        let p = camcraft_app::plate::preset("300 x 300 mm").expect("preset").params();
        let at = Location { pos: Point3::new(-150.0, -150.0, -50.0), ..Default::default() };
        let cmd = InsertPlate::new(&world, &p, None, PlatePlacement::At(at)).expect("plate");
        let plate = cmd.name().to_owned();
        h.execute(&world, cmd);
        if cut {
            // No command makes an operation on a plate: a file can hold one.
            let e = model::find_by_name(&world, "Cut").expect("op");
            let op = model::operation_of(&world, &e).expect("params");
            e.entity_view(&world).set(camcraft_app::schema::Operation { src: SrcRef::Entity(plate.clone()), ..op });
        }
        update(&world, &mut h, &plate, turned(90.0));
        let want: &[&str] = if cut { &[VERSION, DIRECTION] } else { &[] };
        assert_eq!(notes(&world, "Cut"), want, "a plate that an operation cuts={cut}");
    }
}

/// A new shape of a part asks for each folder, as a turn of a part does: the
/// folder can hold no member of that part now and get one later.
#[test]
fn a_folder_with_a_member_of_another_part_remembers_the_new_version() {
    use super::turn_pattern::regroup;
    let (world, mut h, folder) = patterned(2);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(moved(target(), Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]))));
    let (p, tool) = params(OpType::Drill);
    detected(&world, &mut h, "Other", tool, &SrcRef::Entity("other".into()), p).expect("holes of the other part");
    regroup(&world, &mut h, &folder, &["Other"]);
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(notes(&world, "Other"), [DIRECTION], "a new version of a part asks for each folder: once too many here");
    regroup(&world, &mut h, &folder, &["Other", "Cut"]);
    assert_eq!(notes(&world, "Cut"), [VERSION, DIRECTION], "its places are on the part (#8811)");
    assert_eq!(notes(&world, "Other"), [DIRECTION], "its places are on the other part");
}

/// A copy of the operation from before the new version goes into the folder.
#[test]
fn an_operation_that_is_pasted_into_the_folder_after_the_new_version_is_held() {
    use super::turn_pattern::regroup;
    use camcraft_app::commands::PasteOperation;
    use camcraft_app::commands::turn_places::Places;
    let (world, mut h, folder) = patterned(2);
    let mut op = model::operation_of(&world, &model::find_by_name(&world, "Cut").unwrap()).unwrap();
    let places = Places::copy(&world, &op);
    update(&world, &mut h, "part", turned(180.0));
    let mut carried = Vec::new();
    places.place(&world, "Pasted", &mut op, &mut carried).expect("the places of the copy");
    h.execute(&world, PasteOperation::new(&world, "Pasted", op, carried).expect("paste"));
    assert_eq!(notes(&world, "Pasted"), [SHAPE], "not in the folder yet");
    regroup(&world, &mut h, &folder, &["Pasted"]);
    assert_eq!(notes(&world, "Pasted"), [SHAPE, DIRECTION]);
}

/// A Drill on the hole at X-20 of a `FromModel` stock copy of the part, in a
/// row X x2 folder.
fn patterned_stock() -> (World, History) {
    use camcraft_app::commands::{CreatePatternFolder, SetStock};
    use camcraft_app::schema::PatternOrder;
    use camcraft_app::stock::StockShape;
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    let from_model = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, from_model, Default::default()).expect("stock copy of the part"));
    detected(&world, &mut h, "Cut", tool, &SrcRef::Stock, p).expect("holes of the stock copy");
    let entity = model::find_by_name(&world, "Cut").expect("op");
    let mut op = model::operation_of(&world, &entity).expect("params");
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1, "the hole at X-20");
    h.execute(&world, EditOperationParams::new(&world, "Cut", op.params).expect("one hole"));
    let kind = super::turn_pattern::row([1.0, 0.0, 0.0], 2);
    let folder = CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Cut".into()]).expect("folder");
    h.execute(&world, folder);
    assert!(notes(&world, "Cut").is_empty(), "no note before the new version");
    (world, h)
}

/// A member that cuts a `FromModel` stock copy of the part: a version turned
/// by 180 holds the folder, and the same shape again asks nothing.
#[test]
fn a_new_version_holds_a_folder_whose_member_cuts_a_stock_copy() {
    let (world, mut h) = patterned_stock();
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape in the model and in the copy");
    update(&world, &mut h, "part", turned(180.0));
    assert_held(&world, &mut h, "a stock copy turned by 180");
}

/// The pre-check of #8754: the stock copy holds the old plate, and the model
/// of that name is already the turned plate (#7475: a delete and a new import
/// between them). The new version is the model again, but the copy turns.
#[test]
fn a_stock_copy_with_another_shape_than_its_model_asks() {
    use camcraft_app::commands::DeleteEntity;
    let (world, mut h) = patterned_stock();
    h.execute(&world, DeleteEntity::new(&world, "part").expect("delete the part"));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(turned(180.0))));
    assert!(notes(&world, "Cut").is_empty(), "the copy has not changed yet");
    update(&world, &mut h, "part", turned(180.0));
    assert_held(&world, &mut h, "the copy changes from the old plate to the turned one");
}

/// The pre-check of #8754: the folder remembers the new version, whatever its
/// members are, so a member that was out of it then is held when it is back.
#[test]
fn a_member_that_was_out_of_the_folder_during_the_new_version_is_held_when_it_is_back() {
    use super::turn_pattern::regroup;
    let (world, mut h, folder) = patterned(2);
    regroup(&world, &mut h, &folder, &[]);
    update(&world, &mut h, "part", turned(180.0));
    regroup(&world, &mut h, &folder, &["Cut"]);
    assert_held(&world, &mut h, "back in the folder after the new version");
}

/// Where the member of [`plate_stock`] cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// On the stock of Setup1, which is made from the plate.
    First,
    /// On what Setup1 leaves: Setup2 has no stock of its own.
    Carried,
    /// On a DXF profile, which lies on the stock of Setup1.
    Profile,
    /// On the own block of Setup2, which takes nothing from Setup1.
    OwnBlock,
    /// On the part. No stock is made from the plate.
    Part,
}

/// A plate that CamCraft made (not square: a quarter turn is a new shape), and `Cut` in a folder with two copies.
fn plate_stock(at: At) -> (World, History, String) {
    use camcraft_app::commands::{
        ActivateSetup, CreatePatternFolder, CreateSetup, ImportDxf, InsertPlate, PlatePlacement, SetSetupStockSource,
    };
    use camcraft_app::schema::PatternOrder;
    use camcraft_app::{setup, setup_stock::StockSource};
    const DXF: &str = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\ncut\n90\n4\n70\n1\n10\n-15\n20\n-15\n10\n15\n20\n-15\n10\n15\n20\n15\n10\n-15\n20\n15\n0\nENDSEC\n0\nEOF\n";
    let tool = "EM-0600-4FL";
    let (world, mut h) = document(Case::Baked, tool);
    let p = camcraft_app::plate::preset("400 x 300 mm").expect("preset").params();
    let lies = Location { pos: Point3::new(-200.0, -150.0, -50.0), ..Default::default() };
    let cmd = InsertPlate::new(&world, &p, None, PlatePlacement::At(lies)).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    if at != At::Part {
        let made = StockShape::FromModel { source: plate.clone() };
        h.execute(&world, SetStock::new(&world, made, lies).expect("a stock made from the plate"));
    }
    if matches!(at, At::Carried | At::OwnBlock) {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup2"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
        if at == At::Carried {
            h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("what is left"));
        } else {
            let block = StockShape::Box { dx: 4.0 * CELL, dy: 2.0 * CELL, dz: 2.0 * HALF_T };
            h.execute(&world, SetStock::new(&world, block, Location::default()).expect("a block"));
        }
        assert_eq!(setup::stock_entity(&world, Some("Setup2")).is_some(), at == At::OwnBlock, "{at:?}: the own stock of Setup2");
    }
    let src = match at {
        At::Part => SrcRef::Entity("part".into()),
        At::Profile => {
            h.execute(&world, ImportDxf::from_bytes(&world, None, "outline.dxf", DXF.as_bytes(), &Default::default()).expect("profile"));
            SrcRef::Entity("outline".into())
        }
        _ => SrcRef::Stock,
    };
    h.execute(&world, CreateOperation::new(&world, "Cut", tool, src, contour_params()).expect("create"));
    let own = model::operation_of(&world, &model::find_by_name(&world, "Cut").expect("op")).expect("params").setup;
    let want = if matches!(at, At::Carried | At::OwnBlock) { "Setup2" } else { "Setup1" };
    assert_eq!(own.as_deref(), Some(want), "{at:?}");
    let kind = super::turn_pattern::row([1.0, 0.0, 0.0], 2);
    h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Cut".into()]).expect("folder"));
    assert!(notes(&world, "Cut").is_empty(), "{at:?}: no note before the new version");
    (world, h, plate)
}

/// The pre-read of #8754: a new version of a plate asks when an operation cuts
/// a stock that is made from it, by the one rule that the load reads (#8927):
/// also the stock that a later setup takes over (#8878), and the stock under a
/// DXF profile. A plate that no operation cuts asks nothing. Each row has the
/// notes of the new version, then those of the load of the turned plate.
#[test]
fn a_new_version_of_a_plate_asks_through_each_stock_that_is_made_from_it() {
    let mut seen = Vec::new();
    for at in [At::First, At::Carried, At::Profile, At::OwnBlock, At::Part] {
        let (world, mut h, plate) = plate_stock(at);
        let old = model::facets_of(&world, &model::find_by_name(&world, &plate).expect("the plate")).expect("its shape");
        let quarter = setup_align::rotation_from_angles([0.0, 0.0, 90.0]).expect("turn");
        // About the centre of the plate, which is at (200, 150) in its own frame.
        update(&world, &mut h, &plate, moved(old.to_vec(), Point3::new(350.0, -50.0, 0.0), quarter));
        let after = notes(&world, "Cut");
        assert!(h.undo(&world), "{at:?}");
        assert!(notes(&world, "Cut").is_empty(), "{at:?}: undo removes the hold");
        // The load of an older file, with the same plate turned in the document.
        h.execute(&world, TurnFixture::new(&world, &plate, 2, -90.0).expect("turn of the plate"));
        let read = new_world();
        open(&read, &older_quiet(&save_text(&world).expect("save"))).expect("open");
        let loaded: Vec<_> = notes(&read, "Cut").into_iter().filter(|n| n == DIRECTION).collect();
        seen.push((at, after, loaded));
    }
    let held = |at| if matches!(at, At::OwnBlock | At::Part) { Vec::new() } else { vec![DIRECTION.to_owned()] };
    let want: Vec<_> = seen.iter().map(|(at, ..)| (*at, held(*at), held(*at))).collect();
    assert_eq!(seen, want);
}

/// The NIT of the review of #8754: an accessory, a mod-vise jaw and a profile
/// fixture can be the part, so a new size of one asks for each folder, also
/// when no operation cuts it. That is one question too many, on purpose.
#[test]
fn a_new_size_of_a_fixture_that_can_be_a_part_asks() {
    use camcraft_app::accessory::Accessory;
    use camcraft_app::commands::{
        AccessoryPlacement, InsertAccessory, InsertPlate, InsertProfileFixture, PlaceModVisePair, PlatePlacement, SetAccessory,
        SetFixtureProfile, SetModJaw,
    };
    use camcraft_app::fixture_profile::{ExtrudeAxis, FixtureProfile, ProfilePoint};
    let away = Location { pos: Point3::new(300.0, 0.0, 0.0), ..Default::default() };
    let asked = |what: &str, world: &World| assert_eq!(notes(world, "Cut"), [DIRECTION], "{what}");

    let (world, mut h, _) = patterned(2);
    let clamp = Accessory::default_of("strap_clamp").expect("clamp");
    let cmd = InsertAccessory::new(&world, &clamp, None, AccessoryPlacement::At(away)).expect("accessory");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(notes(&world, "Cut").is_empty(), "an accessory that is put in asks nothing");
    h.execute(&world, SetAccessory::new(&world, &name, clamp.with_dim("clamp_height", 50.0).expect("dim")).expect("size"));
    asked("accessory", &world);

    let (world, mut h, _) = patterned(2);
    let bar = |v: f64| {
        let points = [(-30.0, 0.0), (30.0, 0.0), (30.0, v), (-30.0, v)].map(|(u, v)| ProfilePoint { u, v, bulge: 0.0 });
        FixtureProfile::Extruded { points: points.to_vec(), axis: ExtrudeAxis::Y, depth: 20.0 }
    };
    h.execute(&world, InsertProfileFixture::new(&world, "Bar", bar(38.0), None, away).expect("profile fixture"));
    assert!(notes(&world, "Cut").is_empty(), "a profile fixture that is put in asks nothing");
    h.execute(&world, SetFixtureProfile::new(&world, "Bar", bar(15.0)).expect("size"));
    asked("profile fixture", &world);

    // The rig of `mod_vise_edit.rs`: the fixed jaw at C14, on the -Y side of the stock.
    let (world, mut h, _) = patterned(2);
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let pair = camcraft_app::modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adjustable) = (pair.fixed(), pair.adjustable());
    let p = camcraft_app::plate::preset("770MX table 28 x 15 in").expect("preset").params();
    let (hx, hy) = p.grid().locate("C14").expect("hole");
    let at = Location { pos: Point3::new(-fixed.centre_x() - hx, -30.0 - fixed.face_offset - hy, 0.0), ..Default::default() };
    let cmd = InsertPlate::new(&world, &p, None, PlatePlacement::At(at)).expect("plate");
    let plate = cmd.name().to_owned();
    h.execute(&world, cmd);
    let cmd = PlaceModVisePair::new(&world, &plate, &fixed, &adjustable, "C14", 0.0).expect("pair");
    let jaw = cmd.names().0.to_owned();
    h.execute(&world, cmd);
    assert!(notes(&world, "Cut").is_empty(), "a jaw pair that is put in asks nothing");
    let placed = model::find_by_name(&world, &jaw).and_then(|e| camcraft_app::fixture::def_of(&world, &e)).and_then(|d| d.mod_jaw).expect("a jaw");
    h.execute(&world, SetModJaw::new(&world, &jaw, camcraft_app::modvise::JawParams { jaw_height: 20.0, body_height: 30.0, ..placed }).expect("size"));
    asked("mod-vise jaw", &world);
}
