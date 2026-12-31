//! #8072: pins of the reading after its first review. A slot that the pass
//! stays out of, walls with draft, the grown ball's search against a plain
//! search of our own, the lattice, the top, rapids, winding, ties, and the
//! cancel. After the second review: a lid, the plain check of the place, an
//! allowance that prints as zero, a pit of three walls. After the third: the
//! plain search's area, bottom, stands and short cuts. Self-made parts.
//! Provenance: our own tests.

use super::tests::{along_y, fp, run, slot, stock_on, R};
use super::*;
use crate::cl::{Move, MoveKind};

/// A cut along Y at each `x`, with the ball centre at `z`.
pub(super) fn lines(xs: &[f64], z: f64) -> Toolpath {
    let at = |x: f64, y: f64| Point3::new(x, y, z - R);
    Toolpath::new(xs.iter().map(|&x| Move::new(MoveKind::Feed, at(x, -12.0), at(x, 12.0), Some(1000.0))).collect())
}

pub(super) fn leave(s: f64) -> Leave {
    Leave::of(s).expect("an allowance")
}

/// A slot along Y with walls that lean `draft` degrees: `floor` wide at z 4,
/// 20 deep, moved by `dx` and turned `turn` degrees about Z.
fn drafted(floor: f64, draft: f64, dx: f64, turn: f64) -> Vec<Triangle> {
    let (h, w) = (floor * 0.5, floor * 0.5 + 20.0 * draft.to_radians().tan());
    let (s, c) = turn.to_radians().sin_cos();
    let place = |p: Point3| Point3::new((p.x + dx) * c - p.y * s, (p.x + dx) * s + p.y * c, p.z);
    along_y(&[(-14.0, 24.0), (-w, 24.0), (-h, 4.0), (h, 4.0), (w, 24.0), (14.0, 24.0)]).iter().map(|t| Triangle::new(place(t.a), place(t.b), place(t.c))).collect()
}

/// The pass stays over the plate, 8 mm to each side of the slot: no ball of
/// it stands over the slot's floor. The floor keeps the most and is named.
#[test]
fn a_slot_that_the_pass_stays_out_of_is_named_on_its_floor() {
    let part = slot(6.4);
    let path = lines(&[-8.0, 8.0], 10.0 + R + 0.3);
    let found = tight_spot(&part, None, &path, &fp(), leave(0.3), None).expect("read").expect("the slot is named");
    assert!((found.at.z - 4.0).abs() < 1e-9 && found.at.x.abs() < 3.2, "on the floor: {found:?}");
    assert!((found.kept - stock_on(&path, found.at)).abs() < 1e-9 && found.kept > 6.0, "{found:?}");
    // A slot that takes the grown ball too is the pass's own miss.
    assert_eq!(tight_spot(&slot(8.0), None, &path, &fp(), leave(0.3), None).expect("read"), None);
}

/// Between walls that lean a little the ball wedges over the floor, or just
/// reaches it. The place is found wherever the lattice falls, with the same
/// amount, and it is the lowest ground that the tool touches.
#[test]
fn a_slot_with_draft_is_named_at_its_lowest_ground_wherever_the_lattice_falls() {
    let tall = Finish3DParams { top_z: 24.0, clearance_z: 40.0, ..fp() };
    // At 10 degrees the ball with its allowance comes down to the floor too.
    assert_eq!(run(&drafted(5.589, 10.0, 0.0, 0.0), &tall, 0.3, None).1, None);
    for (draft, s) in [(1.0, 0.3), (3.0, 0.3), (3.0, 0.1), (5.0, 0.3)] {
        // The 6 mm ball between the walls: its centre height and where it touches.
        let a = f64::to_radians(draft);
        let centre = 4.0 + (R / a.cos() - 5.589 * 0.5) / a.tan();
        // With more draft the ball comes down to the floor before it wedges.
        let low = if centre > 4.0 + R { centre - R * a.sin() } else { 4.0 };
        let mut amounts = Vec::new();
        for k in 0..5 {
            let (_, found) = run(&drafted(5.589, draft, 0.15 * f64::from(k), 0.0), &tall, s, None);
            let found = found.unwrap_or_else(|| panic!("draft {draft}, {s} mm, moved {k}: no place"));
            assert!((found.at.z - low).abs() < 0.02, "draft {draft}, {s} mm, moved {k}: {found:?}, the lowest ground that the tool touches is at z {low}");
            amounts.push(found.kept);
        }
        let (least, most) = (amounts.iter().copied().fold(f64::INFINITY, f64::min), amounts.iter().copied().fold(0.0, f64::max));
        assert!(most - least < 0.03 * most, "draft {draft}, {s} mm: {amounts:?}");
        // Turned 30 degrees about Z: the same place and amount.
        let (_, turned) = run(&drafted(5.589, draft, 0.0, 30.0), &tall, s, None);
        let turned = turned.unwrap_or_else(|| panic!("draft {draft}, {s} mm, turned: no place"));
        assert!((turned.at.z - low).abs() < 0.02 && (turned.kept - most).abs() < 0.1 * most, "draft {draft}, {s} mm: turned {turned:?}, straight {amounts:?}");
    }
}

/// One push out of two walls at once is the exact wedge point.
#[test]
fn a_push_out_of_two_leaning_walls_is_one_step() {
    let a = f64::to_radians(2.0);
    let (left, right) = ((Point3::new(a.cos(), 0.0, a.sin()), 1.0), (Point3::new(-a.cos(), 0.0, a.sin()), 1.0));
    let c = out_of(Point3::new(0.3, 0.0, 0.0), right, [Some(left), None]);
    assert!((dot(left.0, c) - 1.0).abs() < 1e-9 && (dot(right.0, c) - 1.0).abs() < 1e-9, "{c:?}");
    assert!(c.x.abs() < 1e-9 && (c.z - 1.0 / a.sin()).abs() < 1e-6, "{c:?}");
    // A wall that the ball is clear of does not pull it back.
    let free = out_of(Point3::new(5.0, 0.0, 0.0), (Point3::new(0.0, 0.0, 1.0), 2.0), [Some(left), None]);
    assert!((free.x - 5.0).abs() < 1e-12 && (free.z - 2.0).abs() < 1e-12, "{free:?}");
}

/// The lowest centre height of a ball of radius `rho` over `(x, y)`: our
/// own drop on the faces, edges and corners of `tris`.
fn drop_z(tris: &[Triangle], x: f64, y: f64, rho: f64) -> f64 {
    let mut z = f64::NEG_INFINITY;
    for t in tris {
        for v in [t.a, t.b, t.c] {
            let d2 = (v.x - x).powi(2) + (v.y - y).powi(2);
            if d2 <= rho * rho {
                z = z.max(v.z + (rho * rho - d2).sqrt());
            }
        }
        for (a, b) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
            let (dx, dy, dz) = (b.x - a.x, b.y - a.y, b.z - a.z);
            let h = dx.hypot(dy);
            if h < 1e-9 {
                continue;
            }
            let (along, off) = (((x - a.x) * dx + (y - a.y) * dy) / h, ((x - a.x) * dy - (y - a.y) * dx) / h);
            if off.abs() > rho {
                continue;
            }
            // A circle of radius `w` over the edge, in the edge's upright plane.
            let (w, l) = ((rho * rho - off * off).sqrt(), h.hypot(dz));
            let touch = along + w * dz / l;
            if (0.0..=h).contains(&touch) {
                z = z.max(a.z + dz * along / h + w * l / h);
            }
        }
        let n = t.normal();
        let n = if n.z < 0.0 { Point3::new(-n.x, -n.y, -n.z) } else { n };
        if n.z > 1e-9 {
            let (cx, cy) = (x - rho * n.x, y - rho * n.y);
            let side = |p: Point3, q: Point3| (q.x - p.x) * (cy - p.y) - (q.y - p.y) * (cx - p.x);
            let (e, f, g) = (side(t.a, t.b), side(t.b, t.c), side(t.c, t.a));
            if (e >= 0.0 && f >= 0.0 && g >= 0.0) || (e <= 0.0 && f <= 0.0 && g <= 0.0) {
                z = z.max(t.a.z - (n.x * (cx - t.a.x) + n.y * (cy - t.a.y)) / n.z + rho * n.z);
            }
        }
    }
    z
}

/// How near a ball of radius `rho` that comes from above gets to `p`: a
/// plain search over where its centre stands, finer about the best five times.
fn plain_gap(tris: &[Triangle], p: Point3, rho: f64) -> f64 {
    let reach = 2.0 * rho + 0.6;
    let near: Vec<Triangle> = tris.iter().filter(|t| [t.a, t.b, t.c].iter().any(|v| (v.x - p.x).abs() <= reach && (v.y - p.y).abs() <= reach)).copied().collect();
    let gap = |x: f64, y: f64| {
        let dz = (drop_z(&near, x, y, rho) - p.z).max(0.0);
        ((x - p.x).hypot(y - p.y).hypot(dz) - rho).max(0.0)
    };
    let (mut c, mut half, mut best) = ((p.x, p.y), rho + 0.5, f64::INFINITY);
    for _ in 0..5 {
        let (o, step) = (c, half / 40.0);
        for i in -40..=40 {
            for j in -40..=40 {
                let (x, y) = (o.0 + step * f64::from(i), o.1 + step * f64::from(j));
                let v = gap(x, y);
                if v < best {
                    (best, c) = (v, (x, y));
                }
            }
        }
        half *= 0.15;
    }
    best
}

/// A rippled relief (the part of the first review's finding): the grown
/// ball's search must not say "does not fit" where a plain search of the
/// same ball comes within 0.03 mm. It needs the start toward the real
/// ball's centre and the aim from each rest; the other starts change
/// nothing here.
#[test]
fn the_grown_ball_is_aimed_at_the_place_again_from_each_rest() {
    let z = |x: f64, y: f64| 9.0 + 2.2 * (x * 0.55 + 0.3 * y).sin() * (y * 0.4).cos() + 0.8 * (x * 1.1 - y * 0.7).sin();
    let p = |i: i32, j: i32| Point3::new(f64::from(i), f64::from(j), z(f64::from(i), f64::from(j)));
    let part: Vec<Triangle> = (-18..18)
        .flat_map(|i| (-14..14).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (s, fits) = (0.3, 0.05 + 0.3 * 0.3 / 3.3);
    let ground = Ground { sups: build_sups(&part, R + s), top: 20.0, bottom: R, area: None };
    let pass = Pass::of(&lines(&[-18.0, 18.0], 30.0), R, R + 1.0).expect("a pass");
    let (mut asked, mut said) = (0, 0);
    for (q, n) in columns(&part, &pass, R) {
        let Some(c) = ground.stand(q, n, R) else { continue };
        for at in ground.touched(c, R, |_| true) {
            asked += 1;
            // The search from the sides only, with no walk after it.
            if ground.aimed(at, c, R + s, fits).0 > fits {
                said += 1;
                let plain = plain_gap(&part, at, R + s);
                assert!(plain > 0.03, "at {at:?} the search says no fit, and a plain search comes within {plain}");
            }
        }
    }
    assert!(asked > 1500 && said < asked, "{said} of {asked}");
}

/// A slot that gets wider along Y, as a height field of long facets: its
/// walls are a little twisted. The grown ball comes nearest to a place on
/// the floor from the wide side, not from above it: the search must find
/// that way too.
#[test]
fn in_a_slot_that_gets_wider_the_grown_ball_comes_from_the_wide_side() {
    let wall = |a: f64| a * a * (3.0 - 2.0 * a);
    let z = |x: f64, y: f64| 8.0 + 6.0 * wall(((x.abs() - 2.7 - 0.06 * (y + 14.0)) / 0.25).clamp(0.0, 1.0));
    let p = |i: i32, j: i32| Point3::new(f64::from(i) * 0.25, f64::from(j) * 7.0, z(f64::from(i) * 0.25, f64::from(j) * 7.0));
    let part: Vec<Triangle> = (-72..72)
        .flat_map(|i| (-2..2).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect();
    let (s, fits) = (0.3, 0.05 + 0.3 * 0.3 / 3.3);
    let ground = Ground { sups: build_sups(&part, R + s), top: 20.0, bottom: R, area: None };
    let pass = Pass::of(&lines(&[-8.0, 8.0], 14.0 + R + s), R, R + 1.0).expect("a pass");
    let (mut asked, mut said) = (0, 0);
    for (q, n) in columns(&part, &pass, R) {
        let Some(c) = ground.stand(q, n, R) else { continue };
        for at in ground.touched(c, R, |_| true).into_iter().filter(|at| at.z < 8.0 + 1e-6) {
            asked += 1;
            if ground.gap(at, c, R + s, fits) > fits {
                said += 1;
                let plain = plain_gap(&part, at, R + s);
                assert!(plain > fits - 0.01, "at {at:?} the search says no fit, and a plain search comes within {plain}");
            }
        }
    }
    assert!(asked > 20 && said > 0 && said < asked, "{said} of {asked}");
}

/// The slot's floor is a lid over an opening: the model's own facets have
/// no floor. A place on the lid is not named: the place is on a wall, where
/// the ball that stands on the lid touches it. With the floor as the model's
/// own, the floor is named.
#[test]
fn a_place_on_a_lid_is_not_named() {
    let (part, path) = (slot(6.4), lines(&[-8.0, 8.0], 10.0 + R + 0.3));
    let own: Vec<Triangle> = part.iter().copied().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z > 4.0 + 1e-9)).collect();
    assert_eq!(own.len(), part.len() - 2, "all but the floor");
    let wall = tight_spot(&part, Some(&own), &path, &fp(), leave(0.3), None).expect("read").expect("a wall is named");
    assert!((wall.at.z - 4.0 - R).abs() < 1e-3 && (wall.at.x.abs() - 3.2).abs() < 1e-9, "on a wall, not on the lid: {wall:?}");
    let whole = tight_spot(&part, Some(&part), &path, &fp(), leave(0.3), None).expect("read").expect("the floor is named");
    assert_eq!(Some(whole), tight_spot(&part, None, &path, &fp(), leave(0.3), None).expect("read"));
    assert!((whole.at.z - 4.0).abs() < 1e-9, "{whole:?}");
    // On a facet is on it, not within its box: a point 0.7 mm off a leaning facet is not.
    let lean = [Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(4.0, 0.0, 4.0), Point3::new(0.0, 4.0, 0.0))];
    assert!(plain::on(&lean, Point3::new(1.0, 1.0, 1.0)) && !plain::on(&lean, Point3::new(1.0, 1.0, 2.0)));
}

/// A place is named only after a plain search of the grown ball's stands
/// finds none within the gate. At the open end of a slot the ball comes down
/// past the end of the part, and from there it reaches the first of the
/// floor: the push-out search does not find that way, the plain one does.
#[test]
fn a_place_that_a_plain_search_reaches_is_not_named() {
    let (part, s) = (slot(6.9), 0.5);
    let fits = 0.05 + s * s / (R + s);
    let path = lines(&[0.0], 6.0 + R);
    let found = tight_spot(&part, None, &path, &fp(), leave(s), None).expect("read").expect("the floor, away from its ends");
    let plain = plain_gap(&part, found.at, R + s);
    assert!(plain > fits && found.at.y.abs() < 11.0, "{found:?}: a plain search comes within {plain}");
    // The first place read lies 0.375 mm from the end, and is reached.
    let first = Point3::new(found.at.x, -11.625, 4.0);
    assert!(plain_gap(&part, first, R + s) < fits, "{}", plain_gap(&part, first, R + s));
    // The parts of the second review where the push-out search stopped 0.02
    // to 0.03 mm short: a slot that gets wider, and two round bosses.
    let field = |nx: i32, ny: i32, z: &dyn Fn(f64, f64) -> f64| -> Vec<Triangle> {
        let p = |i: i32, j: i32| (34.0 * f64::from(i) / f64::from(nx) - 17.0, 26.0 * f64::from(j) / f64::from(ny) - 13.0);
        let p = |i: i32, j: i32| Point3::new(p(i, j).0, p(i, j).1, z(p(i, j).0, p(i, j).1));
        (0..nx).flat_map(|i| (0..ny).map(move |j| (i, j))).flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))]).collect()
    };
    let wider = field(120, 5, &|x, y| 17.49 + 2.51 * ((x.abs() - 1.528 - 0.048 * (y + 15.0)) / 0.54).clamp(0.0, 1.0));
    let boss = |x: f64, y: f64, side: f64| ((4.76 - x.hypot(y - side * 7.794)) / 0.21).clamp(0.0, 1.0);
    let bosses = field(62, 48, &|x, y| 10.0 + 2.49 * boss(x, y, 1.0).max(boss(x, y, -1.0)));
    for (part, d, s) in [(wider, 3.0, 1.0), (bosses, 6.0, 0.5)] {
        let job = Finish3DParams { tool_diameter: d, tolerance: 0.03, top_z: 20.5, clearance_z: 34.0, bottom_z: 0.5, waterlines: false, ..fp() };
        let fits = 0.03 + s * s / (d * 0.5 + s);
        if let Some(found) = run(&part, &job, s, None).1 {
            let plain = plain_gap(&part, found.at, d * 0.5 + s);
            assert!(plain > fits - 1e-3, "{found:?}: a plain search comes within {plain} of it, the gate is {fits}");
        }
    }
}

/// An allowance that prints as 0.000 mm is none, and the first that prints
/// as more is read.
#[test]
fn an_allowance_that_prints_as_zero_reads_nothing() {
    // 6.0006 wide: the ball fits, with 0.0005 around it (6.001) it does not.
    let (part, path) = (slot(6.0006), lines(&[-8.0, 8.0], 10.0 + R + 0.3));
    for s in [0.0, -0.0, 1e-9, 1e-7, 0.000_499] {
        assert_eq!(tight_spot(&part, None, &path, &fp(), leave(s), None).expect("read"), None, "{s}");
    }
    let found = tight_spot(&part, None, &path, &fp(), leave(0.0005), None).expect("read").expect("0.0005 mm prints as 0.001");
    assert!((found.at.z - 4.0).abs() < 1e-9, "{found:?}");
}

/// A pit of three walls whose edges lean 8 degrees: the push solves the three
/// together, so the ball comes to rest at the one point that touches all.
#[test]
fn a_ball_in_a_pit_of_three_leaning_walls_comes_to_rest() {
    let a = f64::to_radians(8.0);
    let rim = |k: i32| f64::to_radians(90.0 + 120.0 * f64::from(k)).sin_cos();
    let rim = |k: i32| Point3::new(40.0 * a.tan() * rim(k).1, 40.0 * a.tan() * rim(k).0, 40.0);
    let part: Vec<Triangle> = (0..3).map(|k| Triangle::new(Point3::new(0.0, 0.0, 0.0), rim(k), rim(k + 1))).collect();
    let ground = Ground { sups: build_sups(&part, 1.0), top: 60.0, bottom: 0.0, area: None };
    let c = ground.rest(Point3::new(0.05, 0.02, 14.0), 1.0).expect("a rest");
    let off: Vec<f64> = part.iter().map(|t| dist(closest_pt_tri(c, &[t.a, t.b, t.c]), c)).collect();
    assert!(off.iter().all(|d| (d - 1.0).abs() < 1e-4) && c.x.hypot(c.y) < 1e-3, "{c:?} {off:?}");
}

/// The plain search keeps to the area and to the bottom, as the first search
/// does. With an area that ends at the open end of the slot no ball comes
/// down past that end, so the first place of the floor is named. And where
/// the floor starts 1 mm inside the end, a bottom at the floor holds the
/// ball past the end too high to reach the floor's first place.
#[test]
fn the_plain_search_keeps_to_the_area_and_the_bottom() {
    let path = lines(&[0.0], 6.0 + R);
    let rect = [(-14.0, -12.0), (14.0, -12.0), (14.0, 12.0), (-14.0, 12.0)].map(|(x, y)| Point2::new(x, y));
    let area = Region::new(vec![crate::geo2d::Loop::new(rect.to_vec()).expect("loop")]).expect("rect");
    let read = |area: Option<&Region>| tight_spot(&slot(6.9), None, &path, &fp(), leave(0.5), area).expect("read").expect("the floor");
    assert!(read(None).at.y > -11.0 && read(Some(&area)).at.y < -11.5, "{:?} {:?}", read(None), read(Some(&area)));
    let mut short: Vec<Triangle> = slot(6.9).into_iter().filter(|t| [t.a, t.b, t.c].iter().any(|p| p.z > 4.0 + 1e-9)).collect();
    let floor = [(-3.45, -11.0), (3.45, -11.0), (3.45, 12.0), (-3.45, 12.0)].map(|(x, y)| Point3::new(x, y, 4.0));
    short.extend([Triangle::new(floor[0], floor[1], floor[2]), Triangle::new(floor[0], floor[2], floor[3])]);
    let read = |bottom_z: f64| tight_spot(&short, None, &path, &Finish3DParams { bottom_z, ..fp() }, leave(1.0), None).expect("read").expect("the floor");
    assert!(read(0.5).at.y > -10.5 && read(4.0).at.y < -10.5, "{:?} {:?}", read(0.5), read(4.0));
}

/// A stand of the plain search rules out the places within the gate of it,
/// and no others. At the open end of the slot the first place of the floor,
/// 0.375 mm in, is reached from past the end. The next one, 0.75 mm on, is
/// not, and it is named.
#[test]
fn a_stand_rules_out_only_the_places_that_it_reaches() {
    let found = tight_spot(&slot(6.9), None, &lines(&[0.0], 6.0 + R), &fp(), leave(0.5), None).expect("read").expect("the floor");
    assert!((found.at.y + 10.875).abs() < 1e-9 && plain_gap(&slot(6.9), found.at, R + 0.5) > 0.05 + 0.25 / 3.5, "{found:?}");
}

/// What another row of columns keeps is counted: two slots, and a pass that
/// leans along them, so that the two places that keep the most lie in one
/// row of columns. "One of the places" is said.
#[test]
fn a_place_that_keeps_as_much_in_the_same_row_is_counted() {
    let two = along_y(&[(-14.0, 10.0), (-10.2, 10.0), (-10.2, 4.0), (-3.8, 4.0), (-3.8, 10.0), (3.8, 10.0), (3.8, 4.0), (10.2, 4.0), (10.2, 10.0), (14.0, 10.0)]);
    let cut = |x: f64, z0: f64, z1: f64| Move::new(MoveKind::Feed, Point3::new(x, -12.0, z0), Point3::new(x, 12.0, z1), Some(1000.0));
    let leaning = Toolpath::new(vec![cut(0.0, 10.3, 14.3), cut(-14.0, 30.0, 30.0), cut(14.0, 30.0, 30.0)]);
    let found = tight_spot(&two, None, &leaning, &fp(), leave(0.3), None).expect("read").expect("a slot");
    assert!(found.alike && found.at.y > 11.0 && (found.at.x.abs() - 7.0).abs() < 0.3, "{found:?}");
}

/// The plain search leaves out facets that are too far or too low, and
/// stands that are too far: its drop and its answer are those of our own
/// drop and search, which read every facet and every stand.
#[test]
fn the_plain_search_leaves_out_only_what_changes_nothing() {
    let z = |x: f64, y: f64| 9.0 + 2.2 * (x * 0.55 + 0.3 * y).sin() * (y * 0.4).cos() + 0.8 * (x * 1.1 - y * 0.7).sin();
    let p = |i: i32, j: i32| Point3::new(f64::from(i), f64::from(j), z(f64::from(i), f64::from(j)));
    let part: Vec<Triangle> = (-10..10).flat_map(|i| (-9..9).map(move |j| (i, j))).flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))]).collect();
    let rho = R + 0.3;
    let ground = Ground { sups: build_sups(&part, rho), top: 30.0, bottom: 7.5, area: None };
    for k in 0..3000 {
        let (x, y) = (-12.0 + 24.0 * f64::from(k % 61) / 60.0, -11.0 + 22.0 * f64::from(k) / 3000.0);
        let (ours, plain) = (ground.drop(x, y, rho), drop_z(&part, x, y, rho).max(7.5));
        assert!((ours - plain).abs() < 1e-9, "at {x} {y}: {ours} and {plain}");
    }
    let ground = Ground { bottom: 0.0, ..ground };
    for (i, j) in [(0, 0), (-3, 2), (4, -5)] {
        let (gap, stand) = ground.plain(p(i, j), rho, 0.0, &|| Ok(())).expect("no cancel");
        let plain = plain_gap(&part, p(i, j), rho);
        assert!((gap - plain).abs() < 1e-9 && (gap - (dist(stand, p(i, j)) - rho).max(0.0)).abs() < 1e-9, "at {i} {j}: {gap} and {plain}");
    }
    // Of two stands with the same gap the first is the answer, row by row:
    // a fin on a plate, and the place at its foot.
    let q = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let plate = [Triangle::new(q(-9.0, -9.0, 0.0), q(9.0, -9.0, 0.0), q(9.0, 9.0, 0.0)), Triangle::new(q(-9.0, -9.0, 0.0), q(9.0, 9.0, 0.0), q(-9.0, 9.0, 0.0))];
    let fin = [Triangle::new(q(0.0, -9.0, 0.0), q(0.0, 9.0, 0.0), q(0.0, 9.0, 5.0)), Triangle::new(q(0.0, -9.0, 0.0), q(0.0, 9.0, 5.0), q(0.0, -9.0, 5.0))];
    let ground = Ground { sups: build_sups(&[plate, fin].concat(), rho), top: 30.0, bottom: -5.0, area: None };
    let (gap, stand) = ground.plain(q(0.0, 0.0, 0.0), rho, 0.0, &|| Ok(())).expect("no cancel");
    assert!(stand.x < -rho + 1e-3 && stand.x > -rho - 0.1 && (gap - rho * (2f64.sqrt() - 1.0)).abs() < 0.05, "{gap} {stand:?}");
}
