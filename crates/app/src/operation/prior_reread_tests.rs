//! Tests of `prior_reread` (#6260): a dive, feed plunge and undercut into a ridge narrower than one cell stay convicted; our own fixtures.

use super::*;
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{simulate, simulate_sure, Dexel, SimOp};
use crate::tools::ToolKind;

fn mv(kind: MoveKind, from: (f64, f64, f64), to: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(from.0, from.1, from.2),
        to: Point3::new(to.0, to.1, to.2),
        feed: (kind != MoveKind::Rapid).then_some(500.0),
        arc: None,
        axis: None,
    }
}

/// The block -3..3 (top Z 10, cell 0.375) faced to Z 5 by a 3 mm flat
/// end along x = -3.18 and x = 3.18 (#6224's fixture): the ridge
/// x = -0.18..0.18 stands 5 mm tall between the cell centres at
/// x = -0.1875 and 0.1875. The centre grid reads it as cut; the sure
/// grid keeps it. Both grids sit in one prior cell, as generate holds them.
fn ridge() -> PriorCell {
    let block = match Dexel::block(-3.0, -3.0, 3.0, 3.0, 10.0, 0.375) {
        Ok(d) => d,
        Err(e) => panic!("block: {e:?}"),
    };
    let moves = [
        mv(MoveKind::Feed, (-3.18, -10.0, 5.0), (-3.18, 10.0, 5.0)),
        mv(MoveKind::Feed, (3.18, -10.0, 5.0), (3.18, 10.0, 5.0)),
    ];
    let op = SimOp { moves: &moves, radius: 3.0, ball: false, cone: None, corner: None };
    let (mut centre, mut kept) = (block.clone(), block);
    if let Err(e) = simulate(&mut centre, &[op]).and_then(|()| simulate_sure(&mut kept, &[op])) {
        panic!("simulate: {e:?}");
    }
    let ridge_top = |d: &Dexel| d.col(crate::geo2d::Point2::new(0.1, 0.0)).map(|k| d.top_at(k));
    assert_eq!(ridge_top(&centre), Some(5.0), "the centre grid hides the ridge");
    assert_eq!(ridge_top(&kept), Some(10.0), "the sure grid keeps the ridge");
    PriorCell::of_grids(Some(centre), Some(kept))
}

/// A vertical descent at `x` on y = 0 from Z 15 to Z 6, after a rapid
/// over the block: move 1 is a rapid dive, or a feed plunge.
fn descent(x: f64, kind: MoveKind) -> Toolpath {
    Toolpath::new(vec![mv(MoveKind::Rapid, (-10.0, 0.0, 15.0), (x, 0.0, 15.0)), mv(kind, (x, 0.0, 15.0), (x, 0.0, 6.0))])
}

#[test]
fn a_dive_into_a_sub_cell_ridge_is_not_acquitted() {
    let dive = vec![Warning::RapidInStock { at: 1 }];
    let mut w = dive.clone();
    acquit_dives(&descent(0.0, MoveKind::Rapid), &mut ridge(), 1.0, &mut w);
    assert_eq!(w, dive, "the dive ends 4 mm inside the ridge");
    // The control: the same dive beside the ridge, over the faced floor.
    let mut w = dive;
    acquit_dives(&descent(-2.0, MoveKind::Rapid), &mut ridge(), 1.0, &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn a_feed_plunge_into_a_sub_cell_ridge_is_not_acquitted() {
    let plunge = vec![Warning::PlungeTooDeep { at: 1, mm: 9.0, limit_mm: 2.0 }];
    let mut w = plunge.clone();
    acquit_dives(&descent(0.0, MoveKind::Plunge), &mut ridge(), 1.0, &mut w);
    assert_eq!(w, plunge, "the plunge bites 4 mm into the ridge, over its 2 mm limit");
    let mut w = plunge;
    acquit_dives(&descent(-2.0, MoveKind::Plunge), &mut ridge(), 1.0, &mut w);
    assert!(w.is_empty(), "{w:?}");
}

#[test]
fn an_undercut_plunge_into_a_sub_cell_ridge_is_not_acquitted() {
    // A 4 mm T-slot head, 2 mm high, on a 2 mm neck.
    let tool = crate::undercut::cutter(ToolKind::TSlot, 4.0, 2.0, 2.0, 20.0, 0.0);
    let geom = tool.geom();
    let lift = vec![Warning::UndercutLift { at: 1 }];
    let mut w = lift.clone();
    acquit_undercut(&descent(0.0, MoveKind::Plunge), &geom, Cutter::of(&tool), &mut ridge(), &mut w);
    assert!(w.contains(&Warning::UndercutLift { at: 1 }), "the head plunges into the ridge: {w:?}");
    // The control: the head's rim at x -2.6 +- 2 stays 0.6 mm clear of
    // the ridge, over the faced floor.
    let mut w = lift;
    acquit_undercut(&descent(-2.6, MoveKind::Plunge), &geom, Cutter::of(&tool), &mut ridge(), &mut w);
    assert!(w.is_empty(), "{w:?}");
}

mod indexed {
    use super::*;
    use flecs_ecs::prelude::World;

    use crate::commands::{
        AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
        SetStock,
    };
    use crate::geometry::cube;
    use crate::operation::{Height, OpParams, SrcRef};
    use crate::schema::Location;
    use crate::setup_align::AlignPreset;
    use crate::stock::StockShape;
    use crate::tools::catalog;
    use crate::world::new_world;

    const TOOL: &str = "EM-0400-2FL";

    fn face(cut_z: f64) -> OpParams {
        OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            tilt: None,
            blend_turns: false, blend_radius: None,
            stepover: 3.0,
            clearance_z: Height::fixed(30.0),
            cut_z: Height::fixed(cut_z),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        }
    }

    /// A part `2*hx` x `2*hy` x [0, 16] in a stock of the same footprint
    /// from Z `z0` up `dz`, Setup1 materialized, and Face1 faced to `cut1`.
    fn document(hx: f64, hy: f64, z0: f64, dz: f64, cut1: f64) -> (World, History) {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-hx, -hy, 0.0), Point3::new(hx, hy, 16.0))));
        let at = Location { pos: Point3::new(0.0, 0.0, z0), ..Default::default() };
        let stock = SetStock::new(&world, StockShape::Box { dx: 2.0 * hx, dy: 2.0 * hy, dz }, at);
        h.execute(&world, stock.expect("stock"));
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
        add_face(&world, &mut h, "Face1", cut1);
        (world, h)
    }

    fn add_face(world: &World, h: &mut History, name: &str, cut: f64) {
        let op = CreateOperation::new(world, name, TOOL, SrcRef::Stock, face(cut)).expect("create");
        h.execute(world, op);
        h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    }

    /// Setup2 from Setup1's datum (it becomes the active setup).
    fn second_setup(world: &World, h: &mut History) {
        h.execute(world, CreateSetup::new(world, None, Some("Setup1")).expect("Setup2"));
    }

    // The first face does not prove the opposite side after a flip.
    // Only a later face in this frame gives a bound on this end.
    #[test]
    fn only_a_proved_face_after_the_flip_reduces_a_plunge() {
        let (world, mut h) = document(30.0, 30.0, -5.0, 24.0, 16.0);
        second_setup(&world, &mut h);
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        add_face(&world, &mut h, "Face2", 16.0);
        add_face(&world, &mut h, "Face3", 16.0);
        let check = |name, z, kind| {
            let plan = crate::rest::prior_plan(&world, name, Some("Setup2"), 2.0).expect("collect");
            let mut prior = PriorCell::new(plan);
            let path = Toolpath::new(vec![mv(kind, (0., 0., 25.), (0., 0., z))]);
            let mut warns = vec![if kind == MoveKind::Rapid {
                Warning::RapidInStock { at: 0 }
            } else {
                Warning::PlungeTooDeep { at: 0, mm: 21.0-z, limit_mm: 1.0 }
            }];
            acquit_dives(&path, &mut prior, 2.0, &mut warns);
            warns.len()
        };
        assert_eq!(check("Face2", 15.1, MoveKind::Plunge), 1);
        assert_eq!(check("Face3", 14.9, MoveKind::Plunge), 1);
        assert_eq!(check("Face3", 15.1, MoveKind::Rapid), 1);
        assert_eq!(check("Face3", 15.1, MoveKind::Plunge), 0);
    }
}
