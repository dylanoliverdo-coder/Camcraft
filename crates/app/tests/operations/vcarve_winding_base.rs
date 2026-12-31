//! #9200: the floor of a letter that goes through a part is a body of its own
//! under Bottom. The carve does not reach that body, but its top is still the
//! floor of an engraving. When it does not tell its outside, it is refused by
//! name, as a base that is wound the right way is.
//!
//! Provenance: the issue's own block, built in code; no vendor material.
//!
//! Gate map (#9200): covers app::operation::vcarve_stock,
//! app::operation::vcarve_winding.

use super::gaps::{Source, block, carves_as, off, path};
use super::*;

const OPEN: &str = "a body with an open shell";

/// A plate with the letter through it, over `base` moved to Z-35 and up.
fn over_base(base: Vec<Triangle>) -> Vec<Triangle> {
    let mut part = grid(L, -10.0, 10.0);
    part.extend(down(base, 25.0));
    part
}

/// `part` is refused with `words` for each source: the whole model, the stock
/// and a pick on its top, with a box stock and with a copy of the part.
fn refused_for_each(part: &[Triangle], words: &str, tag: &str) {
    let sources: [(&str, Source); 3] = [("whole", |_| whole()), ("stock", |_| SrcRef::Stock), ("pick", top_face)];
    for (name, source) in sources {
        for (made, (world, h)) in [("box", job(part.to_vec())), ("copy", copy_job(part.to_vec()))] {
            // The top of a copy is the land with the letter as a hole in it.
            let source = source(&world);
            refused_in(&world, h, source, carve(true, false), words, &format!("{tag}-{made}-{name}"));
        }
    }
}

/// How far `t` looks up.
fn up(t: &Triangle) -> f64 {
    (t.b - t.a).cross(t.c - t.a).z
}

/// `f` with no facet that lies on the bottom of the grid.
fn no_bottom(f: Vec<Triangle>) -> Vec<Triangle> {
    f.into_iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z > -10.0)).collect()
}

/// The first row shows that the part is an engraving.
#[test]
fn an_inward_base_under_a_letter_that_goes_through_is_refused() {
    refused_for_each(&over_base(block()), "flat floor 25.000 mm under Top", "base-right");
    let inwards = || inward(block(), &[10.0]);
    refused_for_each(&over_base(inwards()), BOTH_WAYS, "base-inward");
    refused_for_each(&over_base(no_bottom(inwards())), OPEN, "base-open");
}

/// A sloped floor closes the hole of the letter, also as a loose sheet.
#[test]
fn an_inward_sloped_floor_under_a_letter_that_goes_through_is_refused() {
    let slope = 17_f64.to_radians().tan();
    let right = || lowered(block(), |x| x * slope);
    let turned = || right().into_iter().map(|t| if up(&t) > 0.0 { Triangle::new(t.a, t.c, t.b) } else { t }).collect::<Vec<_>>();
    refused_for_each(&over_base(right()), "closes a hole of that outline", "slope-right");
    refused_for_each(&over_base(turned()), BOTH_WAYS, "slope-inward");
    let sheet = no_bottom(turned()).into_iter().filter(|t| up(t) < 0.0).collect();
    refused_for_each(&over_base(sheet), OPEN, "slope-sheet");
}

/// Two sloped floors close the hole of the letter together. The left one is a
/// closed body that is wound the right way, the right one is a loose sheet.
/// The first row shows that the two are the floor when the sheet looks up.
#[test]
fn an_inward_sheet_beside_a_right_body_under_a_letter_is_refused() {
    let slope = 17_f64.to_radians().tan();
    let wedge = |x0: f64, x1: f64| {
        let lift = |p: Point3| Point3::new(p.x, p.y, if p.z > 0.0 { -14.0 - p.x * slope } else { -40.0 });
        let cube = cube(Point3::new(x0, -11.0, -1.0), Point3::new(x1, 11.0, 1.0));
        cube.facets.iter().map(|t| Triangle::new(lift(t.a), lift(t.b), lift(t.c))).collect::<Vec<_>>()
    };
    let top = || wedge(19.5, 41.0).into_iter().filter(|t| [t.a, t.b, t.c].iter().all(|p| p.z > -39.0));
    let inwards = || top().map(|t| Triangle::new(t.a, t.c, t.b)).collect::<Vec<_>>();
    // The order of the two floors in the mesh changes nothing.
    let parts = |sheet: Vec<Triangle>| {
        let (plate, body) = (grid(L, -10.0, 10.0), wedge(-1.0, 20.5));
        [[plate.clone(), body.clone(), sheet.clone()].concat(), [plate, sheet, body].concat()]
    };
    for (i, (right, turned)) in parts(top().collect()).iter().zip(&parts(inwards())).enumerate() {
        refused_for_each(right, "closes a hole of that outline", &format!("pair-right-{i}"));
        refused_for_each(turned, OPEN, &format!("pair-inward-{i}"));
    }
}

/// The base is a solid of its own, as the STEP reader gives it.
#[test]
fn an_inward_base_that_is_its_own_solid_is_refused() {
    for source in [whole(), SrcRef::Stock] {
        let base = down(inward(block(), &[10.0]), 25.0).collect();
        let (world, h) = job_of_solids(grid(L, -10.0, 10.0), base);
        refused_in(&world, h, source, carve(true, false), BOTH_WAYS, "base-solid");
    }
}

/// No letter goes through a flat block, so a faulty base under it is no floor.
#[test]
fn a_flat_block_over_an_inward_base_carves_as_the_block_alone() {
    let inwards = || inward(block(), &[10.0]);
    for (base, tag) in [(inwards(), "inward"), (no_bottom(inwards()), "open")] {
        let mut part = block();
        part.extend(down(base, 25.0));
        carves_as(&block(), &part, tag);
    }
}

/// A pyramid under a letter has no flat top, and the letter has no hole, so it
/// is no floor. A small gap in it changes nothing: closed, its outside shows.
#[test]
fn a_gap_in_a_body_under_bottom_that_is_no_floor_changes_nothing() {
    let p = Point3::new;
    let c = [p(0.0, -10.0, -10.0), p(40.0, -10.0, -10.0), p(40.0, 10.0, -10.0), p(0.0, 10.0, -10.0)];
    let pyramid = || {
        let mut f = vec![Triangle::new(c[0], c[2], c[1]), Triangle::new(c[0], c[3], c[2])];
        f.extend((0..4).map(|i| Triangle::new(c[i], c[(i + 1) % 4], p(20.0, 0.0, 5.0))));
        f
    };
    let over = |base: Vec<Triangle>| [grid(L, 10.0, -10.0), down(base, 25.0).collect()].concat();
    let whole = |base: Vec<Triangle>, tag: &str| path(over(base), |_| whole(), tag);
    assert_eq!(whole(pyramid(), "pyramid"), whole(off(pyramid(), 0.002), "pyramid-gap"), "the same path");
}
