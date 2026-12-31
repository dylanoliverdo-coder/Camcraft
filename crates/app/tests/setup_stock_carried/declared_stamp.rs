//! #9091 Row 3: a `SrcRef::Stock` operation in a carried setup that declares
//! its own block must digest that declared block so edits in X, Y, or to a
//! smaller block mark the operation `Stale` and block posting.
//! Provenance: our own fixtures (box stock across two setups).

use super::*;

#[test]
fn stock_sourced_carried_op_stales_when_declared_block_changes_xy_or_shrinks() {
    let (world, mut h) = copied_flip_doc();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    // Declared block 40 x 40 x 26 (smaller in XY than carried 60 x 60 x 26, same Z -8..18).
    let at2 = Location { pos: Point3::new(0.0, 0.0, -8.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 26.0 }, at2).expect("declared"));

    // Control: a carried setup with no declared block keeps its exact stamp.
    let (no_decl_world, mut h_ctrl) = copied_flip_doc();
    h_ctrl.execute(&no_decl_world, ActivateSetup::new(&no_decl_world, Some("Setup2")).expect("Setup2"));
    h_ctrl.execute(
        &no_decl_world,
        CreateOperation::new(
            &no_decl_world,
            "FaceCtrl",
            TOOL,
            SrcRef::Stock,
            face(Height::fixed(25.0), Height::fixed(16.0)),
        )
        .expect("FaceCtrl"),
    );
    h_ctrl.execute(&no_decl_world, GenerateOperation::new(&no_decl_world, "FaceCtrl").expect("gen FaceCtrl"));
    assert!(fresh(&no_decl_world, "FaceCtrl"));

    // Face2 on SrcRef::Stock cuts across the carried 60 x 60, so 40 x 40 triggers CARRIED_OUTSIDE_DECLARED.
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face2",
            TOOL,
            SrcRef::Stock,
            face(Height::fixed(25.0), Height::fixed(16.0)),
        )
        .expect("Face2"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("gen Face2"));
    assert!(fresh(&world, "Face2"));
    assert!(posting::post_setup_unwritten(&world).is_err(), "40x40 blocks carried 60x60 overhang");

    // Growing Setup2's declared block in XY to 60 x 60 (covers the carried block, same Z)
    // must stale Face2 so regenerating clears CARRIED_OUTSIDE_DECLARED and allows posting.
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 26.0 }, at2).expect("60x60"));
    assert!(!fresh(&world, "Face2"), "XY resize of declared block must stale SrcRef::Stock op");
    assert!(posting::post_setup_unwritten(&world).is_err(), "stale op must refuse post");
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("regen 60x60"));
    assert!(fresh(&world, "Face2"));
    assert!(posting::post_setup_unwritten(&world).is_ok(), "60x60 covers carried stock and posts: {:?}", posting::post_setup_unwritten(&world));

    // Shrinking Setup2's declared block to 30 x 30 x 20 (smaller than carried, same bottom >= carried bottom)
    // must stale Face2 and block the post until regenerated.
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 30.0, dz: 20.0 }, at2).expect("30x30x20"));
    assert!(!fresh(&world, "Face2"), "shrinking declared block below carried stock must stale SrcRef::Stock op");
    let post_err = posting::post_setup_unwritten(&world).expect_err("shrunk block must not post stale clean verdict");
    assert!(post_err.contains("Face2"), "{post_err}");

    // Growing Setup2's declared block wider than carried in XY (80 x 80 x 26) must also stale Face2.
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("regen 30x30x20"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 26.0 }, at2).expect("80x80"));
    assert!(!fresh(&world, "Face2"), "widening declared block beyond carried in XY must stale SrcRef::Stock op");
}
