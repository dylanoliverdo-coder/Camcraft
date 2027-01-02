//! The edges of the bed rule: a body wider than the bed, a share of just the touch, a sheet and an
//! open mesh (#10164).
//! Provenance: our own fixtures over plain vise practice.

use super::*;

/// A body that is wider than the bed has no wall in it: only a face, or nothing at all.
#[test]
fn a_body_wider_than_the_bed_is_held_with_its_true_depth() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    for (case, z, deep) in [
        ("on the floor", (0.0, 7.0), None),
        ("under the vise", (-base - 10.0, -base), None),
        ("from the floor down", (-3.0, 7.0), Some(3.0)),
        ("from the underside up", (-base - 10.0, -2.0), Some(base - 2.0)),
        ("all round the bed", (-base - 10.0, 7.0), Some(base)),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]));
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        match deep {
            None => assert!(holds.is_empty(), "{case}: {holds:?}"),
            Some(deep) => assert!(holds.len() == 1 && holds[0].contains(&words("the fixture", &name, deep)), "{case}: {deep}: {holds:?}"),
        }
    }
}

/// A plate that is wider than the bed, with a foot under it or a boss on it that is all in the bed. The
/// walls of the small part end at the height of the plate: the steel goes on in the plate all the
/// same, also where the file has the walls first.
#[test]
fn a_foot_and_a_boss_do_not_hide_the_plate() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    let wide = |z: (f64, f64)| box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]);
    let small = |z: (f64, f64)| box_of([590.0, 0.0, z.0], [610.0, 10.0, z.1]);
    for (case, m, deep) in [
        ("a plate with a foot", joined(&[small((-8.0, -3.0)), wide((-3.0, 7.0))]), 8.0),
        ("a plate with a boss", joined(&[small((-6.0, -2.0)), wide((-base - 10.0, -6.0))]), base - 2.0),
    ] {
        for walls_first in [false, true] {
            let mut facets = m.facets.to_vec();
            if walls_first {
                facets.sort_by_key(|t| t.a.z == t.b.z && t.b.z == t.c.z);
            }
            let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
            let name = j.file("Plate", Mesh::from_facets(facets));
            let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
            assert!(holds.len() == 1 && holds[0].contains(&words("the fixture", &name, deep)), "{case}, {walls_first}: {deep}: {holds:?}");
        }
    }
}

/// A share of just the touch, 0.02 mm, is none: at the floor, at the underside and at the side.
#[test]
fn a_share_of_just_the_touch_is_none() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    // The bed is X537.5 to X662.5.
    for (deep, held) in [(0.02, false), (0.03, true)] {
        for (case, lo, hi) in [
            ("the floor", [590.0, 0.0, -deep], [610.0, 10.0, 7.0]),
            ("the underside", [590.0, 0.0, -base - 10.0], [610.0, 10.0, -base + deep]),
            ("the side", [662.5 - deep, 0.0, -5.0], [672.5, 10.0, 2.0]),
        ] {
            let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
            let name = j.file("Stop", box_of(lo, hi));
            let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
            let text = words("the fixture", &name, if case == "the side" { 5.0 } else { deep });
            let right = if held { holds.len() == 1 && holds[0].contains(&text) } else { holds.is_empty() };
            assert!(right, "{case}, {deep}: {holds:?}");
        }
    }
}

/// A box with no top that has the whole bed in it, and no face in the bed: nothing tells on which
/// side its steel is. The post says so. With its top it is held.
#[test]
fn an_open_mesh_round_the_whole_bed_is_said() {
    for open in [true, false] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let whole = box_of([450.0, -200.0, -80.0], [750.0, 200.0, 7.0]);
        let kept = |t: &&Triangle| !open || [t.a, t.b, t.c].iter().any(|q| q.z < 6.0);
        let name = j.file("Plate", Mesh::from_facets(whole.facets.iter().filter(kept).copied().collect::<Vec<_>>()));
        let text = format!("it stands at the vise '{}', and '{name}' has an imported shape: nothing checked", j.vise);
        let found = j.found();
        assert_eq!(j.holds().is_empty(), open, "{found:?}");
        assert_eq!(found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains(&text)), open, "{found:?}");
    }
}

/// A sheet that is thinner than a touch, and a plate whose top is missing in the file: each has
/// one height only in the bed. It is said, and never passed over.
#[test]
fn a_sheet_and_an_open_mesh_in_the_bed_are_held() {
    let plate = |z: (f64, f64)| box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]);
    let open = |z: (f64, f64)| {
        let whole = plate(z);
        let under = |t: &&Triangle| [t.a, t.b, t.c].iter().any(|q| q.z < z.1 - 1e-6);
        Mesh::from_facets(whole.facets.iter().filter(under).copied().collect::<Vec<_>>())
    };
    for (case, m, held) in [
        ("a sheet in the bed", plate((-5.0, -4.99)), true),
        ("a sheet on the floor", plate((0.0, 0.01)), false),
        ("an open plate in the bed", open((-5.0, 7.0)), true),
        ("an open plate on the floor", open((0.0, 7.0)), false),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", m);
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        let right = if held { holds.len() == 1 && holds[0].contains(&words("the fixture", &name, 5.0)) } else { holds.is_empty() };
        assert!(right, "{case}: {holds:?}");
    }
}

/// Two bodies in one mesh. Each has the whole bed in it: no face is in the bed, and on each side of it
/// there are two. Nothing is counted out of that, and the post says so. One body over the vise and
/// one under it, on the same vertical line, are clear. So is an open sheet under the vise.
#[test]
fn bodies_in_each_other_round_the_bed_are_said() {
    let wide = |z: (f64, f64), more: f64| box_of([450.0 - more, -200.0 - more, z.0], [750.0 + more, 200.0 + more, z.1]);
    let sheet = Mesh::from_facets(wide((-80.0, -79.0), 0.0).facets.iter().filter(|t| [t.a, t.b, t.c].iter().all(|q| q.z < -79.5)).copied().collect::<Vec<_>>());
    for (case, m, said) in [
        ("two round the bed", joined(&[wide((-80.0, 7.0), 0.0), wide((-90.0, 9.0), 5.0)]), true),
        ("one over and one under", joined(&[wide((30.0, 40.0), 0.0), wide((-90.0, -80.0), 5.0)]), false),
        ("an open sheet under it", sheet, false),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", m);
        let found = j.found();
        let warned = found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains("nothing checked"));
        assert!(j.holds().is_empty() && warned == said, "{case}: {found:?}");
    }
}

/// A plate from the floor down at a vise that leans: its sides are not upright to the last digit in
/// the frame of the vise, and its depth is that of its face all the same.
#[test]
fn the_side_of_a_leaning_body_is_no_face() {
    for (axis, deg) in [(0, 17.0_f64), (1, -23.0), (0, 31.7)] {
        let lean = Location { pos: Point3::new(600.0, 0.0, 0.0), rot: quat_from_axis_angle(axis, deg.to_radians()) };
        for (lo, hi, deep) in [([-150.0, -200.0, -3.0], [150.0, 200.0, 7.0], 3.0), ([-20.0, -20.0, -4.0], [20.0, 20.0, 5.0], 4.0)] {
            let mut j = two_vises(CENTRED, lean);
            let place = |q: Point3| transform_point(q, lean.pos, lean.rot);
            let leaning = box_of(lo, hi).facets.iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect::<Vec<_>>();
            let name = j.file("Plate", Mesh::from_facets(leaning));
            let holds = j.holds();
            assert!(holds.len() == 1 && holds[0].what.contains(&words("the fixture", &name, deep)), "{axis} {deg} {deep}: {holds:?}");
        }
    }
}
