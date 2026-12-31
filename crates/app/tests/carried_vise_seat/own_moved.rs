//! #8378: a setup's own stock that moved out of the only vise, or off the only block.
//! Nothing holds it, so the post is held, and no command says that it is seated. A
//! spare vise and a stop stay quiet beside what has the stock.
//! Provenance: our own fixtures; the numbers are those of the review of PR #8459.

use super::own_stock::{Job, VISE, block, held_by, hold, holds, own, stock};
use super::*;

use camcraft_app::commands::MoveFixture;
use camcraft_app::geometry::quat_from_axis_angle;

pub(super) fn moved(j: &mut Job, x: f64, y: f64, z: f64) {
    j.1.execute(&j.0, SetStock::new(&j.0, RAW, at(x, y, z)).expect("stock"));
}

pub(super) fn top_face(j: &mut Job) {
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
}

pub(super) fn put(j: &mut Job, a: &Accessory, to: Location) {
    j.1.execute(&j.0, InsertAccessory::new(&j.0, a, None, AccessoryPlacement::At(to)).expect("accessory"));
}

const B123: Accessory = Accessory::Block { length: 76.2, width: 50.8, height: 25.4 };

pub(super) fn import(j: &mut Job, name: &str, a: Point3, b: Point3) {
    j.1.execute(&j.0, ImportModel::from_mesh(name, cube(a, b)));
    j.1.execute(&j.0, TagFixture::new(&j.0, name, None).expect("tag"));
}

pub(super) fn said(world: &World) -> Vec<String> {
    seat_check::findings(world).iter().filter(|f| f.level == Level::Unchecked).map(seat_check::Finding::text).collect()
}

#[test]
fn a_stock_that_moved_out_of_the_only_vise_holds_the_post() {
    let wide = vise::size("125 mm").expect("125 mm").width;
    let along = 200.0 - 32.0 - 0.5 * wide;
    for declared in [true, false] {
        // Across, the opening is as wide as the stock: 200 less 53.72.
        for (x, y, z, far) in [(200.0, 0.0, 0.0, along), (0.0, 200.0, 0.0, 146.28), (0.0, -200.0, 0.0, 146.28), (200.0, 0.0, 2.0, along)] {
            let mut j = own(declared);
            hold(&mut j, false);
            moved(&mut j, x, y, z);
            top_face(&mut j);
            held_by(&j, &format!("it is {far:.3} mm beside"));
            // No command calls it seated, and the vise stays.
            let was = pose(&j.0, VISE);
            let why = SeatFixture::new(&j.0, VISE).err().expect("refused").to_string();
            assert!(why.contains("fit it to the stock"), "{why}");
            assert!(near(pose(&j.0, VISE).z, was.z));
        }
    }
}

#[test]
fn a_vise_with_parallels_that_lost_the_stock_is_named_one_time() {
    let mut j = own(true);
    hold(&mut j, true);
    moved(&mut j, 200.0, 0.0, 0.0);
    top_face(&mut j);
    held_by(&j, "does not stand between its jaws");
}

#[test]
fn a_stock_that_moved_off_the_only_block_holds_the_post() {
    let mut j = own(false);
    put(&mut j, &B123, at(0.0, 0.0, -25.4));
    top_face(&mut j);
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
    moved(&mut j, 200.0, 0.0, 0.0);
    j.1.execute(&j.0, GenerateOperation::new(&j.0, "Top").expect("again"));
    held_by(&j, "it is 129.900 mm beside");
}

#[test]
fn a_spare_vise_and_a_stop_are_quiet_beside_what_has_the_stock() {
    // The second vise stands 300 off and holds nothing.
    let mut j = own(true);
    hold(&mut j, false);
    let p = vise::size("125 mm").expect("125 mm").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(300.0, 0.0, 0.0))).expect("spare"));
    top_face(&mut j);
    assert!(holds(&j.0).is_empty() && said(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));

    // A block against the side is a stop. It does not excuse the vise that lost the stock.
    let mut j = own(true);
    put(&mut j, &B123, at(32.0 + 38.1, 0.0, 0.0));
    top_face(&mut j);
    assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 700.0, 0.0))).expect("vise"));
    held_by(&j, "does not stand between its jaws");
}

/// The stock stands 2 mm over its only block: the block is held, and an empty vise far
/// from it is only named.
#[test]
fn a_gap_over_the_only_block_is_not_said_of_an_empty_vise() {
    let mut j = own(true);
    put(&mut j, &B123, at(0.0, 0.0, -27.4));
    let p = vise::size("125 mm").expect("125 mm").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 700.0, 0.0))).expect("vise"));
    top_face(&mut j);
    held_by(&j, "2.000 mm");
    let found = seat_check::findings(&j.0);
    assert!(holds(&j.0).len() == 1 && found.iter().any(|f| f.level == Level::Note && f.fixture == VISE), "{found:?}");
}

#[test]
fn an_imported_fixture_that_can_hold_the_stock_makes_it_a_warning() {
    let p = Point3::new;
    for (what, a, b, warned) in [
        ("under it", p(150.0, -50.0, -30.0), p(250.0, 50.0, 0.0), true),
        ("beside it, touching", p(232.0, -50.0, -10.0), p(300.0, 50.0, 20.0), true),
        ("far from it", p(150.0, 400.0, -30.0), p(250.0, 500.0, 0.0), false),
    ] {
        let mut j = own(true);
        hold(&mut j, false);
        import(&mut j, "My vise", a, b);
        moved(&mut j, 200.0, 0.0, 0.0);
        top_face(&mut j);
        if warned {
            let said = said(&j.0);
            assert!(holds(&j.0).is_empty() && said.len() == 1 && said[0].contains("'My vise' can hold the stock"), "{what}: {said:?} {:?}", holds(&j.0));
        } else {
            held_by(&j, "nothing else holds the stock");
        }
    }
}

#[test]
fn a_block_lower_than_the_stock_is_said_beside_an_imported_riser() {
    // The riser's top is at Z 0.5, the block's at 0, and the stock goes up to 2.
    let mut j = own(false);
    put(&mut j, &B123, at(0.0, 0.0, -25.4));
    import(&mut j, "Riser", Point3::new(26.0, 30.0, -20.0), Point3::new(30.0, 40.0, 0.5));
    stock(&mut j, StockShape::Box { dx: 64.0, dy: 80.0, dz: 27.0 }, 2.0);
    top_face(&mut j);
    let all = said(&j.0);
    assert!(all.len() == 1 && all[0].contains("2.000 mm lower than the part"), "{all:?}");

    // A plate far under an imported vise has that vise between: no word.
    let mut j = own(false);
    let plate = plate::preset("300 x 300 mm").expect("preset").params();
    j.1.execute(&j.0, InsertPlate::new(&j.0, &plate, None, PlatePlacement::At(at(-150.0, -150.0, -60.0))).expect("plate"));
    import(&mut j, "My vise", Point3::new(-50.0, -20.0, -60.0), Point3::new(50.0, 20.0, 0.0));
    stock(&mut j, block(53.72, 29.0), 0.0);
    top_face(&mut j);
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
}

/// Two strap clamps, their toes on the stock, or `off` beside it.
fn clamps(j: &mut Job, off: f64) {
    for (x, turn) in [(22.0 + off, 0.0), (-22.0 - off, std::f64::consts::PI)] {
        let Some(Accessory::StrapClamp { strap_length, strap_width, strap_thickness, stud_diameter, stud_height, stud_offset, heel_length, .. }) =
            Accessory::default_of("strap_clamp")
        else {
            panic!("clamp")
        };
        let clamp_height = 29.0;
        let a = Accessory::StrapClamp { strap_length, strap_width, strap_thickness, stud_diameter, stud_height, stud_offset, heel_length, clamp_height };
        put(j, &a, Location { rot: quat_from_axis_angle(2, turn), ..at(x, 0.0, 0.0) });
    }
}

#[test]
fn clamps_on_the_stock_and_an_angle_plate_at_it_can_hold_it() {
    // Two strap clamps with their toes on the stock, and a vise 500 mm away.
    for (off, warned) in [(0.0, true), (60.0, false)] {
        let mut j = own(true);
        clamps(&mut j, off);
        let p = vise::size("125 mm").expect("125 mm").half_open();
        j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(500.0, 0.0, 0.0))).expect("vise"));
        let all = seat_check::findings(&j.0);
        let level = if warned { Level::Unchecked } else { Level::Hold };
        assert!(all.len() == 1 && all[0].level == level && all[0].fixture == VISE, "{off}: {all:?}");
        assert_eq!(all[0].text().contains("can hold the stock"), warned, "{all:?}");
    }

    // A plate on its edge, its top at the side of the stock (Y 26.86), then 5 mm off it.
    for (gap, level) in [(0.0, Level::Unchecked), (5.0, Level::Hold)] {
        let mut j = own(false);
        let plate = plate::preset("300 x 300 mm").expect("preset").params();
        let rot = quat_from_axis_angle(0, std::f64::consts::FRAC_PI_2);
        let to = Location { rot, ..at(-150.0, 0.0, -100.0) };
        let cmd = InsertPlate::new(&j.0, &plate, None, PlatePlacement::At(to)).expect("plate");
        let name = cmd.name().to_owned();
        j.1.execute(&j.0, cmd);
        let low = model::entity_world_aabb(&j.0, &model::find_by_name(&j.0, &name).expect("plate")).expect("box").min.y;
        let to = Location { rot, ..at(-150.0, 26.86 + gap - low, -100.0) };
        j.1.execute(&j.0, MoveFixture::new(&j.0, &name, to).expect("to the side"));
        let all = seat_check::findings(&j.0);
        assert!(all.len() == 1 && all[0].level == level, "{gap}: {all:?}");
    }
}

#[test]
fn a_tilted_vise_or_chuck_has_the_stock_only_where_it_stands_at_it() {
    let tilt = |x: f64| Location { rot: quat_from_axis_angle(0, 0.1), ..at(x, 0.0, 0.0) };
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let chuck = Accessory::default_of("three_jaw_chuck").expect("chuck");
    for vise in [true, false] {
        for (x, held) in [(400.0, true), (0.0, false)] {
            let mut j = own(false);
            if vise {
                j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(tilt(x))).expect("vise"));
            } else {
                put(&mut j, &chuck, tilt(x));
            }
            let lost = |f: &seat_check::Finding| f.level == Level::Hold && f.text().contains("nothing else holds the stock");
            let all = seat_check::findings(&j.0);
            assert_eq!(all.iter().any(lost), held, "{vise} {x}: {all:?}");
            assert_eq!(all.iter().any(|f| f.text().contains("tilted")), !held, "{vise} {x}: {all:?}");
        }
    }

    // Nor does it carry a stock that is 2 mm over its only block.
    let mut j = own(false);
    put(&mut j, &B123, at(0.0, 0.0, -25.4));
    stock(&mut j, StockShape::Box { dx: 64.0, dy: 53.72, dz: 28.5 }, 2.0);
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(Location { rot: tilt(0.0).rot, ..at(0.0, 700.0, -60.0) })).expect("tilted"));
    let all = holds(&j.0);
    assert!(all.iter().any(|t| t.contains("2.000 mm over its top")), "{all:?}");

    // A tilted vise far away does not excuse the upright one that lost the stock.
    let mut j = own(true);
    hold(&mut j, false);
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(tilt(-400.0))).expect("tilted"));
    moved(&mut j, 300.0, 0.0, 0.0);
    let all = holds(&j.0);
    assert!(all.len() == 2 && all.iter().any(|t| t.contains(&format!("'{VISE}'"))), "{all:?}");
}

/// The stock stands 2 mm over its only block. A clamp or an imported stop at its side
/// does not excuse that, and an empty chuck far away changes nothing.
#[test]
fn an_empty_chuck_does_not_excuse_a_gap_over_the_only_block() {
    let three = Accessory::default_of("three_jaw_chuck").expect("chuck");
    for clamped in [true, false] {
        for chuck in [None, Some(true), Some(false)] {
            let mut j = own(true);
            if chuck == Some(true) {
                put(&mut j, &three, at(400.0, 0.0, 0.0));
            }
            put(&mut j, &B123, at(0.0, 0.0, -27.4));
            if clamped {
                clamps(&mut j, 0.0);
            } else {
                import(&mut j, "Stop", Point3::new(32.0, -10.0, 5.0), Point3::new(60.0, 10.0, 20.0));
            }
            if chuck == Some(false) {
                put(&mut j, &three, at(400.0, 0.0, 0.0));
            }
            let all = holds(&j.0);
            assert!(all.len() == 1 && all[0].contains("2.000 mm over its top"), "{clamped} {chuck:?}: {:?}", seat_check::findings(&j.0));
            assert!(!seat_check::findings(&j.0).iter().any(|f| f.text().contains("the part touches it")), "{clamped} {chuck:?}");
        }
    }
}
