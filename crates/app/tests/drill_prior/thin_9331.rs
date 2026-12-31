//! #9331: stock that is thinner than a column of the grid at a copy, and two parts that fit into each other. The columns are 0.375 mm
//! wide for the 6 mm drill, and the raw stock was read at the middle of each one.
//! Provenance: our own synthetic fixtures, from the jobs of the issue.

use camcraft_app::commands::SetStockSourceOnly;

use super::*;

/// `outline` in (Y, Z), counterclockwise and cut into `caps`, from X-50 to X50.
fn along_x(outline: &[(f64, f64)], caps: &[[usize; 3]]) -> Mesh {
    let p = |i: usize, x: f64| Point3::new(x, outline[i].0, outline[i].1);
    let mut f = Vec::new();
    for i in 0..outline.len() {
        let n = (i + 1) % outline.len();
        f.push(Triangle::new(p(i, -50.0), p(n, -50.0), p(n, 50.0)));
        f.push(Triangle::new(p(i, -50.0), p(n, 50.0), p(i, 50.0)));
    }
    for &[a, b, c] in caps {
        f.push(Triangle::new(p(a, 50.0), p(b, 50.0), p(c, 50.0)));
        f.push(Triangle::new(p(a, -50.0), p(c, -50.0), p(b, -50.0)));
    }
    Mesh::from_facets(f)
}

/// A base of 100 x 40 up to `base`, and a rib of 0.2 mm on it, about Y0 and up to Z30.
fn rib(base: f64) -> Doc {
    let outline = [(-20.0, 0.0), (20.0, 0.0), (20.0, base), (0.1, base), (0.1, 30.0), (-0.1, 30.0), (-0.1, base), (-20.0, base)];
    blank(along_x(&outline, &[[0, 1, 2], [0, 2, 3], [0, 3, 6], [0, 6, 7], [3, 4, 5], [3, 5, 6]]))
}

/// The raw stock `mesh`, with the part in it.
fn blank(mesh: Mesh) -> Doc {
    let mut d = block_in("Setup1");
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("blank", mesh));
    d.history.execute(w, SetStock::new(w, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    from_a_blank(&mut d);
    d
}

/// The model of the active stock is raw stock and not the part. The part is a low bar in it that no cut here meets.
fn from_a_blank(d: &mut Doc) {
    let w = &d.world;
    d.history.execute(w, SetStockSourceOnly::new(w, true).expect("raw stock"));
    d.history.execute(w, DeleteEntity::new(w, "part").expect("delete"));
    let low = camcraft_app::geometry::cube(Point3::new(-50.0, -2.0, 0.0), Point3::new(50.0, 2.0, 1.0));
    d.history.execute(w, ImportModel::from_mesh("part", low));
}

/// The drill at X-30 and X30 with two copies, the second one `by` along Y-.
fn drilled(mut d: Doc, tool: &str, op: OpParams, by: f64, off: &[u32]) -> Doc {
    d.add("Op", tool, part(), op);
    put_in_folder(&mut d, &["Op"], (BACK, 2, by), PatternOrder::ByTool, off);
    make_the_program_ahead_again(&mut d);
    d
}

/// The folder of "Op" shows a block more, so the operations ahead of it are out of date one time, in its setup (#9299) and in the setups
/// before it (#9356). They are made again, and "Op" after them.
fn make_the_program_ahead_again(d: &mut Doc) {
    let ahead = camcraft_app::setup::operation_order(&d.world).into_iter().map(|(n, _)| n).take_while(|n| n != "Op");
    let stale: Vec<String> = ahead.filter(|n| !d.fresh(n)).collect();
    stale.iter().for_each(|n| d.generate(n));
    if !stale.is_empty() {
        d.generate("Op");
    }
}

/// Row A: at copy 2 the drill goes down through the rib. No column has its middle in it.
#[test]
fn a_drill_through_a_rib_that_is_thinner_than_a_column_is_held() {
    for off in [&[][..], &[1]] {
        let d = drilled(rib(2.0), "LongDrill", holes(30.0, 60.0, 31.0), 60.0, off);
        assert_eq!(named(&d, "Op"), (2, 0), "off {off:?}");
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
        assert!(tp.path.notes.iter().any(|n| n.starts_with("copy 2 of the pattern folder: ")), "off {off:?}: {:?}", tp.path.notes);
    }
    assert_eq!(named(&drilled(rib(2.0), "LongDrill", holes(30.0, 60.0, 31.0), 60.0, &[2]), "Op"), (0, 0), "only copy 1 on");
}

/// The same with a drill in no folder (#9280): copy 2 of "Op" shows a block 60 away, and "Alone" goes down through the rib of that one.
#[test]
fn a_rib_of_a_block_that_only_another_folder_shows_is_held() {
    for (y, hits) in [(-60.0, 2), (-63.2, 0)] {
        let mut d = drilled(rib(2.0), "LongDrill", holes(30.0, 63.2, 31.0), 60.0, &[]);
        d.add("Alone", "LongDrill", part(), holes(10.0, y, 31.0));
        d.generate("Alone");
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Alone").expect("op")).expect("path");
        assert_eq!(tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count(), hits, "Y{y}: {:?}", tp.warnings);
        let said = tp.path.notes.iter().any(|n| n.starts_with("a copy of another pattern folder shows a block here: "));
        assert_eq!(said, hits > 0, "Y{y}: {:?}", tp.path.notes);
        assert_eq!(posting::post_setup_unwritten(&d.world).is_err(), hits > 0, "Y{y}");
    }
}

/// The same when the folder comes later in the program than the drill (#9299): the thin block of that later folder is read too.
#[test]
fn a_rib_of_a_block_that_only_a_later_folder_shows_is_held() {
    for (y, hits) in [(-60.0, 2), (-63.2, 0)] {
        let mut d = rib(2.0);
        d.add("Alone", "LongDrill", part(), holes(10.0, y, 31.0));
        let d = drilled(d, "LongDrill", holes(30.0, 63.2, 31.0), 60.0, &[]);
        assert!(d.fresh("Alone"), "made again after the folder");
        let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Alone").expect("op")).expect("path");
        assert_eq!(tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).count(), hits, "Y{y}: {:?}", tp.warnings);
        assert_eq!(posting::post_setup_unwritten(&d.world).is_err(), hits > 0, "Y{y}");
    }
}

/// Two meshes that are not surely closed, and so read as their outer box in each of the two readings: a block with no top, which is no
/// closed shell, and a closed shell with a cut in its front that is 0.0005 mm wide at its mouth, so its two edges there are one edge. The post
/// refuses a mesh with a missing facet at each place, so the row reads the findings.
#[test]
fn a_mesh_that_is_not_surely_closed_is_held_just_in_its_edge() {
    let open = || {
        let mut facets = camcraft_app::geometry::cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 30.0)).facets.to_vec();
        facets.retain(|t| [t.a, t.b, t.c].iter().any(|p| p.z < 30.0));
        blank(Mesh::from_facets(facets))
    };
    let pinched = || {
        let outline = [(-20.0, 0.0), (20.0, 0.0), (20.0, 30.0), (-20.0, 30.0), (-20.0, 15.0005), (-10.0, 20.0), (-10.0, 10.0), (-20.0, 15.0)];
        blank(along_x(&outline, &[[0, 1, 6], [0, 6, 7], [1, 2, 5], [1, 5, 6], [2, 3, 5], [3, 4, 5]]))
    };
    for (what, d) in [("no top", &open as &dyn Fn() -> Doc), ("pinched", &pinched)] {
        for (y, hits) in [(23.05, 2), (23.15, 0)] {
            let d = drilled(d(), "LongDrill", holes(30.0, y, 31.0), 0.1, &[]);
            let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
            let rapids = tp.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::ShankHit { .. })).count();
            assert_eq!(rapids, hits, "{what}, Y{y}: {:?}", tp.warnings);
            assert!(hits == 0 || posting::post_setup_unwritten(&d.world).is_err(), "{what}, Y{y}");
        }
    }
}

/// Row B: the drill is 0.05 mm in the side of the block at copy 2, and 0.05 mm beside it at copy 1.
#[test]
fn a_drill_just_in_the_edge_at_a_copy_is_held() {
    let at = |y: f64| {
        let mut d = block_in("Setup1");
        let w = &d.world;
        d.history.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 40.2, dz: 30.0 }, Location::default()).expect("stock"));
        named(&drilled(d, "LongDrill", holes(30.0, y, 31.0), 0.1, &[]), "Op")
    };
    assert_eq!(at(23.15), (2, 0), "0.05 mm in the side");
    assert_eq!(at(23.25), (0, 0), "0.05 mm beside it at copy 2");
}

/// Row C: the solid is read first, so a drill that is just clear of the rib needs no grid.
#[test]
fn a_drill_just_beside_the_rib_posts() {
    for beside in [0.1, 1.0] {
        assert_eq!(named(&drilled(rib(2.0), "LongDrill", holes(30.0, 63.1 + beside, 31.0), 60.0, &[]), "Op"), (0, 0), "{beside} mm beside it");
    }
}

/// Row D: the drill goes under the base, in a slot that is cut ahead beside the rib. A column or more from the rib is clear.
#[test]
fn a_drill_in_a_slot_beside_the_rib_posts() {
    let at = |beside: f64| {
        let mut d = rib(20.0);
        d.add("Slot", "Mill", SrcRef::Stock, slot(13.5, 26.0));
        named(&drilled(d, "LongDrill", holes(30.0, 63.1 + beside, 31.0), 60.0, &[]), "Op")
    };
    assert_eq!(at(1.0), (0, 0), "1 mm beside the rib");
    assert_eq!(at(-0.1), (2, 0), "0.1 mm in it, and in the base that the slot leaves beside it");
}

/// The base is cut away on the two sides, up to the rib or 0.1 mm from it. The rib stands, and the drill goes through it.
#[test]
fn a_rib_between_two_slots_is_held() {
    for edge in [0.1, 0.2] {
        let mut d = rib(20.0);
        d.add("Slot", "Mill", SrcRef::Stock, slot(13.0 + edge, 26.0));
        d.add("Slot2", "Mill", SrcRef::Stock, slot(-13.0 - edge, 26.0));
        assert_eq!(named(&drilled(d, "LongDrill", holes(30.0, 60.0, 31.0), 60.0, &[]), "Op"), (2, 0), "the slots end at {edge}");
    }
}

/// Row E: the hop goes along the rib at copy 2. The cutter is 3 mm beside it, and the holder reaches 3.8 mm past it. The columns of the law
/// of #9212 begin at the holder, and at this Y the rib is between two of their middles: only the reading of the whole tool sees it.
#[test]
fn a_holder_that_hops_through_the_rib_at_a_copy_is_held() {
    let at = |y: f64| named(&drilled(rib(2.0), "Drill", holes(30.0, y, 12.0), 60.0, &[]), "Op");
    let (cutter, stack) = at(66.125);
    assert!(cutter == 0 && stack > 0, "the holder is in the rib: {cutter} {stack}");
    assert_eq!(at(71.0), (0, 0), "0.9 mm beside it");
}

/// Two arms with a web between them, and a tongue on the other side that fits between the arms of a second part 27 away. Setup1 makes a small
/// room in the web, so its cuts and not the uncut shape prove where a copy stands.
fn forked() -> Doc {
    let outline = [
        (-20.0, 0.0), (-9.0, 0.0), (6.0, 0.0), (6.0, 13.0), (17.0, 13.0), (17.0, 17.0), (6.0, 17.0),
        (6.0, 30.0), (-9.0, 30.0), (-20.0, 30.0), (-20.0, 26.0), (-9.0, 26.0), (-9.0, 4.0), (-20.0, 4.0),
    ];
    let arms = [[0, 1, 12], [0, 12, 13], [10, 11, 8], [10, 8, 9]];
    let web = [[1, 2, 3], [1, 3, 12], [12, 3, 6], [12, 6, 11], [11, 6, 7], [11, 7, 8]];
    let caps = [&arms[..], &web, &[[3, 4, 5], [3, 5, 6]]].concat();
    with_a_room(along_x(&outline, &caps))
}

/// The raw stock `mesh` with the room that Setup1 makes in its web, and Setup2 active.
fn with_a_room(mesh: Mesh) -> Doc {
    let mut d = Doc::carrying(Some(mesh), StockShape::FromModel { source: "blank".into() }, Location::default());
    let w = &d.world;
    let long = Tool { flute_len: 60.0, shank_d: 6.0, ..catalog_tool("DR-0600") };
    d.history.execute(w, AddTool::new(w, "LongDrill", long).expect("tool"));
    d.activate("Setup1");
    from_a_blank(&mut d);
    let mut room = disc_at(0.0, -1.5);
    if let OpParams::Circular { top_z, bottom_z, retract_z, .. } = &mut room {
        (*top_z, *bottom_z, *retract_z) = (Height::fixed(30.0), Height::fixed(26.0), Some(Height::fixed(40.0)));
    }
    d.add("Room", "Mill", SrcRef::Stock, room);
    d.activate("Setup2");
    d
}

/// Row F: a second part stands 27 away, with its tongue between the arms of the first one, and copy 1 goes down into its web. Row G: 15
/// away the arms meet the web, so the two copies are on one part.
#[test]
fn a_part_that_fits_into_the_first_one_is_read() {
    let at = |y: f64, by: f64| named(&drilled(forked(), "LongDrill", holes(30.0, y, 31.0), by, &[]), "Op");
    assert_eq!(at(-33.0, 27.0), (2, 0), "in the web of the second part");
    assert_eq!(at(-51.0, 27.0), (0, 0), "in front of the two parts");
    assert_eq!(at(-28.0, 15.0), (0, 0), "one part, and in front of it");
}

/// The forked part as four closed bodies, with the ones of `inside_out` wound the other way: lower arm, upper arm, web, tongue.
fn forked_in_four(inside_out: &[usize]) -> Doc {
    let bodies = [(-20.0, -9.0, 0.0, 4.0), (-20.0, -9.0, 26.0, 30.0), (-8.9, 5.9, 0.0, 30.0), (6.0, 17.0, 13.0, 17.0)];
    let facets = bodies.iter().enumerate().flat_map(|(i, &(y0, y1, z0, z1))| {
        let body = camcraft_app::geometry::cube(Point3::new(-50.0, y0, z0), Point3::new(50.0, y1, z1)).facets.to_vec();
        let flip = inside_out.contains(&i);
        body.into_iter().map(move |t| if flip { Triangle::new(t.a, t.c, t.b) } else { t })
    });
    with_a_room(Mesh::from_facets(facets.collect()))
}

/// Rows F and G for a stock of more than one closed body: one that is inside out does not make the air between the arms solid.
#[test]
fn bodies_that_are_wound_in_two_ways_do_not_prove_one_part() {
    for inside_out in [&[][..], &[0], &[1], &[0, 1, 2, 3]] {
        let at = |y: f64, by: f64| named(&drilled(forked_in_four(inside_out), "LongDrill", holes(30.0, y, 31.0), by, &[]), "Op");
        assert_eq!(at(-33.0, 27.0), (2, 0), "in the web of the second part, inside out {inside_out:?}");
        assert_eq!(at(-28.0, 15.0), (0, 0), "one part, and in front of it, inside out {inside_out:?}");
    }
}

/// Row G for a mesh with a missing facet in the lower arm: nothing tells where its material is, so no copy is proved to be on the first part.
#[test]
fn a_mesh_that_is_not_surely_closed_does_not_prove_one_part() {
    let bodies = forked_in_four(&[]);
    let facets = model::find_by_name(&bodies.world, "blank").and_then(|e| camcraft_app::model::world_facets(&bodies.world, &e)).expect("the blank");
    assert_eq!(facets.len(), 48);
    let d = drilled(with_a_room(Mesh::from_facets(facets[1..].to_vec())), "LongDrill", holes(30.0, -28.0, 31.0), 15.0, &[]);
    assert!(named(&d, "Op").0 > 0, "held at the copy");
}

/// The same in a Setup2 that is turned by 30 degrees about Z, with a mill, and with the copies turned too. Such a turn hides no hollow.
#[test]
fn a_turn_about_z_changes_no_proof_of_one_part() {
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    let at = |y: f64, by: f64| {
        let mut d = forked();
        let w = &d.world;
        d.history.execute(w, AlignPartToSetup::angles(w, "Setup2", [0.0, 0.0, 30.0]).expect("turn"));
        // Near the end of the part at X-45, so the disc is clear of the box round the turned part too: that box is read at the first place.
        d.add("Op", "Mill", SrcRef::Stock, disc_at(-45.0 * cos - y * sin, -45.0 * sin + y * cos));
        put_in_folder(&mut d, &["Op"], ([sin, -cos, 0.0], 2, by), PatternOrder::ByTool, &[]);
        make_the_program_ahead_again(&mut d);
        named(&d, "Op")
    };
    assert_eq!(at(-30.0, 15.0), (0, 0), "one part, and in front of it");
    assert!(at(-33.0, 27.0).0 > 0, "in the web of the second part");
}

/// Row H: Setup1 cut Y5 to Y20 away through the whole height, and the drill goes down there at each copy along X. The post holds a rapid
/// under the uncut top there in no folder too, and the copies add nothing to that.
#[test]
fn a_drill_in_the_room_that_an_earlier_setup_cut_is_read_as_in_no_folder() {
    for y in [12.0, 16.0] {
        let mut d = super::super::cut_carry::trimmed(true);
        let w = &d.world;
        let long = Tool { flute_len: 60.0, shank_d: 6.0, ..catalog_tool("DR-0600") };
        d.history.execute(w, AddTool::new(w, "LongDrill", long).expect("tool"));
        d.add("Op", "LongDrill", part(), holes(20.0, y, 31.0));
        let read = |d: &Doc| {
            let tp = model::toolpath_of(&d.world, &model::find_by_name(&d.world, "Op").expect("op")).expect("path");
            (tp.warnings.clone(), tp.path.notes.clone(), posting::post_setup_unwritten(&d.world).map(|_| ()).map_err(|e| format!("{e:?}")))
        };
        let alone = read(&d);
        put_in_folder(&mut d, &["Op"], ([1.0, 0.0, 0.0], 2, 15.0), PatternOrder::ByTool, &[]);
        assert_eq!(read(&d), alone, "at Y{y}");
    }
}
