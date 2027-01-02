//! #8378: a setup's own stock that is a model with no exact body: its facets share no
//! corners at the seams, or one is missing. Its grid can be 0.6 mm wide, but its surface is known, so
//! the seat is judged to the same 0.02 mm: no gap is silent, and the program's own
//! fit is quiet.
//! Provenance: our own fixtures; the numbers are those of the review of PR #8459.

use super::own_stock::{Job, VISE, held_by, holds, own, stock};
use super::*;

use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::accessory::nest::{Nest, NestShape};
use camcraft_app::commands::{DeleteEntity, MoveFixture, SetStockSourceOnly};
use camcraft_app::geometry::quat_from_axis_angle;

/// The box from `a` to `b` whose front and back are cut in 2 x 2 and the other sides
/// are not: no gap in it, but the facets at the seams share no corners, as in many
/// exported files. A body that needs a closed mesh reads it from its grid.
fn seamed(a: Point3, b: Point3) -> Vec<Triangle> {
    let (lo, hi) = ([a.x, a.y, a.z], [b.x, b.y, b.z]);
    let mut t = Vec::new();
    for k in 0..3 {
        let (u, v, n) = ((k + 1) % 3, (k + 2) % 3, if k == 1 { 2 } else { 1 });
        let on = |k: usize, i: usize| if i == n { hi[k] } else { lo[k] + (hi[k] - lo[k]) * i as f64 / n as f64 };
        for (end, out) in [(lo[k], false), (hi[k], true)] {
            let p = |i: usize, j: usize| {
                let mut c = [end; 3];
                (c[u], c[v]) = (on(u, i), on(v, j));
                Point3::new(c[0], c[1], c[2])
            };
            for (i, j) in (0..n).flat_map(|i| (0..n).map(move |j| (i, j))) {
                let (q, r, s, w) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
                t.extend(if out { [Triangle::new(q, r, s), Triangle::new(q, s, w)] } else { [Triangle::new(q, s, r), Triangle::new(q, w, s)] });
            }
        }
    }
    t
}

fn blank(long: f64) -> Vec<Triangle> {
    seamed(Point3::new(-0.5 * long, -26.86, 0.0), Point3::new(0.5 * long, 26.86, 29.0))
}

/// The part in a stock of these facets, with a face at Z 28.
fn on(facets: Vec<Triangle>) -> Job {
    let mut j = own(false);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(facets)));
    stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
    j.1.execute(&j.0, SetStockSourceOnly::new(&j.0, true).expect("raw stock"));
    op(&j.0, &mut j.1, "Top", SrcRef::Stock, face(28.0));
    j
}

fn fitted(facets: Vec<Triangle>, turn: f64) -> Job {
    let mut j = on(facets);
    let p = vise::size("125 mm").expect("125 mm").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::FitStockTurned(turn)).expect("vise"));
    j
}

/// The vise moved by (`y`, `z`) from where it was fitted.
fn off(j: &mut Job, y: f64, z: f64) {
    let e = model::find_by_name(&j.0, VISE).expect("vise");
    let mut to = model::transform_of(&j.0, &e).unwrap_or_default();
    (to.pos.y, to.pos.z) = (to.pos.y + y, to.pos.z + z);
    j.1.execute(&j.0, MoveFixture::new(&j.0, VISE, to).expect("move"));
}

#[test]
fn a_gap_under_one_grid_cell_of_a_model_stock_holds_the_post() {
    for long in [250.0, 600.0] {
        let cell = {
            let j = on(blank(long));
            let held = held_stock::own(&j.0, None).expect("read").expect("own");
            assert!(!held.exact(), "{long}: the test needs a stock that is read from the grid");
            held.cell()
        };
        assert!(cell > 0.2, "{long}: {cell}");
        let j = fitted(blank(long), 0.0);
        assert!(seat_check::findings(&j.0).is_empty(), "{long}, as fitted: {:?}", seat_check::findings(&j.0));
        for (y, z, words) in [
            (0.0, -0.03, "0.030 mm over its floor"),
            (0.0, -0.2, "0.200 mm over its floor"),
            (0.0, -0.5, "0.500 mm over its floor"),
            (0.0, 0.2, "0.200 mm under the top of its floor"),
            (0.2, 0.0, "0.200 mm off the stock"),
        ] {
            let mut j = fitted(blank(long), 0.0);
            off(&mut j, y, z);
            held_by(&j, words);
            j.1.execute(&j.0, SeatFixture::new(&j.0, VISE).expect("seats"));
            assert!(seat_check::findings(&j.0).is_empty(), "{long}, seated: {:?}", seat_check::findings(&j.0));
        }
    }
}

#[test]
fn an_open_model_stock_is_judged_too_and_its_own_fit_is_not_held() {
    // One half of the top missing, then the other: one of them is over the vise's bed.
    // An open mesh has no inside: its surface at the jaws is read (#9489). Here that is
    // far over the limit of a small grip, so nothing is said.
    for (long, gone) in [(64.0, 1), (64.0, 2), (600.0, 1)] {
        let mut t = blank(long);
        t.remove(t.len() - gone);
        let mut j = fitted(t, 0.0);
        assert!(seat_check::findings(&j.0).is_empty(), "{long} {gone}: {:?}", seat_check::findings(&j.0));
        off(&mut j, 0.0, -0.2);
        held_by(&j, "0.200 mm over its floor");
    }
}

/// A facet of a side is missing, and the scan for steel in the stock gives up. The
/// vise is right there, and no command could answer a hold.
#[test]
fn a_spent_work_budget_does_not_hold_an_own_stock() {
    let mut t = blank(64.0);
    t.remove(0);
    let mut j = own(false);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(t)));
    stock(&mut j, StockShape::FromModel { source: "billet".into() }, 0.0);
    let p = vise::size("3 in").expect("3 in").half_open();
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::FitStockTurned(90.0)).expect("vise"));
    let all = seat_check::findings(&j.0);
    assert!(all.len() == 1 && all[0].level == Level::Unchecked && all[0].what.contains("work budget"), "{all:?}");
}

/// Two bodies, of which one is held: its faces are those of the grid.
pub(super) fn in_two_pieces() -> Job {
    let mut t = blank(600.0);
    t.extend(cube(Point3::new(-300.0, 60.0, 0.0), Point3::new(-280.0, 80.0, 29.0)).facets.iter().copied());
    let mut j = on(t);
    // The stock keeps its shape. Its source would be a part in both pieces.
    j.1.execute(&j.0, DeleteEntity::new(&j.0, "billet").expect("delete"));
    j
}

#[test]
fn a_model_stock_in_two_pieces_says_the_gap_that_it_cannot_measure() {
    let mut j = in_two_pieces();
    let held = held_stock::own(&j.0, None).expect("read").expect("own");
    assert!(held.pieces == 2 && held.tol > 0.5, "{} {}", held.pieces, held.tol);
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 26.86, -0.5))).expect("vise"));
    let all = seat_check::findings(&j.0);
    assert!(all.len() == 1 && all[0].level == Level::Unchecked, "{all:?}");
    let text = all[0].text();
    assert!(text.contains("0.500 mm over its floor") && text.contains("read to 0.") && !all[0].by_eye(), "{text}");
}

#[test]
fn soft_jaws_with_a_nest_fit_a_model_stock_and_a_gap_there_holds() {
    // The jaw faces 10 from the middle, the nest 10 deep and open at both ends.
    // (the vise too low by, the wall of the nest of the +y jaw too far out by)
    for (down, wide) in [(0.0, 0.0), (0.2, 0.0), (0.0, 0.05), (0.0, 0.2)] {
        let jaw = |wall: f64| {
            let shape = NestShape::Outline { loops: vec![vec![[-400.0, -36.86], [400.0, -36.86], [400.0, wall], [-400.0, wall]]] };
            let nest = Nest { shape, depth: 10.0, clearance: 0.0 };
            Accessory::SoftJaw { width: 100.0, height: 40.0, thickness: 25.0, spec: JawSpec { nest: Some(nest), ..JawSpec::default() } }
        };
        let mut j = on(blank(600.0));
        let z = -30.0 - down;
        let p = low_vise(20.0).with_opening(70.0);
        j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 35.0, z))).expect("vise"));
        let turned = Location { pos: Point3::new(0.0, -10.0, z), rot: quat_from_axis_angle(2, std::f64::consts::PI) };
        for (to, wall) in [(at(0.0, 10.0, z), 16.86 + wide), (turned, 16.86)] {
            j.1.execute(&j.0, InsertAccessory::new(&j.0, &jaw(wall), None, AccessoryPlacement::At(to)).expect("jaw"));
        }
        if down + wide == 0.0 {
            assert!(holds(&j.0).is_empty(), "{:?}", holds(&j.0));
        } else {
            held_by(&j, &format!("{:.3} mm", down + wide));
        }
    }
}
