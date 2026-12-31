//! #9245: the job of `declared_under_9199` with a channel that lies on its side,
//! but Setup2 declares a model of several shells. Shells that overlap fill the
//! channel: verify must name the holder that goes in there, and the post must
//! refuse it. A model with the same open channel has nothing there.
//!
//! Provenance: our own synthetic fixture; no vendor material.
//!
//! Gate map (#9245): covers app::rest (declared_past), app::operation
//! (carried_stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{CreatePatternFolder, DeleteEntity, ImportModel, SetPatternInstanceEnabled, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::pattern_folder::folder_of_member;
use camcraft_app::rest;
use camcraft_app::schema::{Location, PatternKind};
use camcraft_app::stock::StockShape;

use super::declared_gaps_9139::notes;
use super::declared_over_9073::{Doc, refused};
use super::declared_under_9199::{channel_mesh, disc, disc_beside_the_channel, from_channel, lay, side_on};

/// One box for each span of X, in the frame of Setup1, from Z0 to `top`.
fn boxes(spans: &[(f64, f64)], top: f64) -> Vec<Triangle> {
    spans.iter().flat_map(|(a, b)| cube(Point3::new(*a, -20.0, 0.0), Point3::new(*b, 20.0, top)).facets.to_vec()).collect()
}

/// The job, with `facets` as the declared stock of Setup2. The source model is
/// deleted: it is judged as a finished part too, and a holder in it is named for
/// that part. The stock keeps its own facets, so only the stock is the question.
fn job(facets: Vec<Triangle>) -> Doc {
    let mut d = from_channel();
    lay(&mut d, "Setup2");
    declare(&mut d, facets);
    disc_beside_the_channel(&mut d);
    d
}

/// `facets` as the stock that the active setup declares.
fn declare(d: &mut Doc, facets: Vec<Triangle>) {
    let w = &d.world;
    d.history.execute(w, ImportModel::from_mesh("fill", Mesh::from_facets(facets)));
    d.history.execute(w, SetStock::new(w, StockShape::FromModel { source: "fill".into() }, Location::default()).expect("declared"));
    d.history.execute(w, DeleteEntity::new(w, "fill").expect("the source model"));
}

/// The path names the holder in a feed, and the post is refused. The gate reads the
/// mesh before the paths, so for an open mesh the post says the gap (#9399).
fn refused_for_the_holder(what: &str, d: &Doc) {
    let (feed, warns, posted) = d.verdict();
    assert!(feed, "{what}: a feed must be named: {warns:?}");
    let refusal = posted.expect_err(what);
    assert!(["shank/holder at move", "whose mesh is not closed"].iter().any(|w| refusal.contains(w)), "{what}: {refusal}");
}

/// Three boxes in a chain, and a plug that overlaps the two legs of the channel,
/// read with the hollow of the channel before.
#[test]
fn a_holder_in_a_declared_model_of_shells_that_overlap_holds_the_post() {
    let mut plugged = channel_mesh().facets.to_vec();
    plugged.extend(boxes(&[(-35.0, 35.0)], 30.0));
    for (what, facets) in [
        ("one box", boxes(&[(-50.0, 50.0)], 30.0)),
        ("three boxes that touch", boxes(&[(-50.0, -20.0), (-20.0, 20.0), (20.0, 50.0)], 30.0)),
        ("two boxes that overlap", boxes(&[(-50.0, 10.0), (-10.0, 50.0)], 30.0)),
        ("three boxes in a chain", boxes(&[(-50.0, -20.0), (-35.0, 35.0), (20.0, 50.0)], 30.0)),
        ("a channel and a plug", plugged),
    ] {
        let d = job(facets);
        refused(what, &d);
        let said = notes(&d);
        assert_eq!(said.len(), 1, "{what}: the path says that the declared block is read");
        assert!(!said[0].contains("closed mesh"), "{what}: each body is closed: {said:?}");
    }
}

/// A body with no face where it sits in another body, and one body with an open
/// end: the material goes on to the missing face, so the post is refused.
#[test]
fn a_holder_in_a_declared_model_with_an_open_end_holds_the_post() {
    // One box without the two facets of the end at X`side`.
    let open_at = |span: (f64, f64), side: f64| {
        let mut b = boxes(&[span], 30.0);
        b.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.x - side).abs() > 1e-9));
        assert_eq!(b.len(), 10, "two facets at X{side}");
        b
    };
    for (what, facets) in [
        ("open at X25 in a closed box", [open_at((-50.0, 25.0), 25.0), boxes(&[(20.0, 50.0)], 30.0)].concat()),
        ("open at X-25 in a closed box", [boxes(&[(-50.0, -20.0)], 30.0), open_at((-25.0, 50.0), -25.0)].concat()),
        ("open at X25 round a small box", [open_at((-50.0, 25.0), 25.0), boxes(&[(-45.0, -40.0)], 30.0)].concat()),
        ("two open boxes that overlap in the leg", [open_at((-50.0, -30.0), -50.0), open_at((-40.0, 50.0), 50.0)].concat()),
        ("one box, open at X50", open_at((-50.0, 50.0), 50.0)),
        ("one box, open at X-50", open_at((-50.0, 50.0), -50.0)),
    ] {
        refused_for_the_holder(what, &job(facets));
    }
}

/// #9286: a box with no face at its two ends stands open at its top and at its
/// bottom in the frame of Setup2. No surface is in its columns, only the walls
/// round them, and the material is there all the same.
#[test]
fn a_holder_in_a_declared_model_open_at_both_ends_holds_the_post() {
    let mut tube = boxes(&[(-50.0, 50.0)], 30.0);
    tube.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.x - f.a.x).abs() > 1e-9));
    assert_eq!(tube.len(), 8, "a box without its two ends");
    refused_for_the_holder("one box, open at X-50 and at X50", &job(tube));
}

/// `facets` with a copy of each one the other way round: beside it, or in a
/// second block.
fn two_sided(facets: &[Triangle], beside: bool) -> Vec<Triangle> {
    let back = |f: &Triangle| Triangle::new(f.a, f.c, f.b);
    if beside { facets.iter().flat_map(|f| [*f, back(f)]).collect() } else { facets.iter().copied().chain(facets.iter().map(back)).collect() }
}

/// `facets` without each one that has all its corners where `gone` says.
fn without(mut facets: Vec<Triangle>, gone: impl Fn(Point3) -> bool) -> Vec<Triangle> {
    facets.retain(|f| ![f.a, f.b, f.c].into_iter().all(&gone));
    facets
}

/// Models with two opposite faces at one place. Each fills the channel, and each
/// was refused before the shells were read one by one.
#[test]
fn a_holder_in_a_declared_model_with_opposite_faces_holds_the_post() {
    let one = || boxes(&[(-50.0, 50.0)], 30.0);
    let three = || boxes(&[(-50.0, -20.0), (-20.0, 20.0), (20.0, 50.0)], 30.0);
    let four = || boxes(&[(-50.0, -20.0), (-20.0, 0.0), (0.0, 20.0), (20.0, 50.0)], 30.0);
    let end = |p: Point3| (p.x.abs() - 50.0).abs() < 1e-9;
    // Each end of the box is there as it is, and the other way round.
    let mut sheets = one();
    let is_end = |f: &Triangle| [f.b, f.c].iter().all(|p| (p.x - f.a.x).abs() < 1e-9);
    sheets.extend(one().iter().filter(|f| is_end(f)).map(|f| Triangle::new(f.a, f.c, f.b)));
    assert_eq!(sheets.len(), 16, "two facets for each end");
    // One facet of the side at Y-20.
    let torn = |mut b: Vec<Triangle>| {
        let side = b.iter().position(|f| [f.a, f.b, f.c].iter().all(|p| (p.y + 20.0).abs() < 1e-9)).expect("a side");
        b.remove(side);
        b
    };
    let plugged = |plug: Vec<Triangle>| [boxes(&[(-50.0, -20.0), (20.0, 50.0)], 30.0), two_sided(&plug, true)].concat();
    let plug = || boxes(&[(-20.0, 20.0)], 30.0);
    // The mirror image of a box has its facets cut along the other diagonals.
    let mirror = |p: Point3| Point3::new(-p.x, p.y, p.z);
    let front = |p: Point3| (p.y + 20.0).abs() < 1e-9;
    let mut other_cut = without(one(), front);
    other_cut.extend(without(one(), front).iter().map(|f| Triangle::new(mirror(f.a), mirror(f.b), mirror(f.c))));
    let no_sides = without(without(one(), front), |p| (p.y - 20.0).abs() < 1e-9);
    assert_eq!(no_sides.len(), 8, "a box without its two sides");
    for (what, facets) in [
        ("three boxes that touch, without the outer ends", without(three(), end)),
        ("four boxes that touch, without the outer ends", without(four(), end)),
        ("one box, and a sheet the other way round on each end", sheets),
        ("three boxes that touch, two-sided", two_sided(&three(), true)),
        ("two legs and a two-sided plug", plugged(plug())),
        ("two legs and a torn two-sided plug", plugged(torn(plug()))),
        ("a torn box, each facet beside its copy", two_sided(&torn(one()), true)),
        ("a torn box, the copies in a second block", two_sided(&torn(one()), false)),
        ("a box without its sides at Y, two-sided", two_sided(&no_sides, true)),
        ("a box without its side at Y-20, the copy cut the other way", other_cut),
    ] {
        refused_for_the_holder(what, &job(facets));
    }
}

/// #9293: bodies with no face at their two ends. However they are wound and
/// wherever they meet, the model is not closed and reads as a solid block, and the
/// path says so.
#[test]
fn a_holder_in_a_declared_model_that_is_not_closed_holds_the_post_by_name() {
    let tube = |y: (f64, f64), z: (f64, f64)| {
        let b = cube(Point3::new(-50.0, y.0, z.0), Point3::new(50.0, y.1, z.1)).facets.to_vec();
        without(without(b, |p| (p.x - 50.0).abs() < 1e-9), |p| (p.x + 50.0).abs() < 1e-9)
    };
    let inside_out = |b: Vec<Triangle>| b.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect::<Vec<_>>();
    let (first, second) = (|| tube((-20.0, 20.0), (0.0, 30.0)), || tube((-20.0, 20.0), (5.0, 30.0)));
    // The copy is cut along the other diagonals.
    let mirror = |p: Point3| Point3::new(-p.x, p.y, p.z);
    let other_cut = || first().iter().map(|f| Triangle::new(mirror(f.a), mirror(f.b), mirror(f.c))).collect::<Vec<_>>();
    // Inside the carried block, with the edge at Y15 Z25 in common.
    let closed = cube(Point3::new(-50.0, 15.0, 25.0), Point3::new(50.0, 20.0, 30.0)).facets.to_vec();
    for (what, facets) in [
        ("two that overlap, both out", [first(), second()].concat()),
        ("two that overlap, the second in", [first(), inside_out(second())].concat()),
        ("two that overlap, the first in", [inside_out(first()), second()].concat()),
        ("one, two-sided", two_sided(&first(), true)),
        ("two, two-sided, with one edge in common", [two_sided(&first(), true), two_sided(&tube((-20.0, 19.9), (0.0, 29.9)), true)].concat()),
        ("one, the copy cut the other way", [first(), other_cut()].concat()),
        ("one, two-sided, with an edge of a closed box", [two_sided(&tube((-20.0, 15.0), (0.0, 25.0)), true), closed].concat()),
    ] {
        let d = job(facets);
        refused_for_the_holder(what, &d);
        let said = notes(&d);
        assert!(said.len() == 1 && said[0].contains("is not a closed mesh"), "{what}: {said:?}");
    }
}

/// #9212: the disc is in a pattern folder, and copy 2 is 8 mm along Y-. The declared model is
/// the channel and a plug that is only under that copy. The grid is read, not the post: the
/// hops at the first place are refused already.
#[test]
fn a_body_of_a_declared_model_is_read_where_a_copy_has_it() {
    let with = |x: (f64, f64)| [channel_mesh().facets.to_vec(), cube(Point3::new(x.0, -20.0, 0.0), Point3::new(x.1, 10.0, 30.0)).facets.to_vec()].concat();
    let (plug, in_a_leg) = (|| with((-35.0, 35.0)), || with((-45.0, -25.0)));
    let mut torn = plug();
    torn.pop();
    for (what, facets, on, top) in [
        ("the plug, copy 2 on", plug(), true, 35.0),
        ("the plug, copy 2 off", plug(), false, -5.0),
        ("the second body in a leg", in_a_leg(), true, -5.0),
        ("the plug with one facet missing, copy 2 on", torn, true, 35.0),
    ] {
        let mut d = job(facets);
        let w = &d.world;
        let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 8.0 };
        d.history.execute(w, CreatePatternFolder::new(w, &kind, Default::default(), &["Disc".to_owned()]).expect("folder"));
        if !on {
            let key = folder_of_member(w, "Disc").expect("a folder").0;
            d.history.execute(w, SetPatternInstanceEnabled::new(w, &key, 2, false).expect("copy 2"));
        }
        let left = rest::prior_plan(&d.world, "Disc", Some("Setup2"), 3.0).expect("readable").expect("a plan").simulate().expect("left");
        let at = left.top_at(left.col(Point2::new(12.0, 15.0)).expect("on the grid"));
        assert!((at - top).abs() < 1e-6, "{what}: Z{at}, not Z{top}");
    }
}

/// The same open channel, as one shell, as two legs on a floor, and as five boxes
/// that share whole faces (#9308): the holder is in air, as with nothing declared.
#[test]
fn a_declared_model_with_the_same_channel_names_no_holder() {
    let mut parts = boxes(&[(-50.0, -20.0), (20.0, 50.0)], 30.0);
    parts.extend(boxes(&[(-20.0, 20.0)], 10.0));
    let block = |x: (f64, f64), z: (f64, f64)| cube(Point3::new(x.0, -20.0, z.0), Point3::new(x.1, 20.0, z.1)).facets.to_vec();
    let five = [block((-50.0, -20.0), (0.0, 10.0)), block((-50.0, -20.0), (10.0, 30.0)), block((-20.0, 20.0), (0.0, 10.0)),
        block((20.0, 50.0), (0.0, 10.0)), block((20.0, 50.0), (10.0, 30.0))].concat();
    for (what, facets) in [("one shell", channel_mesh().facets.to_vec()), ("three shells", parts), ("five boxes", five)] {
        let d = job(facets);
        let (feed, warns, _) = d.verdict();
        assert!(!feed, "{what}: {warns:?}");
        assert_eq!(notes(&d), Vec::<String>::new(), "{what}");
    }
}

/// The carried stock is a box, which is convex, and Setup1 cut it through. The
/// declared model goes 20 mm deeper there. A small scrap that is not closed, far
/// from the disc, does not take the refusal away.
#[test]
fn a_far_open_scrap_does_not_release_a_holder_under_a_carried_box() {
    let block = |x: (f64, f64), y: (f64, f64), z: (f64, f64)| cube(Point3::new(x.0, y.0, z.0), Point3::new(x.1, y.1, z.1)).facets.to_vec();
    let sides = without(block((-50.0, 50.0), (-20.0, 40.0), (0.0, 30.0)), |p| (p.x - 50.0).abs() < 1e-9);
    let sides = without(sides, |p| (p.x + 50.0).abs() < 1e-9);
    assert_eq!(sides.len(), 8, "a block without its sides at X");
    let low = |y: (f64, f64)| block((-45.0, 45.0), y, (2.0, 30.0));
    let filled = [two_sided(&sides, true), low((0.0, 20.0)), low((36.0, 39.0))].concat();
    let mut scrap = block((40.0, 44.0), (-15.0, -12.0), (5.0, 8.0));
    let front = scrap.iter().position(|f| [f.a, f.b, f.c].iter().all(|p| (p.y + 15.0).abs() < 1e-9)).expect("a side");
    scrap.remove(front);
    for (what, facets) in [("without the scrap", filled.clone()), ("with the scrap", [filled, scrap].concat())] {
        let mut d = side_on(Some(40.0));
        declare(&mut d, facets);
        disc(&mut d);
        refused_for_the_holder(what, &d);
    }
}
