//! A stock at an angle in the vise: the jaws would meet it on edges. The block is 100 x 60 x 30.
//! Provenance: our own tests.

use super::*;
use crate::commands::ActivateSetup;

const WAY_OUT: &str = "and no flat face: turn the part by 90 degrees, or without the vise";

/// The turn is refused by the name of the vise with what to do, and nothing moves.
fn refused(j: &Job, v: &str, deg: f64) {
    let was = j.file();
    let why = j.turn([0.0, 0.0, deg]).err().unwrap_or_else(|| panic!("{deg} degrees: the jaws close on edges"));
    assert!(why.contains(&format!("'{v}'")) && why.contains(WAY_OUT), "{deg}: {why}");
    assert_eq!(j.file(), was, "{deg}");
}

/// The project as it is saved, without the counts of its meshes: the undo of each part turn
/// gives the stock a new one.
fn saved(j: &Job) -> String {
    j.file().lines().filter(|l| !l.trim_start().starts_with("\"rev\"")).collect()
}

/// The turn goes, the check has nothing against it, and one undo gives the same project back.
fn goes(j: &mut Job, v: &str, deg: f64, open: f64) {
    let was = saved(j);
    let turn = j.turn([0.0, 0.0, deg]).unwrap_or_else(|why| panic!("{deg}: {why}"));
    j.h.execute(&j.w, turn);
    let f = j.fact(v);
    assert!((j.open(v) - open).abs() < 1e-6 && f.found.is_empty() && f.seat.is_some() && !f.on_edges, "{deg}: {f:?}");
    assert!(j.h.undo(&j.w));
    assert!(saved(j) == was, "{deg}: undone");
}

#[test]
fn a_block_turns_in_the_vise_by_quarters_only() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    for deg in [37.0, 5.0, 0.5, -45.0, 89.5] {
        refused(&j, &v, deg);
    }
    for (deg, open) in [(90.0, 100.0), (180.0, 60.0), (-90.0, 100.0)] {
        goes(&mut j, &v, deg, open);
    }
    // Laid on its long side, and on that side at an angle.
    let laid = |deg| j.turn(deg).err();
    assert_eq!(laid([90.0, 0.0, 0.0]), None);
    assert!(laid([90.0, 0.0, 5.0]).is_some_and(|why| why.contains(WAY_OUT)), "{:?}", laid([90.0, 0.0, 5.0]));
    // The plain turn, without the vise, is as it was.
    assert!(AlignPartToSetup::turn_by(&j.w, "Setup1", [0.0, 0.0, 37.0], TurnPivot::PartCentre).is_ok());
}

/// A round bar meets the jaws on a line at any angle; a hexagon has a face there each 60.
#[test]
fn a_round_turns_by_any_angle_and_a_hexagon_by_sixty() {
    let mut j = Job::new(Some("Setup1"), (40.0, 40.0));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::Cylinder { diameter: 60.0, height: 30.0 }, Location::default()).expect("a bar"));
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    for deg in [37.0, 5.0, 0.5, 90.0] {
        goes(&mut j, &v, deg, 60.0);
    }

    // 60 over the flats, which are at Y -30 and 30: the corners are 30 / cos 30 from the middle.
    let mut j = Job::new(Some("Setup1"), (40.0, 40.0));
    let corner = |k: u32| (f64::from(k) * std::f64::consts::FRAC_PI_3).sin_cos();
    let at = |k: u32, z: f64| Point3::new(corner(k).1 * 30.0 / 30.0_f64.to_radians().cos(), corner(k).0 * 30.0 / 30.0_f64.to_radians().cos(), z);
    let mut t = Vec::new();
    for k in 0..6 {
        t.extend([crate::geometry::Triangle::new(at(k, 0.0), at(k + 1, 0.0), at(k + 1, 30.0)), crate::geometry::Triangle::new(at(k, 0.0), at(k + 1, 30.0), at(k, 30.0))]);
        t.extend([crate::geometry::Triangle::new(Point3::new(0.0, 0.0, 30.0), at(k, 30.0), at(k + 1, 30.0)), crate::geometry::Triangle::new(Point3::new(0.0, 0.0, 0.0), at(k + 1, 0.0), at(k, 0.0))]);
    }
    j.h.execute(&j.w, ImportModel::from_mesh("hexagon", Mesh::from_facets(t)));
    j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "hexagon".into() }, Location::default()).expect("a stock"));
    let v = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(super::at(0.0, 30.0, 0.0)));
    for deg in [30.0, 37.0, 90.0] {
        refused(&j, &v, deg);
    }
    let turn = j.turn([0.0, 0.0, 60.0]).expect("a face is at the jaws");
    j.h.execute(&j.w, turn);
    assert!((j.open(&v) - 60.0).abs() < 2e-3 && j.fact(&v).seat.is_some() && !j.fact(&v).on_edges, "{:?}", j.fact(&v));
}

/// The second setup takes over the block that the first one leaves.
#[test]
fn a_stock_that_a_setup_takes_over_turns_by_quarters_too() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    j.h.execute(&j.w, CreateSetup::new(&j.w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    j.h.execute(&j.w, ActivateSetup::new(&j.w, Some("Setup2")).expect("active"));
    let takes = crate::commands::SetSetupStockSource::new(&j.w, "Setup2", crate::setup_stock::StockSource::FromPrevious).expect("takes it over");
    j.h.execute(&j.w, takes);
    j.setup = Some("Setup2");
    assert!(crate::held_stock::taken(&j.w, j.setup).is_some(), "the input state");
    let v = j.vise(&listed("125 mm"), VisePlacement::FitStock);
    for deg in [37.0, 5.0, 0.5] {
        refused(&j, &v, deg);
    }
    goes(&mut j, &v, 90.0, 100.0);
}

/// The user placed the vise at 37 degrees, and "Put the part in the vise" closes it on two
/// edges, as on `main`. No line says that it is right, after a raise either, and it goes with
/// no stock and no turn.
#[test]
fn no_good_word_on_a_block_that_is_held_by_its_edges() {
    let mut j = Job::new(Some("Setup1"), (100.0, 60.0));
    let a = 37.0_f64.to_radians();
    let to = Location { pos: Point3::new(-60.0 * a.sin(), 60.0 * a.cos(), 0.0), rot: quat_from_axis_angle(2, a) };
    let v = j.vise(&listed("125 mm").with_opening(120.0), VisePlacement::At(to));
    j.h.execute(&j.w, SeatFixture::new(&j.w, &v).expect("as on main"));
    let f = j.fact(&v);
    assert!(f.placed && f.seat.is_some() && f.found.is_empty(), "the input state: {f:?}");
    assert!((j.open(&v) - (100.0 * a.sin() + 60.0 * a.cos())).abs() < 2e-3, "{}", j.open(&v));
    assert!(f.on_edges && f.sound().is_none(), "{f:?}");
    let raise = RaiseInVise::new(&j.w, j.setup, &v, 5.0).expect("raises");
    assert!(raise.was().is_none() && raise.now().is_none());
    refused(&j, &v, 180.0);
    let was = j.pos(&v);
    let said = j.follow(100.0, 70.0);
    assert!(said.moved.is_empty() && said.stayed.len() == 1 && said.stayed[0].1.contains("an edge of it and no flat face"), "{:?}", said.stayed);
    assert_eq!(j.pos(&v), was);
}

/// A stock with a flat back at Y -30 and a ridge at Y 30, 100 high: one jaw meets the face and
/// the other one the ridge, whichever way round it lies in the vise.
#[test]
fn both_jaws_need_a_face() {
    for side in [1.0, -1.0] {
        let mut j = Job::new(Some("Setup1"), (40.0, 40.0));
        let ring = [(-40.0, -30.0), (40.0, -30.0), (40.0, 10.0), (0.0, 30.0), (-40.0, 10.0)].map(|(x, y)| (side * x, side * y));
        let bar = along_x(&ring, &[(0, 1, 2), (0, 2, 3), (0, 3, 4)]);
        let up = |p: Point3| Point3::new(p.y, p.z, p.x + 50.0);
        let bar = Mesh::from_facets(bar.facets.iter().map(|t| crate::geometry::Triangle::new(up(t.a), up(t.b), up(t.c))).collect::<Vec<_>>());
        j.h.execute(&j.w, ImportModel::from_mesh("ridge", bar));
        j.h.execute(&j.w, SetStock::new(&j.w, StockShape::FromModel { source: "ridge".into() }, Location::default()).expect("a stock"));
        let v = j.vise(&listed("125 mm").with_opening(60.0), VisePlacement::At(at(0.0, 30.0, 0.0)));
        assert!(j.fact(&v).seat.is_some() && j.fact(&v).on_edges, "{side}: {:?}", j.fact(&v));
    }
}
