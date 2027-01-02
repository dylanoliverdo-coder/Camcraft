//! #9489: a small contact is found from its own edges, wherever it stands and however
//! narrow it is. A lattice of 0.25 mm stepped over it, and the jaw passed with no word.
//! Provenance: our own fixtures; the class is that of the pre-reads of #9489.

use super::super::own_stock::{VISE, hold, own};
use super::grip_material::{mesh_from, mesh_stock, placed_block, polar_prism};
use super::*;

/// The one word on `fixture` has `words`, and nothing holds the post.
fn one(j: &(World, History), fixture: &str, words: &str, case: &str) {
    let all = seat_check::findings(&j.0);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == fixture && said[0].what.contains(words), "{case}: {words}: {all:?}");
    assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {all:?}");
}

/// A bar of 50 mm at the back jaw, and `front` at the other one. `shoulder`: a wide
/// body that ends this far behind the front jaw.
fn at_the_front(front: &[(f64, f64)], shoulder: Option<f64>) -> (World, History) {
    let p = Point3::new;
    let mut boxes = vec![(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0))];
    boxes.extend(front.iter().map(|&(lo, hi)| (p(lo, -26.86, 0.0), p(hi, 21.0, 8.0))));
    boxes.extend(shoulder.map(|back| (p(-20.0, -26.86 + back, 0.0), p(20.0, 21.0, 8.0))));
    let mut j = own(false);
    hold(&mut j, false);
    mesh_stock(&mut j, "stem", &boxes);
    j
}

#[test]
fn a_stem_says_its_width_at_every_place() {
    for wide in [0.03, 0.07, 0.2, 0.24, 0.95] {
        for lo in [0.0, 0.01, 0.02, 0.113, 7.77, -19.99] {
            let j = at_the_front(&[(lo, lo + wide)], None);
            one(&j, VISE, &format!("only {wide:.3} mm"), &format!("{lo} + {wide}"));
        }
    }
}

#[test]
fn ribs_that_a_lattice_steps_over_say_their_sum_or_hold() {
    // Between two places of the 0.25 mm lattice, all of them: 0.15 mm each.
    let ribs = |n: u32| (0..n).map(|k| 0.05 + 0.25 * f64::from(k)).map(|x| (x, x + 0.15)).collect::<Vec<_>>();
    one(&at_the_front(&ribs(5), None), VISE, "only 0.750 mm", "5 ribs");
    let j = at_the_front(&ribs(8), None);
    assert!(seat_check::findings(&j.0).is_empty(), "1.2 mm is no small grip: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_shoulder_just_behind_the_jaw_is_no_grip() {
    one(&at_the_front(&[(0.02, 0.22)], Some(0.03)), VISE, "only 0.200 mm", "40 mm wide, 0.03 mm off the jaw");
}

#[test]
fn a_flat_with_bevelled_corners_is_not_taken_for_the_line_of_a_round_bar() {
    // 0.6 mm at the jaw, 1.2 mm from 0.3 mm behind it on: a round of 1 mm fits in it.
    let p = Point3::new;
    let (outer, inner) = ([p(-0.3, -26.86, 0.0), p(0.3, -26.86, 0.0)], [p(0.6, -26.56, 0.0), p(-0.6, -26.56, 0.0)]);
    let up = |q: Point3| p(q.x, q.y, 8.0);
    let mut all: Vec<Triangle> = Vec::new();
    let ring = [outer[0], outer[1], inner[0], inner[1]];
    for k in 1..3 {
        all.push(Triangle::new(ring[0], ring[k + 1], ring[k]));
        all.push(Triangle::new(up(ring[0]), up(ring[k]), up(ring[k + 1])));
    }
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        all.extend([Triangle::new(a, b, up(b)), Triangle::new(a, up(b), up(a))]);
    }
    all.extend(cube(p(-0.6, -26.56, 0.0), p(0.6, 21.0, 8.0)).facets.iter().copied());
    all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)).facets.iter().copied());
    let mut j = own(false);
    hold(&mut j, false);
    mesh_from(&mut j, "bevelled", Mesh::from_facets(all));
    one(&j, VISE, "only 0.6", "a bevelled stem");
}

#[test]
fn a_block_that_the_jaws_hold_by_its_corners_is_no_small_rest() {
    // 60 x 30 mm at an angle, as wide over its corners as the vise is open.
    for deg in [5.0_f64, 20.0, 37.0, 45.0, 80.0] {
        let (sin, cos) = deg.to_radians().sin_cos();
        let grow = 53.72 / (60.0 * sin + 30.0 * cos);
        let to = |q: Point3| Point3::new(grow * (q.x * cos - q.y * sin), grow * (q.x * sin + q.y * cos), q.z);
        let plain = cube(Point3::new(-30.0, -15.0, 0.0), Point3::new(30.0, 15.0, 8.0));
        let mut j = own(false);
        hold(&mut j, false);
        mesh_from(&mut j, "at_an_angle", Mesh::from_facets(plain.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>()));
        assert!(seat_check::findings(&j.0).is_empty(), "{deg}: {:?}", seat_check::findings(&j.0));
    }
}

#[test]
fn a_thin_round_leg_is_not_taken_for_the_line_of_a_round_bar() {
    let p = Point3::new;
    for d in [0.25, 0.6, 0.9] {
        // A 64-gon with a flat at the front jaw.
        let flat = 0.5 * d * (std::f64::consts::PI / 64.0).cos();
        let to = |q: Point3| p(q.x, q.y - 26.86 + flat, q.z);
        let ring: Vec<(f64, f64)> = (0..64).map(|k| (2.8125 + 5.625 * f64::from(k), 0.5 * d)).collect();
        let leg = polar_prism(&ring, 0.0, 8.0);
        let mut all: Vec<Triangle> = leg.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect();
        all.extend(cube(p(-0.3 * d, -26.86 + 0.6 * d, 0.0), p(0.3 * d,21.0, 8.0)).facets.iter().copied());
        all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)).facets.iter().copied());
        let mut j = own(false);
        hold(&mut j, false);
        mesh_from(&mut j, "round_leg", Mesh::from_facets(all));
        one(&j, VISE, "the grip", &format!("{d} mm"));
    }
}

/// A closed shaft of 20 x 25 mm with a keyway 3 mm deep, `half` degrees to each side of
/// +X. The caps share each corner of the walls, so the mesh has no seam.
fn keyed_shaft(half: f64) -> Mesh {
    let at = |(deg, r): (f64, f64), z: f64| Point3::new(r * deg.to_radians().cos(), r * deg.to_radians().sin(), z);
    let round: Vec<f64> = (1..120).map(|k| 3.0 * f64::from(k)).filter(|v| *v > half + 0.5 && *v < 359.5 - half).collect();
    let mut ring = vec![(-half, 7.0), (half, 7.0), (half, 10.0)];
    ring.extend(round.iter().map(|v| (*v, 10.0)));
    ring.push((-half, 10.0));
    let (n, last) = (ring.len(), ring.len() - 1);
    // The cap: a fan from the middle to the floor of the keyway and to the round side,
    // and one more facet at each wall of the keyway.
    let o = (0.0, 0.0);
    let mut cap = vec![(o, ring[0], ring[1]), (o, ring[1], ring[3]), (ring[1], ring[2], ring[3])];
    cap.extend((3..last - 1).map(|k| (o, ring[k], ring[k + 1])));
    cap.extend([(o, ring[last - 1], ring[0]), (ring[last - 1], ring[last], ring[0])]);
    let mut t: Vec<Triangle> = Vec::new();
    for (a, b, c) in cap {
        t.push(Triangle::new(at(a, 25.0), at(b, 25.0), at(c, 25.0)));
        t.push(Triangle::new(at(a, 0.0), at(c, 0.0), at(b, 0.0)));
    }
    for k in 0..n {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        t.push(Triangle::new(at(a, 0.0), at(b, 0.0), at(b, 25.0)));
        t.push(Triangle::new(at(a, 0.0), at(b, 25.0), at(a, 25.0)));
    }
    Mesh::from_facets(t)
}

#[test]
fn a_chuck_reads_a_keyed_shaft_over_the_width_of_its_jaws() {
    // A 20 mm shaft of 25 mm with a keyway at the first jaw. A narrow one takes nothing:
    // the length is that of the other jaws, or there is no word.
    let half = 1.5;
    for (from, words) in [(24.5, Some("only 0.500 mm")), (0.0, None)] {
        let mut j = own(false);
        mesh_from(&mut j, "shaft", keyed_shaft(half));
        let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
        let a = Accessory::ThreeJawChuck(c.gripping(20.0));
        let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, from))).expect("chuck");
        j.1.execute(&j.0, cmd);
        let all = seat_check::findings(&j.0);
        assert_eq!(all.len(), usize::from(words.is_some()), "{half} {from}: {all:?}");
        assert!(all.iter().all(|f| f.level == Level::Unchecked && words.is_some_and(|w| f.what.contains(w))), "{half} {from}: {all:?}");
    }
}

#[test]
fn a_post_of_any_width_on_a_block_says_it() {
    let p = Point3::new;
    for (lo, wide) in [(0.02, 0.04), (3.33, 0.2), (-7.07, 0.9)] {
        let mut j = own(false);
        let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
        mesh_stock(&mut j, "post", &[
            (p(lo, lo, 0.0), p(lo + wide, lo + wide, 5.0)),
            (p(-9.0, -9.0, 4.0), p(9.0, 9.0, 6.0)),
        ]);
        one(&j, &name, &format!("only {wide:.3} mm"), &format!("{lo} + {wide}"));
    }
}

#[test]
fn a_small_contact_of_an_open_mesh_says_that_its_length_is_not_known() {
    // The bar and the 0.2 mm stem, with one facet of the stem's end left out: there is
    // no inside to read, and the front jaw is not passed in silence.
    let p = Point3::new;
    let mut all: Vec<Triangle> = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 8.0)).facets.to_vec();
    all.extend(cube(p(0.02, -26.86, 0.0), p(0.22, 21.0, 8.0)).facets.iter().copied());
    let at_the_top = |t: &Triangle| [t.a, t.b, t.c].iter().all(|q| q.z > 7.9 && q.x < 0.3 && q.x > 0.0);
    let gone = all.iter().position(at_the_top).expect("a facet on the stem");
    all.remove(gone);
    let mut j = own(false);
    hold(&mut j, false);
    mesh_from(&mut j, "open_stem", Mesh::from_facets(all));
    one(&j, VISE, "is not known", "an open stem");
}
