//! #9489, pre-read 8281021248: right jobs that got a needless word on a small grip. Each row
//! of it goes through the real check: a cut block on its corners in a vise, a round bar that
//! lies on a wide plate or block, and round bars of a model that are small or lie.
//! Provenance: our own fixtures; the numbers are those of the pre-read.

use super::super::own_stock::own;
use super::grip_material::{mesh_from, polar_prism};
use super::grip_sources::{lying, model_stock, round_ring, turned};
use super::*;
use camcraft_app::geometry::quat_from_axis_angle;

#[path = "grip_needless_jobs.rs"]
mod jobs;
#[path = "grip_one_body.rs"]
mod one_body;

/// The height of each stock in a vise here, mm.
const TALL: f64 = 29.0;

/// `mesh` in a vise that closes on it; `cut`: the setup before faced it with a cutter of this
/// diameter. `None`: the program refuses the job.
fn in_a_vise(mesh: &Mesh, cut: Option<f64>) -> Option<World> {
    let (world, mut h) = if cut.is_some() { bare(None, Some(AlignPreset::FlipX), RAW) } else { own(false) };
    h.execute(&world, ImportModel::from_mesh("billet", mesh.clone()));
    if cut.is_some() {
        activate(&world, &mut h, "Setup1");
    }
    h.execute(&world, SetStock::new(&world, model_stock(), Location::default()).ok()?);
    if let Some(d) = cut {
        let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t)?;
        (tool.diameter, tool.shank_d) = (d, tool.shank_d.min(d));
        h.execute(&world, AddTool::new(&world, "Cutter", tool).ok()?);
        let mut p = face(TALL - 0.4);
        if let OpParams::Face { stepover, .. } = &mut p {
            *stepover = 0.6 * d;
        }
        h.execute(&world, CreateOperation::new(&world, "Top", "Cutter", SrcRef::Stock, p).ok()?);
        h.execute(&world, GenerateOperation::new(&world, "Top").ok()?);
        activate(&world, &mut h, "Setup2");
    }
    let p = vise::size("125 mm")?.half_open();
    h.execute(&world, InsertVise::new(&world, &p, cut.map(|_| "Setup2"), VisePlacement::FitStock).ok()?);
    Some(world)
}

/// What the seat check says of a small grip, in words.
fn small(world: &World) -> Vec<String> {
    seat_check::findings(world).into_iter().map(|f| f.what).filter(|w| w.contains("to hold the part")).collect()
}

/// Collects the rows with a needless word.
fn needless(out: &mut Vec<String>, case: &str, world: Option<World>) {
    let world = world.unwrap_or_else(|| panic!("{case}: refused"));
    let said = small(&world);
    println!("ROW {case}: {said:?}");
    if !said.is_empty() {
        out.push(format!("{case}: {said:?}"));
    }
}

fn on_corners(w: f64, h: f64, deg: f64) -> Mesh {
    turned(&cube(Point3::new(-0.5 * w, -0.5 * h, 0.0), Point3::new(0.5 * w, 0.5 * h, TALL)), deg, 0.0)
}

#[test]
fn a_cut_block_on_its_corners_is_no_small_grip_with_any_cutter() {
    // By hand: each corner of 90 degrees is at least 0.04 mm wide 0.02 mm behind its tip, and it
    // touches in a line. (w, h, degrees, cutter.)
    let rows = [(30.0, 16.0, 40.0, 1.0), (28.0, 16.0, 45.0, 2.0), (42.0, 26.0, 35.0, 3.0), (32.0, 20.0, 45.0, 4.0), (48.0, 36.0, 45.0, 6.0), (50.0, 16.0, 25.0, 10.0)];
    let mut wrong = Vec::new();
    for (w, h, deg, cutter) in rows {
        needless(&mut wrong, &format!("1A {w} x {h} at {deg}, cutter {cutter}"), in_a_vise(&on_corners(w, h, deg), Some(cutter)));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A 12 x 12 in plate with its middle at X 0, Y 0 and its top at Z 0.
fn on_a_plate(j: &mut (World, History)) {
    let params = plate::preset("12 x 12 in").expect("preset").params();
    j.1.execute(&j.0, InsertPlate::new(&j.0, &params, None, PlatePlacement::At(at(-152.4, -152.4, 0.0))).expect("plate"));
}

/// A square block of `side` with its middle at X 0, Y 0 and its top at Z 0.
fn on_a_block(j: &mut (World, History), side: f64) {
    let a = Accessory::Block { length: side, width: side, height: 20.0 };
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, -20.0))).expect("block"));
}

/// A round bar of `d` that lies along X from `x0` over `long`, its lowest line at Z 0.
fn lay_bar(j: &mut (World, History), d: f64, x0: f64, long: f64) {
    let to = Location { pos: Point3::new(x0, 0.0, 0.5 * d), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    j.1.execute(&j.0, SetStock::new(&j.0, StockShape::Cylinder { diameter: d, height: long }, to).expect("stock"));
}

/// `ring` as a bar that lies along X from `x0` over `long`, `up` over Z 0.
fn lay_model(j: &mut (World, History), ring: &[(f64, f64)], x0: f64, long: f64, up: f64) {
    let to = |q: Point3| Point3::new(x0 + (q.x + 30.0) / 60.0 * long, q.y, q.z + up);
    let mesh = lying(ring);
    mesh_from(j, "billet", Mesh::from_facets(mesh.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>()));
}

#[test]
fn a_round_bar_that_lies_on_a_wide_top_is_no_small_grip() {
    // By hand: each bar has more than 1.0 mm of its length on the top, and touches in a line.
    let mut wrong = Vec::new();
    for (x0, long) in [(1.0, 15.0), (145.0, 60.0)] {
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, long);
        on_a_plate(&mut j);
        needless(&mut wrong, &format!("1B plate, bar 10 mm, {long} long from X {x0}"), Some(j.0));
    }
    for turn in [0.0, 0.5] {
        let mut j = own(false);
        lay_model(&mut j, &round_ring(25.0, 48, turn), 1.0, 15.0, 0.0);
        on_a_plate(&mut j);
        needless(&mut wrong, &format!("1B plate, model 25 mm of 48 facets turned {turn}, 15 long from X 1"), Some(j.0));
    }
    let mut j = own(false);
    lay_bar(&mut j, 10.0, 18.9, 60.0);
    on_a_block(&mut j, 40.0);
    needless(&mut wrong, "1B block of 40 mm, bar 10 mm from X 18.9", Some(j.0));
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_small_round_model_in_a_vise_is_no_small_grip() {
    // 0.5: a flat is at each jaw. (d, facets, cutter; no cutter: the setup's own stock.)
    let rows = [(2.0, 12, None), (2.0, 16, None), (2.2, 12, Some(16.0)), (2.2, 16, Some(16.0)), (2.2, 24, Some(16.0)), (3.0, 12, Some(16.0)), (3.0, 12, Some(10.0))];
    let mut wrong = Vec::new();
    for (d, n, cutter) in rows {
        needless(&mut wrong, &format!("1C vise, model {d} mm of {n} facets, cutter {cutter:?}"), in_a_vise(&polar_prism(&round_ring(d, n, 0.5), 0.0, TALL), cutter));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_round_model_that_lies_a_part_of_a_film_over_a_block_is_no_small_grip() {
    let mut wrong = Vec::new();
    for (d, n) in [(20.0, 64), (40.0, 90), (10.0, 48)] {
        for turn in [0.52, 0.48] {
            let mut j = own(false);
            lay_model(&mut j, &round_ring(d, n, turn), -30.0, 60.0, 0.019);
            on_a_block(&mut j, 20.0);
            needless(&mut wrong, &format!("1C block, model {d} mm of {n} facets turned {turn}, 0.019 over it"), Some(j.0));
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_short_bar_is_no_small_grip_at_any_place_of_a_wide_top() {
    // Review 6583535179, BLOCKER: all 15 mm of the bar are on the top. It lay between two places.
    let mut wrong = Vec::new();
    for k in -7..=7 {
        let x0 = 2.0 * f64::from(k);
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, 15.0);
        on_a_block(&mut j, 300.0);
        needless(&mut wrong, &format!("bar 10 mm, 15 long from X {x0}, top of 300"), Some(j.0));
    }
    // It reaches over the edge of a block of 80 mm by 2 mm only, and by 13 mm.
    for x0 in [38.0, 27.0, -53.0, -42.0] {
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, 15.0);
        on_a_block(&mut j, 80.0);
        needless(&mut wrong, &format!("bar 10 mm, 15 long from X {x0}, top of 80"), Some(j.0));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A prism of one closed surface from `outline`, whose corners go round its middle 0, `mid`.
fn of_outline(outline: &[(f64, f64)], mid: f64) -> Mesh {
    let mut ring: Vec<(f64, f64)> = outline.iter().map(|&(x, y)| ((y - mid).atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y - mid))).collect();
    ring.sort_by(|a, b| a.0.total_cmp(&b.0));
    turned(&polar_prism(&ring, 0.0, TALL), 0.0, mid)
}

#[test]
fn of_two_small_feet_of_one_top_the_best_one_counts() {
    // Review 6583535179, NIT. A pair of parallels is one top with two feet, 18.9 mm apart. By
    // hand: a stock of 20 mm has 0.55 mm on each of them in the middle, so 0.4 and 0.7 mm here.
    for dy in [0.15, -0.15] {
        let mut j = own(false);
        mesh_from(&mut j, "billet", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, TALL)));
        let pair = Accessory::Parallels { height: 20.0, thickness: 3.0, length: 100.0, spacing: 18.9 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &pair, None, AccessoryPlacement::At(at(0.0, dy, -20.0))).expect("pair"));
        let said = small(&j.0);
        assert!(said.len() == 1 && said[0].contains("only 0.700 mm"), "{dy}: {:?}", seat_check::findings(&j.0));
    }
}
