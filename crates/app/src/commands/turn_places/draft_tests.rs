//! Each place that a turn carries in the stored operation is one that the page
//! knows: a kind that is missing would keep an old place on the page.
//! Gate map: covers app::commands::turn_places.
//! Provenance: our own operation kinds and turn law.

use flecs_ecs::prelude::World;

use super::super::carry_points;
use super::{PagePlaces, points, take_places};
use crate::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, MoveModel, SetStock};
use crate::drilling::{CrossHole, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Mesh, Point3, Triangle, cube};
use crate::operation::{JetTabsOp, KindInfo, OpParams, OpType, SinkerSideBurnOp, SrcRef, Tilt, WireFourAxis, WireSyncPair, WireTabs, seed_params};
use crate::path_picks::PathPick;
use crate::plasma::ActionPoint;
use crate::schema::{Location, Operation};
use crate::stock::StockShape;

#[test]
fn every_place_that_a_turn_carries_is_a_place_of_the_page() {
    let quarter = Location { pos: Point3::new(1.0, 2.0, 3.0), rot: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()] };
    // A kind that the turn does not carry is named here, with its reason: the
    // turn is refused by name (a probe target, an electrode position, a window
    // along the rotary axis), or the kind stores no place, only features.
    let refused = [OpType::Probe, OpType::SinkerBurn, OpType::SinkerSideBurn, OpType::RotaryGuided];
    let feature_only = [OpType::RotaryFlow, OpType::CenterPunch];
    let mut unnamed = Vec::new();
    for kind in KindInfo::ALL.iter().map(|k| k.ty) {
        let mut p = seed_params(kind.ordinal());
        if let Some(picks) = p.path_picks_mut() {
            picks.start.push(PathPick::xy(Point2::new(3.0, 4.0)));
            picks.exit.push(PathPick::xy(Point2::new(5.0, 4.0)));
            picks.tabs.push(PathPick::xy(Point2::new(7.0, 4.0)));
        }
        let action = ActionPoint { at: Point2::new(5.0, -15.0), length: 5.0, feed: 0.5, thc_lock: true, signal: None };
        match &mut p {
            OpParams::PlasmaProfile(o) => o.rules.actions.push(action),
            OpParams::LaserProfile(o) => o.rules.actions.push(action),
            OpParams::WaterjetProfile(o) => o.rules.actions.push(action),
            OpParams::RotaryGuided { axial_window, .. } => *axial_window = Some([1.0, 9.0]),
            _ => {}
        }
        let mut moved = p.clone();
        match (carry_points(&mut moved, quarter), refused.contains(&kind), feature_only.contains(&kind)) {
            (Ok(()), false, false) if moved != p => {
                take_places(&mut moved, &p);
                assert_eq!(moved, p, "{kind:?}: a place that the page does not know");
                assert!(points(&p).is_some_and(|at| !at.is_empty()), "{kind:?}: a new version of the part does not ask for its places");
            }
            // The refusal names the place; the page takes the stored one.
            (Err(_), true, false) => {
                match &mut moved {
                    OpParams::Probe { target, .. } => target[0] += 9.0,
                    OpParams::RotaryGuided { axial_window, .. } => *axial_window = Some([2.0, 5.0]),
                    OpParams::SinkerBurn(b) | OpParams::SinkerSideBurn(SinkerSideBurnOp { burn: b, .. }) => (b.x, b.y) = (b.x + 9.0, b.y - 9.0),
                    other => panic!("{other:?}"),
                }
                take_places(&mut moved, &p);
                assert_eq!(moved, p, "{kind:?}");
            }
            // Its geometry is picked features, and it stores no place.
            (Ok(()), false, true) if moved == p => {}
            (carried, ..) => unnamed.push(format!("{kind:?}: {carried:?}, moved {}", moved != p)),
        }
    }
    assert!(unnamed.is_empty(), "name these kinds: {unnamed:#?}");
}

/// A lost place takes no other setting of its record along.
#[test]
fn a_lost_wire_pair_or_tab_leaves_the_numbers_beside_it() {
    let (world, mut h, op) = job();
    let mut stored = seed_params(OpType::WireContour.ordinal());
    let OpParams::WireContour(w) = &mut stored else { panic!("a wire cut") };
    (w.tabs, w.four_axis) = (Some(WireTabs::default()), Some(WireFourAxis::default()));
    let op = Operation { params: stored.clone(), ..op };
    let places = PagePlaces::of(&world, &op);
    let (mut mine, mut base) = (stored.clone(), stored.clone());
    let OpParams::WireContour(w) = &mut mine else { panic!("a wire cut") };
    let (tabs, four) = (w.tabs.as_mut().unwrap(), w.four_axis.as_mut().unwrap());
    (tabs.width, tabs.cutoff_condition, tabs.at) = (Some(4.5), "cut-off 7".into(), vec![[3.0, 4.0]]);
    (four.tolerance, four.sync) = (0.02, vec![WireSyncPair { upper: Some([1.0, 2.0]), lower: Some([1.0, 2.0]) }]);
    h.execute(&world, MoveModel::new(&world, "a", shift(10.0)).expect("move"));
    assert!(places.follow(&world, &op, &mut base, &mut mine).any());
    let OpParams::WireContour(w) = &mine else { panic!("a wire cut") };
    let (tabs, four) = (w.tabs.as_ref().unwrap(), w.four_axis.as_ref().unwrap());
    assert_eq!((tabs.width, tabs.cutoff_condition.as_str(), tabs.at.len()), (Some(4.5), "cut-off 7", 0));
    assert_eq!((four.tolerance, four.sync.len()), (0.02, 0));

    let page_tabs = JetTabsOp { count: 3, width: 1.5, at: vec![[6.0, 15.0]], start_offset: 2.0, ..Default::default() };
    for kind in [OpType::PlasmaProfile, OpType::LaserProfile, OpType::WaterjetProfile] {
        let (mut p, now) = (seed_params(kind.ordinal()), seed_params(kind.ordinal()));
        let tabs = |p: &mut OpParams| match p {
            OpParams::PlasmaProfile(o) => std::mem::take(&mut o.tabs),
            OpParams::LaserProfile(o) => std::mem::take(&mut o.tabs),
            OpParams::WaterjetProfile(o) => std::mem::take(&mut o.tabs),
            other => panic!("{other:?}"),
        };
        match &mut p {
            OpParams::PlasmaProfile(o) => o.tabs = Some(page_tabs.clone()),
            OpParams::LaserProfile(o) => o.tabs = Some(page_tabs.clone()),
            OpParams::WaterjetProfile(o) => o.tabs = Some(page_tabs.clone()),
            other => panic!("{other:?}"),
        }
        take_places(&mut p, &now);
        assert_eq!(tabs(&mut p), Some(JetTabsOp { at: Vec::new(), ..page_tabs.clone() }), "{kind:?}");
    }
}

#[test]
fn a_page_takes_the_stored_hole_list_of_each_kind_that_has_one() {
    let hole = Hole { xy: Point2::new(3.0, 4.0), radius: 3.0, entry_z: 0.0, floor_z: -8.0, through: true, stepped: false };
    let radial = CrossHole { origin: Point3::new(1.0, 3.0, 4.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 3.0, entry_d: 0.0, floor_d: -8.0, through: false };
    for kind in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let with = |x: f64| {
            let mut p = seed_params(kind.ordinal());
            match &mut p {
                OpParams::Drill { holes, cross, .. } => {
                    *holes = vec![Hole { xy: Point2::new(x, 4.0), ..hole }];
                    *cross = vec![CrossHole { origin: Point3::new(x, 3.0, 4.0), ..radial }];
                }
                OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => *holes = vec![Hole { xy: Point2::new(x, 4.0), ..hole }],
                other => panic!("{other:?}"),
            }
            p
        };
        let (mut page, stored) = (with(3.0), with(9.0));
        take_places(&mut page, &stored);
        assert_eq!(page, stored, "{kind:?}");
    }
}

fn shift(x: f64) -> Location {
    Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() }
}

/// Two bodies and a setup, and a slot from X0 to X10 on the body "a".
fn job() -> (World, History, Operation) {
    let world = crate::world::new_world();
    let mut h = History::default();
    for name in ["a", "b"] {
        h.execute(&world, ImportModel::from_mesh(name, cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let op = Operation {
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Entity("a".into()),
        params: slot(0.0, 10.0),
        stamp: None,
        setup: Some("Setup1".into()),
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    (world, h, op)
}

fn slot(from: f64, to: f64) -> OpParams {
    let mut p = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, .. } = &mut p else { panic!("a slot") };
    (*a, *b) = (Point2::new(from, 0.0), Point2::new(to, 0.0));
    p
}

/// The page over `read` has the end of the slot at X15. What it has when the
/// stored operation is `now`, and whether that end was lost.
fn page(world: &World, places: &PagePlaces, read: &Operation, now: &Operation) -> (bool, OpParams) {
    let (mut base, mut params) = (read.params.clone(), slot(0.0, 15.0));
    let lost = places.follow(world, now, &mut base, &mut params).any();
    assert_eq!((base.tilt(), &base), (now.params.tilt(), &now.params), "the read side is the stored operation");
    (lost, params)
}

#[test]
fn a_page_follows_its_own_body_and_no_other_one() {
    let (world, mut h, read) = job();
    let places = PagePlaces::of(&world, &read);
    assert_eq!(page(&world, &places, &read, &read), (false, slot(0.0, 15.0)), "nothing moved");
    h.execute(&world, MoveModel::new(&world, "b", shift(50.0)).expect("move"));
    assert!(!places.moved(&world, &read, &read.params), "the other body");
    h.execute(&world, MoveModel::new(&world, "a", shift(30.0)).expect("move"));
    let now = Operation { params: slot(30.0, 40.0), ..read.clone() };
    assert_eq!(page(&world, &places, &read, &now), (false, slot(30.0, 45.0)));
    // The command left the stored slot where it was: both ends are the page's.
    assert_eq!(page(&world, &places, &read, &read), (false, slot(30.0, 45.0)));
}

#[test]
fn a_stock_that_is_made_from_another_body_takes_no_pending_place_along() {
    let (world, mut h, read) = job();
    let read = Operation { src: SrcRef::Stock, ..read };
    let made = |h: &mut History, name: &str| h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: name.into() }, Location::default()).expect("stock"));
    made(&mut h, "a");
    let places = PagePlaces::of(&world, &read);
    h.execute(&world, MoveModel::new(&world, "b", shift(50.0)).expect("move"));
    made(&mut h, "b");
    assert_eq!(page(&world, &places, &read, &read), (true, read.params.clone()));
}

/// The stored end is a hair beside the carried one: it is no edit of the user, so
/// the read side keeps the numbers that the page has.
#[test]
fn a_hair_between_two_carries_is_no_edit() {
    let (world, mut h, read) = job();
    let places = PagePlaces::of(&world, &read);
    h.execute(&world, MoveModel::new(&world, "a", shift(30.0)).expect("move"));
    for (hair, want) in [(1e-9, slot(30.0, 40.0)), (1e-3, slot(30.001, 40.0))] {
        let now = Operation { params: slot(30.0 + hair, 40.0), ..read.clone() };
        let (mut base, mut mine) = (read.params.clone(), slot(0.0, 15.0));
        assert!(!places.follow(&world, &now, &mut base, &mut mine).any());
        assert_eq!((base, mine), (want, slot(30.0, 45.0)), "{hair}");
    }
}

/// Another plane of the stored operation, also when the part stands still.
#[test]
fn a_page_takes_its_places_back_when_the_stored_plane_changes() {
    let (world, _, read) = job();
    let places = PagePlaces::of(&world, &read);
    let mut now = read.clone();
    *now.params.tilt_slot().expect("a slot takes one") = Some(Tilt { a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3], basis_version: 1 });
    assert!(places.moved(&world, &now, &read.params));
    assert_eq!(page(&world, &places, &read, &now), (true, now.params.clone()));
}

/// The part goes 30 mm on and its setup 30 mm back: upright places stay, and a
/// tilted plane, which is a place of the document, goes with the part.
#[test]
fn a_page_in_a_tilted_plane_goes_with_the_part_alone() {
    let (world, mut h, read) = job();
    let at = |x: f64, to: f64| {
        let mut p = slot(0.0, to);
        *p.tilt_slot().expect("a slot takes one") = Some(Tilt { a_deg: 45.0, b_deg: 0.0, origin: [x, 0.0, 0.0], basis_version: 1 });
        p
    };
    let read = Operation { params: at(0.0, 10.0), ..read };
    let places = PagePlaces::of(&world, &read);
    h.execute(&world, MoveModel::new(&world, "a", shift(30.0)).expect("move"));
    h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(shift(-30.0))).expect("align"));
    let now = Operation { params: at(30.0, 10.0), ..read.clone() };
    assert!(places.moved(&world, &now, &now.params));
    let (mut base, mut mine) = (read.params.clone(), at(0.0, 15.0));
    let lost = places.follow(&world, &now, &mut base, &mut mine).any();
    assert_eq!((lost, base, mine), (false, now.params, at(30.0, 15.0)));
}

/// A pipe along X from X0 to X10, with a hole of 4 mm at Y8 Z-6.
fn radial_wall() -> Mesh {
    let point = |i: i32, x| {
        let angle = -std::f64::consts::TAU * f64::from(i % 48) / 48.0;
        Point3::new(x, 8.0 + 2.0 * angle.cos(), -6.0 + 2.0 * angle.sin())
    };
    Mesh::from_facets((0..48).flat_map(|i| {
        let (a, b, c, d) = (point(i, 0.0), point(i + 1, 0.0), point(i + 1, 10.0), point(i, 10.0));
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    }).collect())
}

#[test]
fn a_pending_radial_hole_follows_its_part() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("pipe", radial_wall()));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let (_, _, op) = job();
    let src = SrcRef::Entity("pipe".into());
    let found = crate::operation::cross_holes_of(&world, Some("Setup1"), &src).expect("radial holes");
    assert_eq!(found.len(), 1, "{found:?}");
    let mut stored = seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { holes, cross, .. } = &mut stored else { panic!("a drill") };
    holes.clear();
    cross.clone_from(&found);
    let op = Operation { src, params: stored, ..op };
    let places = PagePlaces::of(&world, &op);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    let (mut base, mut mine) = (op.params.clone(), op.params.clone());
    let OpParams::Drill { cross, .. } = &mut mine else { panic!("a drill") };
    cross[0].floor_d += 3.0;
    assert!(!places.follow(&world, &op, &mut base, &mut mine).any(), "it follows");
    let OpParams::Drill { cross, .. } = mine else { panic!("a drill") };
    let a = crate::setup_align::stored(&world, "Setup1").expect("turned");
    let want = crate::geometry::transform_point(found[0].origin, a.pos, a.rot);
    let (at, dir, was) = (cross[0].origin, cross[0].dir, found[0].dir);
    assert!((at.x - want.x).hypot(at.y - want.y).hypot(at.z - want.z) < 1e-9, "{at:?} {want:?}");
    assert!((dir.x + was.y).hypot(dir.y - was.x) < 1e-9, "{dir:?} {was:?}");
    assert!((cross[0].floor_d - found[0].floor_d - 3.0).abs() < 1e-12, "the typed depth stays");
}

/// A new version of the part has the pose of the old one. Its shape can be
/// turned inside the mesh, so a pending place is not kept.
#[test]
fn a_new_shape_of_the_part_takes_no_pending_place_along() {
    let (world, _, read) = job();
    let places = PagePlaces::of(&world, &read);
    let set = |name: &str, x: f64| {
        let e = crate::model::find_by_name(&world, name).expect("a body");
        crate::model::set_facets(&world, &e, cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(x, 20.0, 20.0)).facets);
    };
    set("b", 24.0);
    assert!(!places.moved(&world, &read, &read.params), "another body");
    set("a", 24.0);
    assert_eq!(page(&world, &places, &read, &read), (true, read.params.clone()));
}

/// The outline of a drawing ends where it starts, and each of its sides counts:
/// the one that closes it too. A point on a side lies on it, and another outline
/// 5 mm beside that side is not the nearest one. The body lies inside, so no
/// edge of it is on the drawing.
#[test]
fn each_side_of_an_outline_counts() {
    use crate::commands::ImportDxf;
    let square = |x: i32, y: i32, r: i32| {
        let at = [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(a, b)| format!("10\n{}\n20\n{}\n", x + a, y + b)).concat();
        format!("0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n{at}")
    };
    for (x, y) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        let (world, mut h, op) = job();
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 120.0, dz: 20.0 }, Location::default()).expect("stock"));
        for (name, r) in [("P", 4), ("N", 3)] {
            let far = 30 + 5 + r;
            let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}{}0\nENDSEC\n0\nEOF\n", square(0, 0, 30), square(x * far, y * far, r));
            h.execute(&world, ImportDxf::from_bytes(&world, Some("Setup1"), &format!("{name}.dxf"), dxf.as_bytes(), &Default::default()).expect("a drawing"));
        }
        let ends = |off: f64| {
            let mut p = slot(0.0, 0.0);
            let OpParams::Slot { a, b, .. } = &mut p else { panic!("a slot") };
            let at = Point2::new(f64::from(x) * 30.0, f64::from(y) * 30.0);
            (*a, *b) = (at, Point2::new(at.x + off * f64::from(y), at.y + off * f64::from(x)));
            p
        };
        let op = Operation { src: SrcRef::Entity("P".into()), params: ends(0.0), ..op };
        let places = PagePlaces::of(&world, &op);
        let (_, other) = crate::sketch::find(&world, "N").expect("N");
        let (e, sketch) = crate::sketch::find(&world, "P").expect("P");
        e.entity_view(&world).set(crate::schema::Sketch { data: other.data, ..sketch });
        let (mut base, mut mine) = (op.params.clone(), ends(1.0));
        assert!(places.moved(&world, &op, &base));
        assert!(!places.follow(&world, &op, &mut base, &mut mine).any(), "side {x} {y}");
        assert_eq!(mine, ends(1.0), "side {x} {y}");
    }
}

/// Only the body with the fixture tag stands in the stock, and "b" is far from
/// it. An alignment does not turn the tagged one, and its own move takes the page
/// along.
#[test]
fn a_tagged_body_in_the_stock_takes_its_places_along() {
    let (world, mut h, op) = job();
    let op = Operation { src: SrcRef::Stock, ..op };
    h.execute(&world, MoveModel::new(&world, "b", shift(500.0)).expect("move"));
    h.execute(&world, crate::commands::TagFixture::new(&world, "a", None).expect("tag"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 20.0 }, Location::default()).expect("stock"));
    let places = PagePlaces::of(&world, &op);
    assert!(matches!(&places.part, super::Part::Unknown(names) if names.contains(&"a".to_owned())), "{places:?}");
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn"));
    assert_eq!(page(&world, &places, &op, &op), (false, slot(0.0, 15.0)), "the setup");
    let e = crate::model::find_by_name(&world, "a").expect("a");
    e.entity_view(&world).set(shift(30.0));
    assert_eq!(page(&world, &places, &op, &op), (false, slot(30.0, 45.0)), "the body");
}

#[test]
fn a_stock_without_a_body_turns_with_its_setup() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 20.0 }, Location::default()).expect("stock"));
    let (_, _, op) = job();
    let op = Operation { src: SrcRef::Stock, ..op };
    let places = PagePlaces::of(&world, &op);
    h.execute(&world, AlignPartToSetup::new(&world, "Setup1", Some(shift(30.0))).expect("align"));
    assert_eq!(page(&world, &places, &op, &op), (false, slot(30.0, 45.0)));
}
