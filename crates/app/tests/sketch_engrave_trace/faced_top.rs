//! #7112: a sketch mark cut into a top that an earlier Face op left is
//! measured from that faced top, not from the raw stock top; a mark past
//! its budget under the stock as it stands is still refused.
//! Provenance: original plate fixtures over CamCraft's stock and mark laws.

use super::{DXF, KINDS, OP, PROFILE, TOOL, TOP, open_pick};
use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, DxfOptions, GenerateOperation, History, ImportDxf, ImportModel, MoveSketch, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

/// The plate's top stands this far under the stock top.
const SKIN: f64 = 0.5;
/// The depth the mark asks for, under the model top.
const DEPTH: f64 = 0.25;

fn model_top(offset: f64) -> Height {
    Height::of(HeightReference::TopOfModel, offset)
}

/// A 100 x 120 plate under a stock `SKIN` taller, the sketch placed on it,
/// and (when `face_above` is some) a Face op that cuts the stock down to
/// that offset above the model top, ahead of the mark.
fn faced_job(face_above: Option<f64>) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 120.0, TOP - SKIN))));
    let shape = StockShape::Box { dx: 100.0, dy: 120.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("4 mm end mill").1;
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportDxf::from_bytes(&world, None, "mark.dxf", DXF.as_bytes(), &DxfOptions::default()).expect("import"));
    h.execute(&world, MoveSketch::new(&world, PROFILE, 16.0, 8.0, 90.0).expect("place"));
    if let Some(above) = face_above {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None, stepover: 3.0,
            clearance_z: Height::fixed(TOP + 12.0), cut_z: model_top(above), top_z: None,
            stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Face", TOOL, SrcRef::Entity("part".into()), face).expect("create face"));
        h.execute(&world, GenerateOperation::new(&world, "Face").expect("generate face"));
    }
    (world, h)
}

fn mark(kind: OpType) -> OpParams {
    let (clearance_z, retract_z, top_z, bottom_z) = (Height::fixed(TOP + 12.0), None, model_top(0.0), model_top(-DEPTH));
    let (stepdown, feed, plunge_feed, climb, tilt) = (DEPTH, 180.0, 45.0, true, None);
    match kind {
        OpType::Engrave => OpParams::Engrave { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default() },
        _ => OpParams::Trace { clearance_z, retract_z, top_z, bottom_z, stepdown, feed, plunge_feed, climb, tilt, picks: Default::default(), edge: None },
    }
}

/// The mark's warnings and notes after generation.
fn marked(world: &World, h: &mut History, kind: OpType) -> (Vec<Warning>, String) {
    let src = SrcRef::Selection(vec![open_pick(world)]);
    h.execute(world, CreateOperation::new(world, OP, TOOL, src, mark(kind)).expect("create mark"));
    h.execute(world, GenerateOperation::new(world, OP).expect("generate mark"));
    let cache = model::toolpath_of(world, &model::find_by_name(world, OP).expect("mark op")).expect("mark path");
    (cache.warnings, cache.path.notes.join("\n"))
}

fn gouges(w: &[Warning]) -> usize {
    w.iter().filter(|w| matches!(w, Warning::Gouge { .. })).count()
}

#[test]
fn a_mark_of_its_depth_into_a_faced_top_is_no_gouge_and_posts() {
    for kind in KINDS {
        let (world, mut h) = faced_job(Some(0.0));
        let (warns, notes) = marked(&world, &mut h, kind);
        assert_eq!(gouges(&warns), 0, "{kind:?}: {warns:?}\n{notes}");
        assert!(!notes.contains("mark budget"), "{kind:?}: {notes}");
        assert!(warns.iter().all(|w| !w.blocks_post()), "{kind:?}: {warns:?}");
        posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{kind:?}: the faced mark must post: {e}"));
    }
}

#[test]
fn a_mark_past_its_budget_under_the_stock_as_it_stands_is_refused() {
    // No Face ahead: the model-top mark is SKIN + DEPTH under the raw top.
    // A Face that leaves 0.3 over the model: 0.3 + DEPTH under that top.
    for (kind, face) in KINDS.into_iter().flat_map(|k| [(k, None), (k, Some(0.3))]) {
        let (world, mut h) = faced_job(face);
        let (warns, notes) = marked(&world, &mut h, kind);
        assert!(gouges(&warns) > 0, "{kind:?} face {face:?}: {warns:?}");
        assert!(notes.contains("mark budget"), "{kind:?} face {face:?}: {notes}");
        let err = posting::post_setup_unwritten(&world).expect_err("an over-deep mark must never post");
        assert!(err.contains(OP), "{kind:?} face {face:?}: {err}");
    }
}
