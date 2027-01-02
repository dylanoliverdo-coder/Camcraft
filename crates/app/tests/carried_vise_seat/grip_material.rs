//! #8587 review 2, the class rule: a length is read from the material inside
//! the footprint of the foot or the jaw, never from the outermost faces of the
//! section. One pin per shape. Each pin below is silent at the reviewed head
//! (65edd99a30) and says its length after the repair.
//! Provenance: our own fixtures; the probes are those of the review.

use super::super::own_stock::{VISE, hold, own, stock};
use super::*;
use camcraft_app::geometry::quat_from_axis_angle;

/// The boxes of one mesh, as the stock of a pin.
pub(super) fn mesh_stock(j: &mut (World, History), name: &str, boxes: &[(Point3, Point3)]) {
    let tris: Vec<Triangle> = boxes
        .iter()
        .flat_map(|(a, b)| cube(*a, *b).facets.iter().copied().collect::<Vec<_>>())
        .collect();
    mesh_from(j, name, Mesh::from_facets(tris));
}

/// A mesh as the stock of a pin, at the default location.
pub(super) fn mesh_from(j: &mut (World, History), name: &str, mesh: Mesh) {
    j.1.execute(&j.0, ImportModel::from_mesh(name, mesh));
    j.1.execute(
        &j.0,
        SetStock::new(&j.0, StockShape::FromModel { source: name.into() }, Location::default()).expect("stock"),
    );
}

/// A closed prism from stacked bands `(radius, z0, z1)`: side walls, a bottom
/// and a top disc, and an annulus where two bands meet at another radius.
fn polygon_bar(sides: usize, bands: &[(f64, f64, f64)]) -> Mesh {
    let ring = |r: f64, z: f64| -> Vec<Point3> {
        (0..sides)
            .map(|k| {
                let a = std::f64::consts::TAU * (k as f64) / (sides as f64);
                Point3::new(r * a.cos(), r * a.sin(), z)
            })
            .collect()
    };
    let p = Point3::new;
    let mut t: Vec<Triangle> = Vec::new();
    let first = bands.first().expect("bands").0;
    let last = bands.last().expect("bands");
    // Bottom and top discs, normals down and up.
    let (bot, top) = (ring(first, bands[0].1), ring(last.0, last.2));
    let (cb, ct) = (p(0.0, 0.0, bands[0].1), p(0.0, 0.0, last.2));
    for k in 0..sides {
        let j = (k + 1) % sides;
        t.push(Triangle::new(cb, bot[j], bot[k]));
        t.push(Triangle::new(ct, top[k], top[j]));
    }
    let mut quad = |a, b, c, d| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for (k, &(r, z0, z1)) in bands.iter().enumerate() {
        // The vertical wall of this band.
        let (lo, hi) = (ring(r, z0), ring(r, z1));
        for i in 0..sides {
            let j = (i + 1) % sides;
            quad(lo[i], lo[j], hi[j], hi[i]);
        }
        // A shoulder to the next band: it faces up where the bar narrows and
        // down where it widens, which the ring order below gives by itself.
        if let Some(&(r2, _, _)) = bands.get(k + 1)
            && r2 != r
        {
            let (a, b) = (ring(r, z1), ring(r2, z1));
            for i in 0..sides {
                let j = (i + 1) % sides;
                quad(a[i], a[j], b[j], b[i]);
            }
        }
    }
    Mesh::from_facets(t)
}

/// A closed prism from a star-shaped ring `(angle in degrees, radius)`: the
/// bottom and top fans from the centre and the side walls between neighbours.
/// A fan triangle at a radial wall (two ring points at one angle) is a sliver
/// of no area and is left out; the wall itself stands.
pub(super) fn polar_prism(ring: &[(f64, f64)], z0: f64, z1: f64) -> Mesh {
    let p = Point3::new;
    let pt = |deg: f64, r: f64, z: f64| p(r * deg.to_radians().cos(), r * deg.to_radians().sin(), z);
    let n = ring.len();
    let bot: Vec<Point3> = ring.iter().map(|&(d, r)| pt(d, r, z0)).collect();
    let top: Vec<Point3> = ring.iter().map(|&(d, r)| pt(d, r, z1)).collect();
    let (cb, ct) = (p(0.0, 0.0, z0), p(0.0, 0.0, z1));
    let mut t: Vec<Triangle> = Vec::new();
    for k in 0..n {
        let j = (k + 1) % n;
        let apart = (ring[k].0 - ring[j].0).rem_euclid(360.0).min((ring[j].0 - ring[k].0).rem_euclid(360.0));
        if apart > 1e-6 {
            t.push(Triangle::new(cb, bot[j], bot[k]));
            t.push(Triangle::new(ct, top[k], top[j]));
        }
        t.push(Triangle::new(bot[k], bot[j], top[j]));
        t.push(Triangle::new(bot[k], top[j], top[k]));
    }
    Mesh::from_facets(t)
}

/// A block at `to`, in a world with no declared setup.
pub(super) fn placed_block(j: &mut (World, History), to: Location) -> String {
    let cmd = InsertAccessory::new(&j.0, &block(20.0), None, AccessoryPlacement::At(to)).expect("block");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    name
}

fn turned_at(x: f64) -> Location {
    Location { pos: Point3::new(x, 0.0, -20.0), rot: quat_from_axis_angle(2, std::f64::consts::FRAC_PI_4) }
}

#[test]
fn a_foot_over_a_turned_diamond_reads_the_material_under_it() {
    // Review 2, BLOCKER 1: the section of the raw block reaches far past the
    // foot, so the outermost faces read the foot as fully covered. The material
    // under the rotated foot is only the corner strip of the block edge: the foot goes
    // 0.5 mm over the edge with its corner, so each side of it has 0.5 x 1.4142 mm.
    let mut j = own(false);
    let name = placed_block(&mut j, turned_at(45.642));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.707 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_round_stock_under_a_rotated_foot_reads_the_film_inside_the_circle() {
    // Review 2, BLOCKER 1 on round stock (#9505 row 4): the circle's extent is
    // the same in every frame, so the foot always reads as fully covered. The
    // material under the rotated foot is only the film inside the circle.
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 60.0, height: 29.0 }, 0.0);
    let name = placed_block(&mut j, turned_at(43.642));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.699 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn two_rails_with_a_web_read_the_rail_under_the_foot() {
    // Review 2, BLOCKER 1: two rails with a web above the contact band. The
    // section spans both rails, but the foot stands 0.5 mm over one rail.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "rails", &[
        (p(-32.0, -26.0, 0.0), p(32.0, -10.0, 29.0)),
        (p(-32.0, 10.0, 0.0), p(32.0, 26.0, 29.0)),
        (p(-32.0, -10.5, 28.0), p(32.0, 10.5, 29.0)),
    ]);
    let name = placed_block(&mut j, at(0.0, -0.5, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn an_l_billet_reads_the_strip_under_the_foot() {
    // Review 2, BLOCKER 1 (#9505 row 3): the L of the billet reaches past the
    // foot in two directions, but the foot stands 0.5 mm over one leg of it.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "billet", &[
        (p(-32.0, -26.86, 0.0), p(32.0, 0.0, 29.0)),
        (p(-32.0, -0.5, 0.0), p(0.0, 26.86, 29.0)),
    ]);
    let name = placed_block(&mut j, at(15.0, 9.5, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_tube_rim_reads_the_wall_under_the_foot() {
    // Review 2, BLOCKER 1: the rim of a tube spans 60 mm, but the foot stands
    // over one wall of it, 0.5 mm thick.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "tube", &[
        (p(29.5, -24.0, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(-29.5, 24.0, 29.0)),
        (p(-30.0, 23.5, 0.0), p(30.0, 24.0, 29.0)),
        (p(-30.0, -24.0, 0.0), p(30.0, -23.5, 29.0)),
    ]);
    let name = placed_block(&mut j, at(20.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_bridge_between_the_jaws_says_the_sum_of_its_legs() {
    // Review 2, BLOCKER 2: a bridge with two legs stands in the vise. The
    // outermost faces span 101 mm, but only the two legs, 0.5 mm each, are
    // really between the jaws. The gap between the legs is air.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "bridge", &[
        (p(50.0, -26.86, 0.0), p(50.5, 26.86, 80.0)),
        (p(-50.5, -26.86, 0.0), p(-50.0, 26.86, 80.0)),
        (p(-50.5, -26.86, 75.0), p(50.5, 26.86, 80.0)),
    ]);
    hold(&mut j, false);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 1.000 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_grooved_bar_in_a_chuck_says_the_films_at_both_jaw_bands() {
    // Review 2, SHOULD-FIX 1: a bar with a neck between two full bands. The
    // min and max of the section read one 10 mm grip; the jaws really hold
    // only the two 0.5 mm films at the ends of the jaw band.
    let mut j = own(false);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", polygon_bar(120, &[(10.0, 70.0, 80.0), (7.0, 80.0, 89.0), (10.0, 89.0, 89.5)])));
    j.1.execute(
        &j.0,
        SetStock::new(&j.0, StockShape::FromModel { source: "billet".into() }, Location::default()).expect("stock"),
    );
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(20.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 1.000 mm") && said[0].what.contains("in its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_second_block_is_hushed_when_another_block_carries_more() {
    // Review 2, SHOULD-FIX 2: two blocks at the same height carry the stock.
    // One carries 20 mm of it, the other 0.5 mm. The small one says nothing:
    // another block at the same height carries more than the small limit.
    let mut j = own(false);
    placed_block(&mut j, at(0.0, 0.0, -20.0));
    placed_block(&mut j, at(41.5, 0.0, -20.0));
    assert!(seat_check::findings(&j.0).is_empty(), "{:?}", seat_check::findings(&j.0));
}

#[test]
fn a_comb_of_ribs_reads_the_ribs_and_not_the_air_between_them() {
    // #9489 pre-read: six ribs of 0.15 mm with 0.1 mm of air between them. A lattice of
    // 0.25 mm, wider than the gaps, read one run of 1.4 mm and said nothing. The bridge
    // over the jaws joins the ribs.
    let mut j = own(false);
    let p = Point3::new;
    let mut boxes: Vec<(Point3, Point3)> = (0..6)
        .map(|k| {
            let x = -12.5 + 0.25 * f64::from(k);
            (p(x - 0.075, -26.86, 0.0), p(x + 0.075, 26.86, 80.0))
        })
        .collect();
    boxes.push((p(-13.0, -26.86, 75.0), p(-11.0, 26.86, 80.0)));
    mesh_stock(&mut j, "ribs", &boxes);
    hold(&mut j, false);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == VISE && said[0].what.contains("only 0.900 mm") && said[0].what.contains("between its jaws"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn two_rails_over_each_edge_of_a_block_sum_their_grip() {
    // #9489 point A of the pre-read of 3b419788 (comment 8151541691): two rails
    // with a web above the contact band, each 0.3 mm over an edge of one 20 mm
    // block. The rails end at y = -9.7 and start at y = 9.7, the block is at
    // y = 0. The true contact is 0.6 mm (2 x 0.3), but `on_feet` read the
    // extent from the first start to the last end: the air between the two
    // runs on the one foot counted as held stock, and no finding came. The runs
    // are summed now, as `jaw_span` sums them.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "rails", &[
        (p(-32.0, -26.0, 0.0), p(32.0, -9.7, 29.0)),
        (p(-32.0, 9.7, 0.0), p(32.0, 26.0, 29.0)),
        (p(-32.0, -10.2, 28.0), p(32.0, 10.2, 29.0)),
    ]);
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.600 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_tongue_between_two_across_samples_says_its_length() {
    // #9489 point C of comment 8151541691: a tongue 2 mm wide (y 0.2 to 2.2) that goes
    // 0.5 mm over the edge of a 20 mm block. It was between two places of the scan over
    // the width, and nothing was said.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "tongue", &[(p(9.5, 0.2, 0.0), p(10.5, 2.2, 29.0))]);
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.500 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}

#[test]
fn a_post_between_two_across_samples_is_read_when_both_scans_miss() {
    // #9489 point D of comment 8153578821: a plate on one square post of 0.9 mm, over the
    // middle of a 20 mm block. It was between the places of both scans, and nothing was
    // said.
    let mut j = own(false);
    let p = Point3::new;
    mesh_stock(&mut j, "post", &[
        (p(0.2, 0.2, 0.0), p(1.1, 1.1, 5.0)),
        (p(-4.0, -4.0, 5.0), p(5.0, 5.0, 6.0)),
    ]);
    let name = placed_block(&mut j, at(0.0, 0.0, -20.0));
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == name && said[0].what.contains("only 0.900 mm") && said[0].what.contains("on it"), "{:?}", seat_check::findings(&j.0));
    assert!(of(&j.0, Level::Hold).is_empty(), "a warning, not a hold: {:?}", seat_check::findings(&j.0));
}
