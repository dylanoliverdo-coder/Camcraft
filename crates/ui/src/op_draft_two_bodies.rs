//! A Source on more than one body, or on more than one drawing, under a page with
//! places that are not applied: each place goes with the body on which it lies.
//! Gate map: covers ui::op_draft, app::commands::turn_places.
//! Provenance: our own page law. Two blocks of 60 x 30 mm and a tool of 6 mm, so
//! a start at X30 Y5 of a block goes down at X33 Y5 of it.

use camcraft_app::commands::turn_places::Lost;
use camcraft_app::commands::{ImportDxf, ImportModel, MoveModel, MoveSketch, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, cube, feature};
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, OpType, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, operation, posting};

use super::new_source::{frames, job, note, places, plate, post};
use super::turn_doors::{agent, milled, plunges};
use super::{live, open};
use crate::state::{CommandKind, State};

pub(super) type XY = (f64, f64);

/// The edges at the top of each body, or all of them where `top` is false.
pub(super) fn edges(st: &State, names: &[&str], top: bool) -> SrcRef {
    SrcRef::Selection(names.iter().flat_map(|name| {
        let f = model::features_of(&st.world, &model::find_by_name(&st.world, name).unwrap()).unwrap();
        feature::chains(&f).into_iter()
            .filter(|c| !top || feature::chain_points(&f, c).iter().all(|p| (p[2] - 2.0).abs() < 1e-9))
            .map(|c| GeoSel { entity: (*name).into(), feature: FeatureSel::Chain(c.id) }).collect::<Vec<_>>()
    }).collect())
}

/// Quarter turns about the origin of the block, and then where it lies.
pub(super) fn lay((x, y): XY, quarters: i32) -> Location {
    let half = f64::from(quarters) * std::f64::consts::FRAC_PI_4;
    Location { pos: Point3::new(x, y, 0.0), rot: [0.0, 0.0, half.sin(), half.cos()] }
}

pub(super) fn go(st: &mut State, name: &str, to: Location) {
    st.execute_edit(MoveModel::new(&st.world, name, to).unwrap());
    st.drain_actions();
}

pub(super) fn queued(st: &mut State, command: CommandKind) {
    st.pending.push_back(command);
    st.drain_actions();
}

/// "Plate" at X0 Y0 and "B" at X0 Y80, in one stock.
pub(super) fn two(kind: OpType) -> State {
    let mut st = milled(kind);
    st.execute_edit(ImportModel::from_mesh("B", Mesh::from_facets(cube(Point3::new(-30.0, -15.0, -5.0), Point3::new(30.0, 15.0, 2.0)).facets.to_vec())));
    go(&mut st, "B", lay((0.0, 80.0), 0));
    let stock = StockShape::Box { dx: 240.0, dy: 300.0, dz: 10.0 };
    st.execute_edit(SetStock::new(&st.world, stock, Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() }).unwrap());
    open(&mut st, "Cut");
    let src = if kind == OpType::Slot { SrcRef::Stock } else { edges(&st, &["Plate", "B"], true) };
    st.op_ui.set_src(&src);
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    assert_eq!(live(&st, "Cut").src, src, "{}", *st.status);
    st
}

pub(super) fn pick(st: &mut State, start: &[XY], exit: &[XY]) {
    let at = |all: &[XY]| all.iter().map(|(x, y)| PathPick::xy(Point2::new(*x, *y))).collect();
    let picks = st.op_ui.params.path_picks_mut().unwrap();
    (picks.start, picks.exit) = (at(start), at(exit));
    st.drain_actions();
}

/// Apply, Generate and Post: where the tool goes down, or why nothing is posted.
pub(super) fn posted(st: &mut State) -> Result<Vec<XY>, String> {
    st.apply_operation_params("Cut");
    frames(st, 1);
    st.generate_operation("Cut");
    st.settle();
    posting::post_setup_unwritten(&st.world).map(|p| plunges(&p.program)).map_err(|e| e.to_string())
}

pub(super) fn at(all: &Result<Vec<XY>, String>, (x, y): XY) -> bool {
    all.as_ref().is_ok_and(|all| all.iter().any(|p| (p.0 - x).hypot(p.1 - y) < 0.002))
}

/// A half turn of the first block by each door, and a move of 4 mm, with the start
/// on the first block or on the other one.
#[test]
fn a_start_goes_with_the_body_on_which_it_lies() {
    for door in ["move", "undo", "redo", "agent", "4 mm", "setup"] {
        for on_b in [false, true] {
            let mut st = two(OpType::Contour);
            let (home, half) = (lay((0.0, 0.0), 0), lay((0.0, 0.0), 2));
            if door == "undo" || door == "redo" {
                go(&mut st, "Plate", half);
            }
            if door == "redo" {
                st.run(CommandKind::Undo);
            }
            frames(&mut st, 1);
            // The block is turned when the user picks, where an Undo turns it back.
            let base = if on_b { 80.0 } else { 0.0 };
            pick(&mut st, &[(30.0, base + 5.0)], &[]);
            match door {
                "move" => go(&mut st, "Plate", half),
                "undo" => st.run(CommandKind::Undo),
                "redo" => st.run(CommandKind::Redo),
                "agent" => agent(&mut st, "move_model", serde_json::json!({ "name": "Plate", "position": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 1.0, 0.0] })),
                "4 mm" => go(&mut st, "Plate", lay((4.0, 0.0), 0)),
                _ => agent(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] })),
            }
            frames(&mut st, 1);
            assert!(home != half && !st.status.contains("could not follow"), "{door} {on_b}: {}", *st.status);
            let nc = posted(&mut st);
            let start = st.op_ui.params.path_picks().start[0].xy;
            match (door, on_b) {
                // The setup turns both blocks about one point.
                ("setup", _) => assert!(start.x < 0.0 && at(&nc, (start.x - 3.0, start.y)), "{door} {on_b}: {start:?} {nc:?}"),
                (_, true) => assert!(at(&nc, (33.0, 85.0)), "{door}: {nc:?}"),
                ("4 mm", _) => assert!(at(&nc, (37.0, 5.0)), "{door}: {nc:?}"),
                _ => assert!(at(&nc, (-33.0, -5.0)), "{door}: {nc:?}"),
            }
            assert!(note(&st).is_empty(), "{door} {on_b}: {:?}", note(&st));
        }
    }
}

/// The start is on the one block and the exit on the other. A turn of the setup
/// takes both along; when one block moves alone, both are lost, each by its name.
#[test]
fn places_on_two_bodies_that_go_apart_are_lost() {
    for apart in [false, true] {
        let mut st = two(OpType::Contour);
        pick(&mut st, &[(30.0, 5.0)], &[(30.0, 85.0)]);
        if apart {
            go(&mut st, "Plate", lay((4.0, 0.0), 0));
        } else {
            agent(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
        }
        frames(&mut st, 1);
        assert_eq!(st.status.contains("could not follow"), apart, "{}", *st.status);
        assert_eq!(st.op_ui.params.path_picks().start.is_empty(), apart);
        let nc = posted(&mut st);
        if apart {
            assert!(nc.is_err() && note(&st) == [Lost::NOTES[2], Lost::NOTES[1]], "{nc:?} {:?}", note(&st));
        } else {
            assert!(note(&st).is_empty(), "{:?}", note(&st));
        }
    }
}

/// The Source is the stock with both blocks in it. A slot in one block goes with
/// it. A slot from one block to the other, and one where the blocks lie on each
/// other, is lost.
#[test]
fn a_slot_in_a_stock_with_two_bodies() {
    let slot = |st: &State| places(&st.op_ui.params);
    for (ends, b_on_top, want) in [
        ([(5.0, 0.0), (20.0, 0.0)], false, Some([(9.0, 0.0), (24.0, 0.0)])),
        ([(5.0, 80.0), (20.0, 80.0)], false, Some([(5.0, 80.0), (20.0, 80.0)])),
        ([(5.0, 0.0), (5.0, 80.0)], false, None),
        ([(5.0, 0.0), (20.0, 0.0)], true, None),
    ] {
        let mut st = two(OpType::Slot);
        if b_on_top {
            go(&mut st, "B", lay((0.0, 0.0), 1));
        }
        frames(&mut st, 1);
        let stored = places(&live(&st, "Cut").params);
        let OpParams::Slot { a, b, .. } = &mut st.op_ui.params else { panic!("a slot") };
        (*a, *b) = (Point2::new(ends[0].0, ends[0].1), Point2::new(ends[1].0, ends[1].1));
        go(&mut st, "Plate", lay((4.0, 0.0), 0));
        frames(&mut st, 1);
        assert_eq!(st.status.contains("could not follow"), want.is_none(), "{ends:?}: {}", *st.status);
        assert_eq!(slot(&st), want.map_or(stored, |w| w.to_vec()), "{ends:?}");
        if want.is_none() {
            assert!(posted(&mut st).is_err() && note(&st).iter().any(|n| n == Lost::NOTES[4]), "{:?}", note(&st));
        }
    }
}

/// The holes of two plates in one list: a list on one plate goes with it, and a
/// list on both is lost when one of them moves.
#[test]
fn a_hole_list_over_two_plates() {
    let all = [(-15.0, -3.0), (15.0, 3.0)];
    for (keep, want) in [(vec![1], Some((19.0, 3.0))), (vec![3], Some((15.0, 43.0))), (vec![1, 3], None)] {
        let mut st = job(OpType::Drill, plate(all, (0.0, 40.0)));
        let src = edges(&st, &["A", "B"], false);
        let mut params = live(&st, "Cut").params;
        let OpParams::Drill { holes, .. } = &mut params else { panic!("a drill") };
        holes.extend(operation::holes_of(&st.world, Some("Setup1"), &SrcRef::Entity("B".into())).unwrap());
        holes.sort_by(|a, b| (a.xy.y > 20.0, a.xy.x).partial_cmp(&(b.xy.y > 20.0, b.xy.x)).unwrap());
        st.op_ui.set_src(&src);
        st.op_ui.params = params;
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        assert_eq!((live(&st, "Cut").src, places(&live(&st, "Cut").params).len()), (src, 4), "{}", *st.status);
        let OpParams::Drill { holes, .. } = &mut st.op_ui.params else { panic!("a drill") };
        *holes = keep.iter().map(|i| holes[*i]).collect();
        st.drain_actions();
        // A stored list over two plates holds the command back, so the pose moves.
        let e = model::find_by_name(&st.world, "A").unwrap();
        e.entity_view(&st.world).set(lay((4.0, 0.0), 0));
        st.doc_version += 1;
        frames(&mut st, 1);
        assert_eq!(st.status.contains("could not follow"), want.is_none(), "{keep:?}: {}", *st.status);
        st.apply_operation_params("Cut");
        frames(&mut st, 1);
        match want {
            Some(xy) => assert_eq!(places(&live(&st, "Cut").params), [xy], "{keep:?}"),
            None => assert!(note(&st).iter().any(|n| n == Lost::NOTES[0]) && post(&mut st).starts_with("STOP"), "{:?}", note(&st)),
        }
    }
}

/// B is a long block that lies at 45 degrees. The box round it covers the start,
/// and its outlines are 36 mm away. The start is on the path of the cutter.
#[test]
fn a_body_with_a_box_over_the_start_does_not_take_it() {
    let mut st = two(OpType::Contour);
    slanted(&mut st);
    pick(&mut st, &[(33.0, 5.0)], &[]);
    let eighth = std::f64::consts::FRAC_PI_8;
    go(&mut st, "B", Location { pos: Point3::new(60.0, -36.0, 0.0), rot: [0.0, 0.0, eighth.sin(), eighth.cos()] });
    frames(&mut st, 1);
    let nc = posted(&mut st);
    assert!(at(&nc, (33.0, 5.0)) && note(&st).is_empty(), "{nc:?} {:?}", note(&st));
}

/// The block "B" of 140 x 28 mm at X60 Y-40, turned by 45 degrees, in place of the
/// other one.
fn slanted(st: &mut State) {
    let long = Mesh::from_facets(cube(Point3::new(-70.0, -14.0, -5.0), Point3::new(70.0, 14.0, 2.0)).facets.to_vec());
    st.execute_edit(camcraft_app::commands::UpdateModel::new(&st.world, "B", long).unwrap());
    let eighth = std::f64::consts::FRAC_PI_8;
    go(st, "B", Location { pos: Point3::new(60.0, -40.0, 0.0), rot: [0.0, 0.0, eighth.sin(), eighth.cos()] });
    frames(st, 1);
    let src = edges(st, &["Plate", "B"], true);
    st.op_ui.set_src(&src);
    st.apply_operation_params("Cut");
    frames(st, 1);
    let e = model::find_by_name(&st.world, "Cut").unwrap();
    let mut meta = model::operation_meta_of(&st.world, &e);
    meta.needs_review.clear();
    e.entity_view(&st.world).set(meta);
}

/// The start is on the second one of two drawings.
#[test]
fn a_start_goes_with_its_own_drawing() {
    let mut st = two(OpType::Contour);
    for (name, y) in [("P", 0), ("Q", 80)] {
        let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n-30\n20\n{}\n10\n30\n20\n{}\n10\n30\n20\n{}\n10\n-30\n20\n{}\n0\nENDSEC\n0\nEOF\n", y - 15, y - 15, y + 15, y + 15);
        st.execute_edit(ImportDxf::from_bytes(&st.world, Some("Setup1"), &format!("{name}.dxf"), dxf.as_bytes(), &Default::default()).unwrap());
    }
    let chain = |st: &State, name: &str| GeoSel { entity: name.into(), feature: FeatureSel::SketchChain(camcraft_app::sketch::find(&st.world, name).unwrap().1.data.chains().closed[0].id) };
    let src = SrcRef::Selection(vec![chain(&st, "P"), chain(&st, "Q")]);
    st.op_ui.set_src(&src);
    st.apply_operation_params("Cut");
    frames(&mut st, 1);
    assert_eq!(live(&st, "Cut").src, src, "{}", *st.status);
    pick(&mut st, &[(30.0, 85.0)], &[]);
    for (name, x, want) in [("P", 20.0, 30.0), ("Q", 4.0, 34.0)] {
        st.execute_edit(MoveSketch::new(&st.world, name, x, 0.0, 0.0).unwrap());
        st.drain_actions();
        frames(&mut st, 1);
        let start = st.op_ui.params.path_picks().start.iter().map(|p| (p.xy.x.round(), p.xy.y.round())).collect::<Vec<_>>();
        assert_eq!(start, [(want, 85.0)], "{name}: {}", *st.status);
    }
}

/// Random moves and quarter turns of the two blocks, one by one, with undo and
/// redo, under a start on one of them. The place is worked out by hand.
#[test]
fn chains_of_two_bodies_in_one_source() {
    let spin = |(x, y): XY, q: i32| (0..q).fold((x, y), |(x, y), _| (-y, x));
    let (mut moved, mut programs) = ([0; 2], 0);
    for seed in 1..40_u32 {
        let mut x = seed.wrapping_mul(0x9e37_79b9);
        let mut roll = |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        let mut st = two(OpType::Contour);
        // In each third chain the box round B covers the start on the first block.
        let slant = seed % 3 == 0;
        let home = if slant { (60.0, -40.0) } else { (0.0, 80.0) };
        if slant {
            slanted(&mut st);
        }
        st.history.clear();
        let owner = if slant { 0 } else { roll(2) as usize };
        let mut lays = [((0.0, 0.0), 0), (home, 0)];
        // On the path of the cutter, 3 mm beside the block.
        pick(&mut st, &[(33.0, [5.0, 85.0][owner])], &[]);
        let (mut done, mut undone, mut said) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..8 {
            let before = lays;
            match roll(5) {
                0..=2 => {
                    let n = roll(2) as usize;
                    let base = [(0.0, 0.0), home][n];
                    let xy = (base.0 + f64::from(roll(9)) - 4.0, base.1 + f64::from(roll(9)) - 4.0);
                    let turned = slant && n == 1;
                    lays[n] = (xy, if turned { 0 } else { roll(4) as i32 });
                    if lays == before {
                        continue;
                    }
                    let mut to = lay(xy, lays[n].1);
                    if turned {
                        to.rot = [0.0, 0.0, std::f64::consts::FRAC_PI_8.sin(), std::f64::consts::FRAC_PI_8.cos()];
                    }
                    go(&mut st, ["Plate", "B"][n], to);
                    done.push(before);
                    undone.clear();
                }
                3 if !done.is_empty() => {
                    queued(&mut st, CommandKind::Undo);
                    undone.push(lays);
                    lays = done.pop().unwrap();
                }
                4 if !undone.is_empty() => {
                    queued(&mut st, CommandKind::Redo);
                    done.push(lays);
                    lays = undone.pop().unwrap();
                }
                _ => continue,
            }
            said.push(lays);
            moved[usize::from(lays[owner] == before[owner])] += 1;
            let n = roll(2) as usize;
            frames(&mut st, n);
            let place = |p: XY| {
                let ((x, y), q) = lays[owner];
                let p = spin(p, q);
                (p.0 + x, p.1 + y)
            };
            let (want, start) = (place((33.0, 5.0)), st.op_ui.params.path_picks().start);
            assert!(start.len() == 1 && (start[0].xy.x - want.0).hypot(start[0].xy.y - want.1) < 1e-6, "seed {seed} {said:?}: {want:?} {start:?} {}", *st.status);
        }
        if seed % 4 == 0 {
            let nc = posted(&mut st);
            let ((x, y), q) = lays[owner];
            let down = spin((33.0, 5.0), q);
            assert!(at(&nc, (down.0 + x, down.1 + y)), "seed {seed} {said:?}: {nc:?}");
            programs += 1;
        }
    }
    assert!(moved[0] > 20 && moved[1] > 20 && programs > 5, "{moved:?} {programs}");
}
