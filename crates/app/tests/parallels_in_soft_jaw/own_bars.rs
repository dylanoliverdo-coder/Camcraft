//! #9536: a pair of parallels is read by its own bars, where they stand: its place across
//! the jaws, its own distance, turned or not. The stock changes its width along the jaws
//! here, so the faces of the jaws are not the place of the bars. Each row runs in a vise
//! with soft jaws and in one without.
//! Provenance: our own fixtures over plain vise practice.
//! Gate map: covers app::seat_check, app::accessory.

use super::*;

use camcraft_app::commands::{ImportModel, SetStockSourceOnly};
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::model;

/// A box: its range along the jaws, across them, and in Z.
type Cut = [(f64, f64); 3];

/// The closed surface of all of `boxes` together. They do not lie in each other.
fn surface(boxes: &[Cut]) -> Vec<Triangle> {
    let ends = |k: usize| {
        let mut all: Vec<f64> = boxes.iter().flat_map(|b| [b[k].0, b[k].1]).collect();
        all.sort_by(f64::total_cmp);
        all.dedup();
        all
    };
    let g = [ends(0), ends(1), ends(2)];
    let solid = |c: [i64; 3]| {
        let mid = |k: usize| {
            let i = usize::try_from(c[k]).ok()?;
            Some(0.5 * (g[k].get(i)? + g[k].get(i + 1)?))
        };
        let Some(m) = mid(0).zip(mid(1)).zip(mid(2)).map(|((x, y), z)| [x, y, z]) else { return false };
        boxes.iter().any(|b| (0..3).all(|k| m[k] > b[k].0 && m[k] < b[k].1))
    };
    let size = g.each_ref().map(|v| v.len() as i64 - 1);
    let mut out = Vec::new();
    for (i, j, k) in (0..size[0]).flat_map(|i| (0..size[1]).flat_map(move |j| (0..size[2]).map(move |k| (i, j, k)))) {
        let c = [i, j, k];
        if !solid(c) {
            continue;
        }
        for (axis, up) in [(0, false), (0, true), (1, false), (1, true), (2, false), (2, true)] {
            let mut next = c;
            next[axis] += if up { 1 } else { -1 };
            if solid(next) {
                continue;
            }
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |du: i64, dv: i64| {
                let mut n = c;
                n[axis] += i64::from(up);
                (n[u], n[v]) = (n[u] + du, n[v] + dv);
                Point3::new(g[0][n[0] as usize], g[1][n[1] as usize], g[2][n[2] as usize])
            };
            let q = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            let ring = if up { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            out.extend([Triangle::new(q[ring[0]], q[ring[1]], q[ring[2]]), Triangle::new(q[ring[3]], q[ring[4]], q[ring[5]])]);
        }
    }
    out
}

/// The body in the jaws, 44 mm wide, and beside it a tongue `half` to each side of the
/// middle, out to x 170. Both lie on Z0.
fn tongue(half: f64) -> [Cut; 2] {
    [[(-30.0, 30.0), (-HALF, HALF), (0.0, TALL)], [(30.0, 170.0), (-half, half), (0.0, TALL)]]
}

/// The stock `boxes` in vise `size`, which touches it 44 mm wide: with its own jaws, or
/// with soft jaws of 250 mm.
fn job_with(size: &str, soft: bool, boxes: &[Cut]) -> Job {
    let mut j = if soft { job(size, 250.0) } else { plain(size) };
    j.h.execute(&j.world, ImportModel::from_mesh("Billet", Mesh::from_facets(surface(boxes))));
    let shape = StockShape::FromModel { source: "Billet".into() };
    j.h.execute(&j.world, SetStock::new(&j.world, shape, Location::default()).expect("stock"));
    j.h.execute(&j.world, SetStockSourceOnly::new(&j.world, true).expect("raw stock"));
    let part = surface(&[[(-25.0, -15.0), (-5.0, 5.0), (5.0, 12.0)]]);
    j.h.execute(&j.world, ImportModel::from_mesh("Part", Mesh::from_facets(part)));
    j
}

/// A vise with nothing in it, open 44 mm round the middle, 15 mm under Z0.
fn plain(size: &str) -> Job {
    let mut j = Job { world: new_world(), h: History::default(), vise: String::new(), quarter: false };
    let p = vise::size(size).expect(size).half_open().with_opening(2.0 * HALF);
    let y = if size == FIXED { HALF } else { 0.0 };
    let cmd = InsertVise::new(&j.world, &p, None, VisePlacement::At(j.spot(0.0, y, 0.0, 0.0))).expect("vise");
    j.vise = cmd.name().to_owned();
    j.h.execute(&j.world, cmd);
    j
}

/// Bars of 5 x 60 mm, `wide` over both, `height` high.
fn bars(wide: f64, height: f64) -> Accessory {
    Accessory::Parallels { height, thickness: 5.0, length: 60.0, spacing: wide - 10.0 }
}

fn each_vise() -> impl Iterator<Item = (&'static str, bool)> {
    [(FIXED, false), (FIXED, true), (CENTRED, false), (CENTRED, true)].into_iter()
}

/// What the check says of a part that reaches `deep` under the pair that carries it.
fn too_high(soft: bool, deep: f64) -> String {
    if soft { format!("{deep:.3} mm under where it lies") } else { format!("{deep:.3} mm under the top of the parallels") }
}

/// The finding of the pre-check: the pair stands under the tongue, 6 mm inside the faces
/// of the jaws. It carries, so its height is said.
#[test]
fn a_pair_under_a_narrow_tongue_carries_where_its_bars_stand() {
    for (size, soft) in each_vise() {
        // Over both bars, its place across, its turn: always with a bar under the tongue.
        for (wide, y, deg) in [(32.0, 0.0, 0.0), (32.0, 0.0, 180.0), (20.0, 5.0, 0.0), (20.0, -5.0, 180.0), (32.0, 12.0, 0.0)] {
            let case = format!("{size}, soft jaws {soft}, {wide} over both at {y}, turned {deg}");
            let made = |height: f64, up: f64| {
                let mut j = job_with(size, soft, &tongue(16.0));
                j.pair(44.0, 0.0);
                let name = j.insert(&bars(wide, height), j.spot(80.0, y, up, deg));
                (j, name)
            };
            let (mut right, _) = made(UNDER, 0.0);
            if y.abs() + 0.5 * wide <= HALF {
                assert!(right.found().is_empty(), "{case}: {:?}", right.found());
                assert!(right.hole(0.0).expect("a right seat").contains("M30"), "{case}");
            }
            let (mut high, _) = made(18.0, 0.0);
            let said = high.found();
            assert!(said.iter().any(|f| f.0 == Level::Hold && f.1.contains(&too_high(soft, 3.0))), "{case}, 18 high: {said:?}");
            assert!(high.hole(0.0).is_err(), "{case}, 18 high: the post went through");
            let (mut sunk, name) = made(18.0, -3.0);
            let said = sunk.found();
            let both = |f: &(Level, String)| f.1.contains(&too_high(soft, 3.0)) && f.1.contains(&format!("'{name}' are 3.000 mm off its floor"));
            assert!(said.iter().any(both), "{case}, 18 high and sunk: {said:?}");
            assert!(sunk.hole(0.0).is_err(), "{case}, 18 high and sunk: the post went through");
        }
    }
}

/// Under the tongue and past the end of the vise: its bars carry there too.
#[test]
fn a_pair_beyond_the_vise_under_a_narrow_tongue_is_held() {
    for size in [FIXED, CENTRED] {
        for (height, up) in [(18.0, -3.0), (16.0, -1.0), (12.0, 3.0)] {
            let mut j = job_with(size, true, &tongue(16.0));
            j.pair(44.0, 0.0);
            let name = j.insert(&bars(32.0, height), j.spot(140.0, 0.0, up, 0.0));
            let said = j.hold();
            assert!(said.contains(&format!("'{name}' are {:.3} mm off its floor", up.abs())), "{size}, {height} at {up}: {said}");
            assert!(j.hole(0.0).is_err(), "{size}, {height} at {up}: the post went through");
        }
    }
}

/// The tongue goes down between the two bars: no stock is over them, whatever stands at
/// the faces of the jaws. The higher pair is spare, the seat is right, and it posts.
#[test]
fn a_higher_pair_beside_a_narrow_tongue_is_spare() {
    for (size, soft) in each_vise() {
        for deg in [0.0, 180.0] {
            let case = format!("{size}, soft jaws {soft}, turned {deg}");
            let mut j = job_with(size, soft, &tongue(8.0));
            j.pair(44.0, 0.0);
            j.insert(&bars(32.0, 18.0), j.spot(80.0, 0.0, 0.0, deg));
            assert!(j.found().is_empty(), "{case}: {:?}", j.found());
            assert!(j.hole(0.0).expect("a right seat").contains("M30"), "{case}");
        }
    }
}

/// A pair in the middle of a stock that is cut away at its lower edges: it lies on the
/// bars, and not 2 mm higher at the faces.
#[test]
fn a_narrow_pair_under_a_stock_with_low_edges_cut_away_is_right() {
    let boxes = [[(-30.0, 30.0), (-HALF, HALF), (2.0, TALL)], [(-30.0, 30.0), (-15.0, 15.0), (0.0, 2.0)]];
    for (size, soft) in each_vise() {
        for (height, held) in [(UNDER, None), (17.0, Some(too_high(soft, 2.0)))] {
            let case = format!("{size}, soft jaws {soft}, {height} high");
            let mut j = job_with(size, soft, &boxes);
            j.insert(&bars(28.0, height), j.spot(0.0, 0.0, 0.0, 0.0));
            let said = j.found();
            match held {
                None => assert!(said.is_empty(), "{case}: {said:?}"),
                Some(why) => assert!(said.iter().any(|f| f.0 == Level::Hold && f.1.contains(&why)), "{case}: {said:?}"),
            }
        }
    }
}

/// The part lies on nothing: the one pair stands past the end of the stock, and the part is
/// drawn as high as if it lay on it. That is said.
#[test]
fn a_part_over_a_spare_pair_only_lies_on_nothing() {
    for (size, soft) in each_vise() {
        let mut j = job_with(size, soft, &tongue(16.0)[..1]);
        j.insert(&bars(44.0, UNDER), j.spot(65.0, 0.0, 0.0, 0.0));
        let said = j.hold();
        assert!(said.contains("the stock starts 15.000 mm over"), "{size}, soft jaws {soft}: {said}");
    }
}

/// The vise and all in it stand 2 mm too low. `Seat fixture` takes the spare pair along: it
/// stands on the floor of the vise after it, and nothing more is found.
#[test]
fn the_seat_takes_a_spare_pair_along() {
    for (size, soft) in each_vise() {
        let mut j = job_with(size, soft, &tongue(16.0)[..1]);
        j.pair(44.0, 0.0);
        let spare = j.insert(&bars(44.0, 18.0), j.spot(65.0, 0.0, 0.0, 0.0));
        let place = |j: &Job, n: &str| model::transform_of(&j.world, &model::find_by_name(&j.world, n).expect("there")).unwrap_or_default();
        let names: Vec<String> = camcraft_app::fixture::tagged(&j.world, None).into_iter().map(|(n, _)| n).collect();
        for n in &names {
            let mut at = place(&j, n);
            at.pos.z -= 2.0;
            let down = MoveFixture::locating(&j.world, n, at).expect("down");
            j.h.execute(&j.world, down);
        }
        let said = j.hold();
        assert!(said.contains("the stock starts 2.000 mm over"), "{size}, soft jaws {soft}: {said}");
        let seat = SeatFixture::new(&j.world, &j.vise).expect("a seat is offered");
        j.h.execute(&j.world, seat);
        assert!(j.found().is_empty(), "{size}, soft jaws {soft}: {:?}", j.found());
        assert!((place(&j, &spare).pos.z + UNDER).abs() < 1e-6, "{size}, soft jaws {soft}: the spare pair stayed");
    }
}
