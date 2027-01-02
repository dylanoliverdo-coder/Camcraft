//! #9489, early read 8284216596 and review 6583535179: a stock that its columns read as more
//! pieces. Where a jaw stands, the piece with the part says, as on `main`; the small grip reads
//! a closed surface that is one body whole, so a rib that is thinner than a column is no scrap.
//! Provenance: our own fixtures; the holds are those that `main` gives for the same job.

use super::*;

/// A prism over `ring`, counter-clockwise: one closed surface, whose caps are cut by ears.
fn prism(ring: &[(f64, f64)]) -> Mesh {
    let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    let mut t = Vec::new();
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        t.extend([Triangle::new(p(a, 0.0), p(b, 0.0), p(b, TALL)), Triangle::new(p(a, 0.0), p(b, TALL), p(a, TALL))]);
    }
    let mut left = ring.to_vec();
    while left.len() > 2 {
        let n = left.len();
        let corners = |k: usize| (left[(k + n - 1) % n], left[k], left[(k + 1) % n]);
        let is_ear = |k: &usize| {
            let (a, b, c) = corners(*k);
            let out = |q: &(f64, f64)| [a, b, c].contains(q) || cross(a, b, *q) < 0.0 || cross(b, c, *q) < 0.0 || cross(c, a, *q) < 0.0;
            cross(a, b, c) > 0.0 && left.iter().all(out)
        };
        let ear = (0..n).find(is_ear).expect("an ear");
        let (a, b, c) = corners(ear);
        t.extend([Triangle::new(p(a, TALL), p(b, TALL), p(c, TALL)), Triangle::new(p(a, 0.0), p(c, 0.0), p(b, 0.0))]);
        left.remove(ear);
    }
    Mesh::from_facets(t)
}

/// A bar of 30 x 40 mm with a rib at its front, `tall`, for each of `ribs` (from, to along X).
fn ribbed(ribs: &[(f64, f64)], tall: f64) -> Mesh {
    let mut ring = vec![(-15.0, -20.0)];
    for &(lo, hi) in ribs {
        ring.extend([(lo, -20.0), (lo, -20.0 - tall), (hi, -20.0 - tall), (hi, -20.0)]);
    }
    ring.extend([(15.0, -20.0), (15.0, 20.0), (-15.0, 20.0)]);
    prism(&ring)
}

/// What the seat check says of `mesh` with a part of 20 mm in its middle, in a vise that is
/// closed on all of it. All of them are turned by `deg` about Z.
fn said(mesh: &Mesh, deg: f64) -> Vec<(Level, String)> {
    let ys = || mesh.facets.iter().flat_map(|t| [t.a.y, t.b.y, t.c.y]);
    let (front, back) = (ys().fold(f64::INFINITY, f64::min), ys().fold(f64::NEG_INFINITY, f64::max));
    let (world, mut h) = (new_world(), History::default());
    let part = cube(Point3::new(-10.0, -10.0, 4.0), Point3::new(10.0, 10.0, 25.0));
    h.execute(&world, ImportModel::from_mesh("part", turned(&part, deg, 0.0)));
    h.execute(&world, ImportModel::from_mesh("billet", turned(mesh, deg, 0.0)));
    h.execute(&world, SetStock::new(&world, model_stock(), Location::default()).expect("stock"));
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(back - front);
    let (sin, cos) = deg.to_radians().sin_cos();
    let to = Location { pos: Point3::new(-back * sin, back * cos, 0.0), rot: quat_from_axis_angle(2, deg.to_radians()) };
    h.execute(&world, InsertVise::new(&world, &p, None, VisePlacement::At(to)).expect("vise"));
    seat_check::findings(&world).into_iter().map(|f| (f.level, f.what)).collect()
}

/// Each row: the stock, the turn, and how far off it `main` says that a jaw stands.
fn held_as_on_main(rows: &[(String, Mesh, f64, &str)]) {
    let mut wrong = Vec::new();
    for (case, mesh, deg, off) in rows {
        let all = said(mesh, *deg);
        if all != [(Level::Hold, format!("a jaw stands {off} mm off the stock"))] {
            wrong.push(format!("{case} at {deg}: {all:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_jaw_on_a_block_that_shares_only_an_edge_holds_the_post() {
    // 3A. No steel joins the two, and the facets share corners. The part is in the other one.
    let p = Point3::new;
    let mut all = cube(p(-15.0, -20.0, 0.0), p(15.0, 20.0, TALL)).facets.to_vec();
    all.extend(cube(p(15.0, -26.0, 0.0), p(20.0, -20.0, 6.0)).facets.iter().copied());
    let pinch = Mesh::from_facets(all);
    held_as_on_main(&[0.0, 30.0].map(|deg| ("edge".into(), pinch.clone(), deg, "6.000")));
}

#[test]
fn a_jaw_on_a_lug_that_hangs_on_a_foil_holds_the_post() {
    // 3B. One closed surface: the lug is 2 mm off the block, on a foil.
    let lug = |foil: f64| {
        prism(&[
            (-30.0, -20.0), (0.0, -20.0), (0.0, -22.0), (-2.5, -22.0), (-2.5, -26.0), (2.5, -26.0),
            (2.5, -22.0), (foil, -22.0), (foil, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0),
        ])
    };
    let rows = [(0.005, 0.0, "6.000"), (0.005, 45.0, "5.533"), (0.05, 30.0, "6.000"), (0.1, 30.0, "5.406"), (0.3, 30.0, "4.587")];
    held_as_on_main(&rows.map(|(foil, deg, off)| (format!("foil {foil}"), lug(foil), deg, off)));
}

#[test]
fn a_jaw_on_thin_ribs_that_no_column_joins_holds_the_post() {
    // 3C.
    let two = || ribbed(&[(-4.0, -3.7), (5.0, 5.3)], 6.0);
    held_as_on_main(&[(30.0, "5.427"), (45.0, "5.256"), (73.0, "5.073")].map(|(deg, off)| ("two ribs".into(), two(), deg, off)));
}

#[test]
fn a_thin_rib_of_one_body_is_no_scrap_for_the_small_grip_at_any_turn() {
    // Review 6583535179. Ribs of 0.38 mm, 12 of them: 4.56 mm of steel contact. Two lands of
    // 0.798 and 0.45 mm: 1.248 mm. Each is over the limit of 1.0 mm, and no small grip. Where
    // the columns join the wider land only, the other one counts too.
    let twelve: Vec<(f64, f64)> = (0..12).map(|k| -12.0 + 2.1 * f64::from(k)).map(|x| (x, x + 0.38)).collect();
    let (mut wrong, mut free) = (Vec::new(), 0);
    for deg in [0.0, 11.4, 30.0, 45.0, 73.0, 210.4] {
        for tall in [2.0, 6.0] {
            for (case, ribs) in [("12 ribs of 0.38", &twelve[..]), ("two lands", &[(-4.0, -3.202), (5.0, 5.45)])] {
                let all = said(&ribbed(ribs, tall), deg);
                free += usize::from(all.is_empty());
                if all.iter().any(|(_, w)| w.contains("to hold the part")) {
                    wrong.push(format!("{case}, {tall} tall, turned {deg}: {all:?}"));
                }
            }
            // Two of 0.3 mm are a small grip of 0.6 mm, or held where no column has them.
            let all = said(&ribbed(&[(-4.0, -3.7), (5.0, 5.3)], tall), deg);
            let right = |(level, w): &(Level, String)| match level {
                Level::Hold => w.starts_with("a jaw stands ") && w.ends_with(" mm off the stock"),
                _ => w.contains("only 0.600 mm"),
            };
            if all.len() != 1 || !right(&all[0]) {
                wrong.push(format!("two ribs of 0.3, {tall} tall, turned {deg}: {all:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(free >= 8, "only {free} jobs have no word: the rows say nothing of the small grip");
}
