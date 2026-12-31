//! #8648: what the machine changes in the lift: an axis that turns the work, and
//! the spindle housing that is loaded after the path was made.
//! Provenance: our own fixtures and heights; no vendor material consulted.

use camcraft_app::operation::{OpStatus, status_of};

use super::*;

/// The machine turns the work by A90 under the tool. A beam that stands is then not
/// where the plane of the part has it: the raised housing would end in it.
#[test]
fn no_rapid_rises_in_a_plane_that_the_machine_turns_the_work_to() {
    let tilt = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let f = tilt.frame().expect("frame");
    let turned = |lo: Point3, hi: Point3| {
        let (a, b) = (f.to_world(lo), f.to_world(hi));
        (p(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)), p(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)))
    };
    for (turns, plane) in [(true, 22.0), (false, 25.0)] {
        let (world, mut h) = blocks_in(turned);
        let a = AxisLimits { name: "A".into(), rotary: true, turns_part: Some(turns), axis: Some([1.0, 0.0, 0.0]), pivot: Some([0.0; 3]), ..Default::default() };
        machine::set(&world, "a.mch", Some(&Machine { axes: vec![a], spindle_d: Some(32.0), spindle_len: Some(20.0), ..Default::default() }));
        let params = contour(Heights(60.0, 22.0, 20.0, 15.0, 5.0, Some(tilt)), 2);
        h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), params).expect("contour"));
        fixture(&world, &mut h, p(-1.0, 20.0, 133.5), p(1.0, 60.0, 138.0));
        let t = made(&world, &mut h);
        let moves = t.moves.iter().map(|m| Move { from: f.to_local(m.from), to: f.to_local(m.to), ..*m }).collect();
        let planes = gap_near(&Toolpath::new(moves));
        assert!(planes.last().is_some_and(|z| (z - plane).abs() < 1e-6), "the axis turns the work {turns}: {planes:?}");
    }
}

/// A longer spindle housing makes a path out of date that rose beside protected
/// items: no check of the post reads the housing against them.
#[test]
fn another_spindle_housing_makes_a_path_beside_items_out_of_date() {
    let mill = |len| Machine { spindle_d: Some(32.0), spindle_len: Some(len), ..Default::default() };
    for (tabs, items, fresh) in [(2, true, false), (2, false, true), (0, true, true)] {
        let (world, mut h) = blocks();
        machine::set(&world, "mill.mch", Some(&mill(15.0)));
        h.execute(&world, CreateOperation::new(&world, OP, TOOL, SrcRef::Entity("part".into()), contour(PLAIN, tabs)).expect("contour"));
        if items {
            protect(&world, &mut h, &[(p(-1.0, 36.0, 133.5), p(1.0, 60.0, 138.0))]);
        }
        let t = made(&world, &mut h);
        assert!(tabs == 0 || gap(&t).iter().any(|z| (z - 25.0).abs() < 1e-6), "the short housing clears the item: {:?}", gap(&t));
        let e = model::find_by_name(&world, OP).expect("op");
        assert_eq!(status_of(&world, &e), OpStatus::Ok);
        machine::set(&world, "mill.mch", Some(&mill(20.0)));
        assert_eq!(status_of(&world, &e) == OpStatus::Ok, fresh, "tabs {tabs}, items {items}");
        if !fresh {
            stays(&made(&world, &mut h), "the long housing");
        }
    }
}
