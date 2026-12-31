//! #9392: `Body::side_reach` holds the metal of a side also where its furthest place
//! stands between two grid lines: cusps, ridges and slopes that an earlier setup cut.
//! The true place comes from the shape of the cutter.
//! Provenance: plain geometry of a row of grooves; no vendor material consulted.
//!
//! Gate map (#9392): covers camcraft_sim::stock_sim (side_reach).
//! Lane shape: all tests here run in seconds.

use camcraft_sim::cl::{ArcMove, ArcPlane, Move, MoveKind};
use camcraft_sim::geo2d::Point2;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::{Body, CarriedStock, CarryTurn, Dexel, SimOp};

/// `(x, y, z) -> (x, z, -y)`: the old top is the side at +Y.
const X_M90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]];
/// `(x, y, z) -> (x, -z, y)`: the old top is the side at -Y.
const X_P90: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
const CELL: f64 = 0.75;
/// Half the width of the block, and its top.
const HALF: f64 = 12.0;
const TOP: f64 = 9.0;

#[derive(Clone, Copy, Debug)]
enum Cutter {
    Flat,
    Ball,
    /// The flank rises this much on 1 mm.
    Cone(f64),
}

/// The block with a groove along Y at each of `at`, its bottom at `z`, on its edge.
fn grooved(cutter: Cutter, at: &[f64], z: f64, turn: [[f64; 3]; 3]) -> Body {
    let lines: Vec<_> = at.iter().map(|x| (Point3::new(*x, -20.0, z), Point3::new(*x, 20.0, z))).collect();
    cut_along(cutter, &lines, turn)
}

/// The block with one cut along each of `lines`, on its edge.
fn cut_along(cutter: Cutter, lines: &[(Point3, Point3)], turn: [[f64; 3]; 3]) -> Body {
    cut_each(&lines.iter().map(|(from, to)| (cutter, *from, *to)).collect::<Vec<_>>(), turn)
}

/// The same with a cutter for each cut.
fn cut_each(cuts: &[(Cutter, Point3, Point3)], turn: [[f64; 3]; 3]) -> Body {
    cut_with(cuts, &[], turn)
}

/// The same, and then `moves` with the flat cutter.
fn cut_with(cuts: &[(Cutter, Point3, Point3)], moves: &[Move], turn: [[f64; 3]; 3]) -> Body {
    cut_then(cuts, moves, None, turn)
}

/// The same with a corner radius of 1 mm on that cutter.
fn cut_with_bull(cuts: &[(Cutter, Point3, Point3)], moves: &[Move], turn: [[f64; 3]; 3]) -> Body {
    cut_then(cuts, moves, Some(1.0), turn)
}

fn cut_then(cuts: &[(Cutter, Point3, Point3)], moves: &[Move], corner: Option<f64>, turn: [[f64; 3]; 3]) -> Body {
    let block = Dexel::block(-HALF, -6.0, HALF, 6.0, TOP, CELL).expect("block");
    let mut stock = CarriedStock::Column(Body::on_floor(block, 0.0));
    for (cutter, from, to) in cuts {
        let moves = [Move::new(MoveKind::Feed, *from, *to, Some(600.0))];
        let cone = if let Cutter::Cone(slope) = cutter { Some(*slope) } else { None };
        let op = SimOp { moves: &moves, radius: 6.0, ball: matches!(cutter, Cutter::Ball), cone, corner: None };
        stock.simulate(&[op]).expect("groove");
    }
    stock.simulate(&[SimOp { moves, radius: 6.0, ball: false, cone: None, corner }]).expect("moves");
    let turn = CarryTurn::from_matrix(turn, [0.0; 3]).expect("on its edge");
    stock.carry_through(&turn).expect("turned").into_body().expect("body")
}

/// The highest metal that the grooves leave: between two of them, or at the edge.
fn highest(cutter: Cutter, at: &[f64], z: f64) -> f64 {
    let over = |far: f64| match cutter {
        _ if far >= 6.0 => f64::INFINITY,
        Cutter::Flat => 0.0,
        Cutter::Ball => 6.0 - (36.0 - far * far).sqrt(),
        Cutter::Cone(slope) => far * slope,
    };
    let height = |x: f64| at.iter().map(|g| z + over((x - g).abs())).fold(TOP, f64::min);
    let between = at.windows(2).map(|w| 0.5 * (w[0] + w[1])).filter(|x| x.abs() < HALF);
    between.chain([-HALF, HALF]).map(height).fold(f64::NEG_INFINITY, f64::max)
}

/// Grooves `pitch` apart over the whole block, all moved by `shift`.
fn row(pitch: f64, shift: f64) -> Vec<f64> {
    let n = (15.0 / pitch).ceil() as i32;
    (-n..=n).map(|i| shift + pitch * f64::from(i)).collect()
}

/// The side is never in the metal, and at most `past` mm out of it.
fn holds(cutter: Cutter, at: &[f64], z: f64, past: f64) {
    let real = highest(cutter, at, z);
    for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
        let (lo, hi) = grooved(cutter, at, z, turn).side_reach().expect("a body with its record");
        let side = if sign > 0.0 { hi.y } else { -lo.y };
        let what = format!("{cutter:?}, first at {}, bottom Z{z}: side {side}, metal to {real}", at[0]);
        assert!(side >= real - 1e-6, "in the metal: {what}");
        assert!(side <= real + past, "too far out: {what}");
        let other = if sign > 0.0 { lo.y } else { hi.y };
        assert!(other.abs() < 1e-5 && (lo.x + HALF).abs() < 1e-5 && (hi.x - HALF).abs() < 1e-5, "an uncut side moved: {lo:?}, {hi:?}");
    }
}

fn tops_are_held(cutter: Cutter, shifts: &[f64]) {
    for pitch in [0.75, 1.5, 2.0, 3.0] {
        for shift in shifts {
            holds(cutter, &row(pitch, *shift), 4.1 + shift, 0.006);
        }
    }
}

#[test]
fn the_tops_of_cusps_are_held() {
    tops_are_held(Cutter::Ball, &[0.0, 0.1, 0.25, 0.4, 0.55, 0.7]);
}

#[test]
fn the_tops_of_ridges_are_held() {
    tops_are_held(Cutter::Cone(1.0), &[0.1, 0.4]);
}

#[test]
fn the_tops_of_steep_ridges_are_held() {
    tops_are_held(Cutter::Cone(3.0), &[0.25, 0.55]);
}

/// The highest place is the edge of the stock: the last groove ends 2 mm inside it.
#[test]
fn a_slope_at_the_edge_of_the_stock_is_held() {
    for slope in [0.2, 1.0, 2.0] {
        for z in [4.0, 4.2, 4.45, 4.6] {
            let at: Vec<f64> = (0..12).map(|i| 10.0 - 2.0 * f64::from(i)).collect();
            holds(Cutter::Cone(slope), &at, z, 0.006);
        }
    }
}

/// The valleys end inside the last column here, and the reads at three places miss
/// each ridge that stands past it: they do not make a level face (#9408, pre-read).
#[test]
fn ridges_past_the_last_column_are_held() {
    let rows = [
        (Cutter::Cone(3.0), -13.795, 1.25, 3.91),
        (Cutter::Cone(2.0), -13.567, 2.49, 3.25),
        (Cutter::Cone(1.0), -14.0, 1.75, 3.34),
        (Cutter::Cone(3.0), -14.32, 1.58, 3.3),
        (Cutter::Ball, -13.489, 4.24, 3.01),
    ];
    for (cutter, first, pitch, z) in rows {
        let at: Vec<f64> = (0..40).map(|i| first + pitch * f64::from(i)).filter(|x| *x < 15.0).collect();
        holds(cutter, &at, z, 0.006);
    }
}

/// A rib with upright walls on a level floor, thinner than the space between two
/// reads, at places over one cell.
#[test]
fn a_thin_rib_on_a_level_floor_is_held() {
    let (floor, rib) = (5.9, 6.1);
    let along = |x: f64, z: f64| (Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    for wide in [0.05, 0.1, 0.2] {
        for i in 0..8 {
            let middle = 0.11 + CELL * f64::from(i) / 8.0;
            let mut lines: Vec<_> = row(5.0, 0.0).into_iter().map(|x| along(x, rib)).collect();
            for side in [-1.0, 1.0] {
                lines.extend((0..4).map(|k| along(middle + side * (0.5 * wide + 6.0 + 5.0 * f64::from(k)), floor)));
            }
            for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
                let (lo, hi) = cut_along(Cutter::Flat, &lines, turn).side_reach().expect("a body with its record");
                let side = if sign > 0.0 { hi.y } else { -lo.y };
                assert!((side - rib).abs() < 0.006, "rib {wide} wide at {middle}: side {side}, metal to {rib}");
            }
        }
    }
}

/// A tooth with one upright wall and one steep flank: the flank rises over all of the
/// space between two reads, up to the wall (#9408, second pre-read).
#[test]
fn a_tooth_beside_one_upright_wall_is_held() {
    let tip = 6.03;
    let groove = |cutter: Cutter, x: f64, z: f64| (cutter, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    let places = (0..8).map(|i| 0.013 + CELL * f64::from(i) / 8.0).chain([0.463, 0.707, 0.726, 0.744]);
    for wall in places {
        for (slope, under) in [(2.75, 0.2), (3.5, 0.2), (3.5, 0.5), (3.9, 0.2), (3.9, 0.5)] {
            let mut cuts = vec![groove(Cutter::Cone(slope), wall - 1.5, tip - 1.5 * slope)];
            cuts.extend([6.0, 11.0, 16.0].map(|far| groove(Cutter::Flat, wall + far, 1.0)));
            cuts.extend([8.0, 13.0, 18.0].map(|far| groove(Cutter::Flat, wall - far, tip - under)));
            for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
                let (lo, hi) = cut_each(&cuts, turn).side_reach().expect("a body with its record");
                let side = if sign > 0.0 { hi.y } else { -lo.y };
                assert!(side >= tip - 1e-6 && side <= tip + 0.006, "slope {slope}, {under} under, wall {wall}: side {side}, metal to {tip}");
            }
        }
    }
}

/// Two valleys with the same height at three reads beside each other, and a ridge
/// between the first two (#9408, third pre-read): three equal reads are no level face
/// where a cutter with a flank was.
#[test]
fn a_ridge_between_reads_that_agree_is_held() {
    let reads = [0.0, 0.31, 0.64].map(|p| 2e-6 + p * CELL);
    let (left, right) = (reads[0] - 0.165 * CELL, 0.5 * (reads[1] + reads[2]));
    let groove = |cutter: Cutter, x: f64, z: f64| (cutter, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    for slope in [1.0, 2.0, 3.0, 3.9] {
        let bottom = 6.05 - 0.165 * CELL * slope;
        let real = bottom + 0.5 * (right - left) * slope;
        let mut cuts = vec![groove(Cutter::Cone(slope), left, bottom), groove(Cutter::Cone(slope), right, bottom)];
        for far in [6.003, 11.0, 16.0] {
            cuts.extend([groove(Cutter::Flat, reads[0] - far, 6.0), groove(Cutter::Flat, reads[2] + far, 6.0)]);
        }
        for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
            let (lo, hi) = cut_each(&cuts, turn).side_reach().expect("a body with its record");
            let side = if sign > 0.0 { hi.y } else { -lo.y };
            assert!(side >= real - 1e-6 && side <= real + 0.006, "slope {slope}: side {side}, metal to {real}");
        }
    }
}

/// A thin wall outside a through pocket: a read that starts in the pocket finds air
/// there, and the wall stands further out (#9408, third pre-read).
#[test]
fn a_wall_behind_a_pocket_is_held() {
    let groove = |x: f64| (Cutter::Flat, Point3::new(x, -20.0, -1.0), Point3::new(x, 20.0, -1.0));
    for (inside, outside) in [(10.4, 11.55), (10.4, 11.6), (10.9, 11.3), (11.27, 11.36), (9.3, 9.36)] {
        for turn in [X_M90, X_P90] {
            let (lo, hi) = cut_each(&[groove(outside + 6.0), groove(inside - 6.0)], turn).side_reach().expect("a body with its record");
            assert!((hi.x - outside).abs() < 1e-5, "wall {inside} to {outside}: side {}", hi.x);
            assert!((lo.x + HALF).abs() < 1e-5, "the other side moved: {}", lo.x);
            let (lo, _) = cut_each(&[groove(-outside - 6.0), groove(6.0 - inside)], turn).side_reach().expect("a body with its record");
            assert!((lo.x + outside).abs() < 1e-5, "wall -{outside} to -{inside}: side {}", lo.x);
        }
    }
}

/// The upright wall is the inner side of an arc, as a contour round a boss leaves it
/// (#9408, third pre-read).
#[test]
fn a_tooth_beside_the_inner_wall_of_an_arc_is_held() {
    let (tip, slope, rad) = (6.03, 3.9, 106.0);
    for wall in (0..8).map(|i| 0.013 + CELL * f64::from(i) / 8.0).chain([0.463]) {
        let groove = |cutter: Cutter, x: f64, z: f64| (cutter, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
        let mut cuts = vec![groove(Cutter::Cone(slope), wall - 1.5, tip - 1.5 * slope)];
        cuts.extend([11.0, 16.0].map(|far| groove(Cutter::Flat, wall + far, 1.0)));
        cuts.extend([8.0, 13.0, 18.0].map(|far| groove(Cutter::Flat, wall - far, tip - 0.5)));
        let center = Point2::new(wall - 100.0, 0.0);
        let end = |a: f64| Point3::new(center.x + rad * a.cos(), rad * a.sin(), 1.0);
        let arc = Some(ArcMove { center, ccw: true, plane: ArcPlane::Xy });
        let arc = Move { arc, ..Move::new(MoveKind::Feed, end(-0.15), end(0.15), Some(600.0)) };
        for (turn, sign) in [(X_M90, 1.0), (X_P90, -1.0)] {
            let (lo, hi) = cut_with(&cuts, &[arc], turn).side_reach().expect("a body with its record");
            let side = if sign > 0.0 { hi.y } else { -lo.y };
            assert!(side >= tip - 1e-6 && side <= tip + 0.006, "wall {wall}: side {side}, metal to {tip}");
        }
    }
}

/// Grooves along X: each ray crosses the ridges. Their tips thinner than a film
/// ([`Body::FILM`]) are no metal, here as in each other read of a body.
#[test]
fn ridges_that_a_ray_crosses_are_held_to_a_film() {
    for slope in [1.0, 3.0] {
        for shift in [0.1, 0.4] {
            let (pitch, z) = (1.5, 4.1 + shift);
            let lines: Vec<_> = row(pitch, shift).into_iter().map(|y| (Point3::new(-20.0, y, z), Point3::new(20.0, y, z))).collect();
            let real = z + 0.5 * pitch * slope;
            let (_, hi) = cut_along(Cutter::Cone(slope), &lines, X_M90).side_reach().expect("a body with its record");
            let tip = 0.5 * Body::FILM * slope;
            assert!(hi.y >= real - tip - 1e-6 && hi.y <= real + 0.006, "slope {slope}, shift {shift}: side {}, metal to {real}", hi.y);
        }
    }
}

/// A level face keeps its exact place at each height.
#[test]
fn a_level_face_is_exact() {
    for i in 0..8 {
        holds(Cutter::Flat, &row(4.0, 0.3), 4.0 + 0.1 * f64::from(i), 2e-6);
    }
}

/// Straight level passes of a cutter with a corner radius of 1 mm.
fn bull_passes(at: &[f64], z: f64, along: (f64, f64)) -> Vec<Move> {
    at.iter().map(|x| Move::new(MoveKind::Feed, Point3::new(*x, along.0, z), Point3::new(*x, along.1, z), Some(600.0))).collect()
}

/// A cutter with a corner radius can leave a flank. Where the level parts of its passes
/// cover the block, the face is level, and it keeps its exact place too: in one pass
/// each, and in two that meet.
#[test]
fn a_level_face_of_a_corner_radius_is_exact() {
    for i in 0..4 {
        let z = 5.0 + 0.23 * f64::from(i);
        for parts in [vec![(-20.0, 20.0)], vec![(-20.0, 1.0), (1.0, 20.0)]] {
            let moves: Vec<_> = parts.iter().flat_map(|p| bull_passes(&row(4.0, 0.3), z, *p)).collect();
            let (_, hi) = cut_with_bull(&[], &moves, X_M90).side_reach().expect("a body with its record");
            assert!(hi.y >= z - 1e-9 && hi.y <= z + 2e-6, "level at {z}: side {}", hi.y);
        }
    }
}

/// The level passes end before the block does: past their end the ridge of
/// `a_ridge_between_reads_that_agree_is_held` stands.
#[test]
fn a_ridge_beyond_the_end_of_level_passes_is_held() {
    let reads = [0.0, 0.31, 0.64].map(|p| 2e-6 + p * CELL);
    let (left, right) = (reads[0] - 0.165 * CELL, 0.5 * (reads[1] + reads[2]));
    let groove = |cutter: Cutter, x: f64, z: f64| (cutter, Point3::new(x, -20.0, z), Point3::new(x, 20.0, z));
    let bottom = 6.05 - 0.165 * CELL * 3.0;
    let real = bottom + 0.5 * (right - left) * 3.0;
    let mut cuts = vec![groove(Cutter::Cone(3.0), left, bottom), groove(Cutter::Cone(3.0), right, bottom)];
    for far in [6.003, 11.0, 16.0] {
        cuts.extend([groove(Cutter::Flat, reads[0] - far, 6.0), groove(Cutter::Flat, reads[2] + far, 6.0)]);
    }
    let (_, hi) = cut_with_bull(&cuts, &bull_passes(&row(4.0, 0.3), 6.0, (-20.0, -3.0)), X_M90).side_reach().expect("a body with its record");
    assert!(hi.y >= real - 1e-6 && hi.y <= real + 0.006, "side {}, metal to {real}", hi.y);
}

/// Without the record of its cuts, a body gives no answer.
#[test]
fn a_body_without_a_record_has_no_reach() {
    let mut lowered = Dexel::block(-4.0, -4.0, 4.0, 4.0, 2.0, 1.0).expect("block");
    lowered.lower(0, 1.0);
    assert_eq!(Body::on_floor(lowered, 0.0).side_reach(), None);
}
