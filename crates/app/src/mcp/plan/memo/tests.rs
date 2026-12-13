//! Provenance: MCP floor memo regression using the repository's synthetic unit cube.
use super::{Hole, LAST, PLACEMENTS, Point3, clear, read};
use crate::geo2d::Point2;

const CUBE: &str = include_str!("../../../../../../testdata/models/box.step");

#[test]
fn reuse_placed_solid_across_batches_until_step_pose_or_document_changes() {
    clear();
    let start = PLACEMENTS.get();
    let origin = Point3::new(0., 0., 0.);
    let identity = [0., 0., 0., 1.];
    let blind = Hole {
        xy: Point2::new(0.5, 0.5),
        radius: 0.1,
        entry_z: 1.,
        floor_z: 0.5,
        through: false,
        stepped: false,
    };
    let exit = Hole {
        floor_z: 0.,
        through: true,
        ..blind
    };

    let (first, measures) = read(CUBE.into(), origin, identity, &[blind]);
    assert_eq!(first[0].floor, "really blind");
    let (area, volume) = measures.unwrap();
    assert!((area - 6.).abs() < 1e-6);
    assert!((volume - 1.).abs() < 1e-6);
    assert_eq!(PLACEMENTS.get(), start + 1);

    let (second, again) = read(CUBE.into(), origin, identity, &[exit]);
    assert_eq!(second[0].floor, "through");
    assert_eq!(again, measures);
    LAST.with_borrow(|last| {
        let holes = &last.as_ref().unwrap().holes;
        assert!(holes.contains(&blind) && holes.contains(&exit));
    });
    let (mixed, _) = read(CUBE.into(), origin, identity, &[exit, blind, exit]);
    assert_eq!(
        mixed,
        [second[0].clone(), first[0].clone(), second[0].clone()]
    );
    assert_eq!(PLACEMENTS.get(), start + 1);

    // Lifting the cube leaves the formerly solid section entirely below it.
    let lifted = Point3::new(0., 0., 2.);
    let (moved, _) = read(CUBE.into(), lifted, identity, &[blind]);
    assert_eq!(moved[0].floor, "opens below");
    LAST.with_borrow(|last| assert_eq!(last.as_ref().unwrap().holes, [blind]));
    assert_eq!(PLACEMENTS.get(), start + 2);

    let turned = [0., 0., 1., 0.];
    assert_eq!(read(CUBE.into(), lifted, turned, &[blind]).0, moved);
    assert_eq!(PLACEMENTS.get(), start + 3);

    // Same solid and byte count, different STEP header.
    let edited = CUBE.replacen("Shape Data", "Shape data", 1);
    assert_ne!(edited, CUBE);
    assert_eq!(read(edited.clone(), lifted, turned, &[blind]).0, moved);
    assert_eq!(PLACEMENTS.get(), start + 4);

    clear();
    LAST.with_borrow(|last| assert!(last.is_none()));
    assert_eq!(read(edited, lifted, turned, &[blind]).0, moved);
    assert_eq!(PLACEMENTS.get(), start + 5);
    clear();
}

#[test]
fn replacement_and_session_end_release_the_placed_solid() {
    use serde_json::json;
    let mut server = crate::mcp::Server::new();
    let path = std::env::temp_dir().join(format!("memo-open-{}.camproj", std::process::id()));
    let request = |name: &str| {
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":name,"arguments":{"path":path}}})
    };
    let saved = server.handle(&request("save_project")).unwrap();
    assert!(path.exists(), "{saved}");
    let warm = || {
        let (_, m) = read(CUBE.into(), Point3::new(0., 0., 0.), [0., 0., 0., 1.], &[]);
        assert!(m.is_some());
        LAST.with_borrow(|v| assert!(v.is_some()));
    };
    warm();
    let opened = server.handle(&request("open_project")).unwrap();
    std::fs::remove_file(&path).unwrap();
    LAST.with_borrow(|v| assert!(v.is_none(), "{opened}"));
    warm();
    drop(server);
    LAST.with_borrow(|v| assert!(v.is_none()));
}

#[test]
fn a_full_kernel_rotates_on_next_miss_but_not_on_hit() {
    clear();
    let h = Hole {
        xy: Point2::new(0.5, 0.5),
        radius: 0.1,
        entry_z: 1.,
        floor_z: 0.5,
        through: false,
        stepped: false,
    };
    let probe = |hole| {
        read(
            CUBE.into(),
            Point3::new(0., 0., 0.),
            [0., 0., 0., 1.],
            &[hole],
        )
        .0
    };
    let first = probe(h);
    let count = PLACEMENTS.get();
    LAST.with_borrow_mut(|v| v.as_mut().unwrap().misses = super::MAX_ROWS);
    assert_eq!(probe(h), first);
    assert_eq!(PLACEMENTS.get(), count);
    assert_eq!(probe(Hole { radius: 0.08, ..h })[0].floor, "really blind");
    assert_eq!(PLACEMENTS.get(), count + 1);
    LAST.with_borrow(|v| assert_eq!(v.as_ref().unwrap().misses, 1));
    clear();
}
