//! #9658: the retract rapids of a bull nose go over what a Face ahead left, not over the raw stock.
//!
//! Provenance: our own fixture, the stock and the rings of the issue with one Face ahead of them.

use super::{
    AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History, LIFTED_NOTE, Location, OpParams, PatternKind, PatternOrder, SetStock,
    SrcRef, StockShape, Tool, ToolKind, Warning, catalog, json, model, new_world, posting, project,
};
use camcraft_app::operation::Height;

/// The warnings of a D10 R5 bull nose in a Circular from Z7 to Z5, whose links go at Z7.2, and the post of the program. The
/// stock is 10 mm high, and a Face to Z7 is ahead. A pattern folder copies `members` to a second block, so no link is
/// lifted (#8946).
fn circular_after_a_face(members: &[&str]) -> (Vec<Warning>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let base = catalog().into_iter().find(|(n, _)| *n == "EM-1200-2FL").map(|(_, t)| t).expect("tool");
    let bull = Tool { kind: ToolKind::BullNose, diameter: 10.0, corner_r: 5.0, shank_d: 10.0, ..base.clone() };
    h.execute(&world, AddTool::new(&world, "FLAT", base).expect("tool"));
    h.execute(&world, AddTool::new(&world, "BULL", bull).expect("tool"));
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: 10.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 6.0,
        clearance_z: Height::fixed(20.0),
        cut_z: Height::fixed(7.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "F1", "FLAT", SrcRef::Stock, face).expect("create"));
    let rings = project::params_from_json(&json!({ "circular": {
        "center": [0.0, 0.0],
        "radius": 12.0,
        "vault": false,
        "stepover": 4.0,
        "stock_to_leave": 0.0,
        "clearance_z": 20.0,
        "retract_z": 7.2,
        "top_z": 7.0,
        "bottom_z": 5.0,
        "stepdown": 0.5,
        "feed": 1200.0,
        "plunge_feed": 300.0,
        "climb": true,
        "entry": "plunge",
        "links": { "level": "retract", "pass": "retract" }
    } }))
    .expect("Circular parameters");
    h.execute(&world, CreateOperation::new(&world, "C1", "BULL", SrcRef::Stock, rings).expect("create"));
    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 60.0 };
    h.execute(&world, CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &members.iter().map(|m| (*m).to_owned()).collect::<Vec<_>>()).expect("folder"));
    for op in ["F1", "C1"] {
        h.execute(&world, GenerateOperation::new(&world, op).expect("generate"));
    }
    let tp = model::toolpath_of(&world, &model::find_by_name(&world, "C1").expect("op")).expect("path");
    assert!(!tp.path.notes.iter().any(|n| n == LIFTED_NOTE), "the links stay at Z7.2");
    (tp.warnings, posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| e.to_string()))
}

/// The Face left Z7.0 at both blocks, 0.2 mm under the rapids: the peaks of the raw stock between the rings are gone.
/// Where the folder copies the Circular alone, the second block stands to Z10, and its peaks to Z8 hold the post.
#[test]
fn a_bull_nose_over_the_stock_that_a_face_left_posts() {
    assert_eq!(circular_after_a_face(&["F1", "C1"]), (Vec::new(), Ok(())), "both are copied");
    let (warns, posted) = circular_after_a_face(&["C1"]);
    assert!(warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. })) && posted.is_err(), "the Face is not copied: {warns:?}");
}
