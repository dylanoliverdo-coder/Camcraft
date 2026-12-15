//! Independent rational interval oracle for the sign-only outside predicate.
use super::*;
use std::{cmp::Ordering, slice};

fn p(x: i64, y: i64) -> GridPoint { GridPoint { x, y } }
fn ring(points: &[(i64, i64)]) -> Vec<GridPoint> {
    points.iter().map(|&(x, y)| p(x, y)).collect()
}

struct AllEdges { rings: Vec<Vec<GridPoint>>, edges: Vec<GridEdge> }
impl AllEdges {
    fn new(rings: Vec<Vec<GridPoint>>) -> Self {
        let mut this = Self { rings, edges: Vec::new() };
        for points in &this.rings {
            for (i, &a) in points.iter().enumerate() {
                this.edges.push(GridEdge { a, b: points[(i + 1) % points.len()] });
            }
        }
        this
    }
}
impl Boundary for AllEdges {
    fn rings(&self) -> &[Vec<GridPoint>] { &self.rings }
    fn edges(&self) -> &[GridEdge] { &self.edges }
    fn query(&self, b: GridBox, out: &mut Vec<usize>) {
        out.extend(self.edges.iter().enumerate().filter_map(|(i, e)| {
            let a = GridBox::edge(e.a, e.b);
            (a.min.x <= b.max.x && b.min.x <= a.max.x
                && a.min.y <= b.max.y && b.min.y <= a.max.y).then_some(i)
        }));
    }
    fn ray_query(&self, p: GridPoint, out: &mut Vec<usize>) {
        out.extend(self.edges.iter().enumerate().filter_map(|(i, e)| {
            (e.a.y.min(e.b.y) <= p.y && p.y <= e.a.y.max(e.b.y)
                && p.x <= e.a.x.max(e.b.x)).then_some(i)
        }));
    }
}

#[path = "chamfer_pair_corner_tests.rs"]
mod corner;

// Test coordinates are bounded small integers (the hand-made B1 uses 5e8).
// Fractions are reduced, and a mediant samples each open interval without
// multiplying two denominators to construct a midpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fraction { n: i128, d: i128 }
impl Fraction {
    fn new(mut n: i128, mut d: i128) -> Self {
        assert_ne!(d, 0);
        if d < 0 { n = -n; d = -d; }
        let (mut a, mut b) = (n.abs(), d);
        while b != 0 { (a, b) = (b, a % b); }
        Self { n: n / a, d: d / a }
    }
    fn between(a: Self, b: Self) -> Self { Self::new(a.n + b.n, a.d + b.d) }
}
impl Ord for Fraction {
    fn cmp(&self, other: &Self) -> Ordering { (self.n * other.d).cmp(&(other.n * self.d)) }
}
impl PartialOrd for Fraction {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}
fn v(a: GridPoint, b: GridPoint) -> (i128, i128) {
    (i128::from(a.x) - i128::from(b.x), i128::from(a.y) - i128::from(b.y))
}
fn det(a: (i128, i128), b: (i128, i128)) -> i128 { a.0 * b.1 - a.1 * b.0 }
fn scalar(a: (i128, i128), b: (i128, i128)) -> i128 { a.0 * b.0 + a.1 * b.1 }
fn pairs(r: &[GridPoint]) -> impl Iterator<Item = (GridPoint, GridPoint)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1)).take(r.len())
}

// -1 outside, 0 on any boundary, +1 inside the even-odd region. The point's
// coordinates are numerator/denominator, never converted to floating point.
fn rational_location(x: i128, y: i128, d: i128, rings: &[Vec<GridPoint>]) -> i8 {
    let mut inside = false;
    for r in rings {
        for (a, b) in pairs(r) {
            let ax = i128::from(a.x) * d;
            let ay = i128::from(a.y) * d;
            let bx = i128::from(b.x) * d;
            let by = i128::from(b.y) * d;
            let side = det(v(b, a), (x - ax, y - ay));
            if side == 0 && ax.min(bx) <= x && x <= ax.max(bx)
                && ay.min(by) <= y && y <= ay.max(by) { return 0; }
            if (ay > y) != (by > y) && (side > 0) == (b.y > a.y) { inside = !inside; }
        }
    }
    if inside { 1 } else { -1 }
}
fn vertex_location(p: GridPoint, rings: &[Vec<GridPoint>]) -> i8 {
    rational_location(i128::from(p.x), i128::from(p.y), 1, rings)
}
fn oracle(a: &[GridPoint], rings: &[Vec<GridPoint>]) -> bool {
    let zero = Fraction::new(0, 1);
    let one = Fraction::new(1, 1);
    for (start, end) in pairs(a) {
        if vertex_location(start, rings) < 0 { return true; }
        let direction = v(end, start);
        let length = scalar(direction, direction);
        if length == 0 { continue; }
        let mut times = vec![zero, one];
        for r in rings {
            for (u, w) in pairs(r) {
                let edge = v(w, u);
                let offset = v(u, start);
                let den = det(direction, edge);
                if den != 0 {
                    let t = Fraction::new(det(offset, edge), den);
                    let s = Fraction::new(det(offset, direction), den);
                    if zero <= t && t <= one && zero <= s && s <= one { times.push(t); }
                } else if det(offset, direction) == 0 {
                    for q in [u, w] {
                        let t = Fraction::new(scalar(v(q, start), direction), length);
                        if zero <= t && t <= one { times.push(t); }
                    }
                }
            }
        }
        times.sort_unstable();
        times.dedup();
        for window in times.windows(2) {
            let t = Fraction::between(window[0], window[1]);
            let x = i128::from(start.x) * t.d + direction.0 * t.n;
            let y = i128::from(start.y) * t.d + direction.1 * t.n;
            if rational_location(x, y, t.d, rings) < 0 { return true; }
        }
    }
    false
}
fn check(a: &[GridPoint], rings: &[Vec<GridPoint>]) -> bool {
    let expected = oracle(a, rings);
    assert_eq!(strictly_outside(a, &AllEdges::new(rings.to_vec())), Ok(expected),
        "A={a:?}; B={rings:?}");
    expected
}
fn variants(r: &[GridPoint]) -> Vec<Vec<GridPoint>> {
    [false, true].into_iter().flat_map(|reverse| {
        let mut r = r.to_vec();
        if reverse { r.reverse(); }
        (0..r.len()).map(move |start| {
            let mut result = r.clone();
            result.rotate_left(start);
            result
        })
    }).collect()
}

#[test]
fn nine_hand_cases_in_both_directions_and_every_start() {
    let notch = ring(&[(0,0),(10,0),(10,10),(6,10),(5,5),(4,10),(0,10)]);
    let pinch = ring(&[(0,0),(4,4),(8,0),(8,8),(4,4),(0,8)]);
    let u = 1_000_000;
    let cases = vec![
        (ring(&[(-12,-500*u),(0,-500*u),(0,0)]),
            ring(&[(1,-500*u),(4*u,-500*u),(4*u,4*u),(-4*u,4*u),(-4*u,-4*u),(1,-4*u)]), true),
        (ring(&[(4,10),(2,2),(8,2),(6,10)]), notch.clone(), true),
        (ring(&[(0,5),(5,2),(5,4)]), notch.clone(), false),
        (ring(&[(5,5),(2,1),(8,1)]), notch.clone(), false),
        (ring(&[(0,0),(3,0),(3,3),(0,3)]), notch.clone(), false),
        (notch.clone(), notch.clone(), false),
        (ring(&[(1,1),(9,1),(9,2),(1,2)]), notch, false),
        (ring(&[(7,4),(4,4),(7,5)]), pinch.clone(), false),
        (ring(&[(4,4),(7,4),(4,7)]), pinch, true),
    ];
    for (a, b, expected) in cases {
        for a in variants(&a) {
            for b in variants(&b) { assert_eq!(check(&a, &[b]), expected); }
        }
    }
}

fn meets(a: GridPoint, b: GridPoint, c: GridPoint, d: GridPoint) -> bool {
    let side = |a, b, c| det(v(b, a), v(c, a));
    let on = |q: GridPoint, a: GridPoint, b: GridPoint| side(a,b,q) == 0
        && a.x.min(b.x) <= q.x && q.x <= a.x.max(b.x)
        && a.y.min(b.y) <= q.y && q.y <= a.y.max(b.y);
    let opposite = |x: i128, y: i128| (x < 0 && y > 0) || (x > 0 && y < 0);
    on(a,c,d) || on(b,c,d) || on(c,a,b) || on(d,a,b)
        || (opposite(side(a,b,c),side(a,b,d)) && opposite(side(c,d,a),side(c,d,b)))
}
fn simple(r: &[GridPoint]) -> bool {
    if r.iter().enumerate().any(|(i,p)| r[..i].contains(p)) { return false; }
    if pairs(r).map(|(a,b)| det(v(a,r[0]),v(b,r[0]))).sum::<i128>() == 0 { return false; }
    for (i, (a,b)) in pairs(r).enumerate() {
        let previous = r[(i + r.len() - 1) % r.len()];
        if det(v(previous,a),v(b,a)) == 0 && scalar(v(previous,a),v(b,a)) > 0 { return false; }
        for (j, (c,d)) in pairs(r).enumerate().skip(i + 1) {
            if j != i + 1 && !(i == 0 && j == r.len() - 1) && meets(a,b,c,d) { return false; }
        }
    }
    true
}
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
    fn polygon(&mut self, pool: &[GridPoint]) -> Vec<GridPoint> {
        loop {
            let count = 3 + self.below(4);
            let r = (0..count).map(|_| pool[self.below(pool.len())]).collect::<Vec<_>>();
            if simple(&r) { return r; }
        }
    }
}

#[test]
fn fixed_seed_three_groups_match_exact_fraction_intervals() {
    let mut random = Rng(5012);
    let pool = (-6..=6).flat_map(|x| (-6..=6).map(move |y| p(x,y))).collect::<Vec<_>>();
    let mut outside_despite_inside_corners = [0usize; 3];
    for _ in 0..1_200 {
        let a = random.polygon(&pool);
        let b = random.polygon(&pool);
        let expected = check(&a, slice::from_ref(&b));
        outside_despite_inside_corners[0] += usize::from(expected
            && a.iter().all(|p| vertex_location(*p, slice::from_ref(&b)) >= 0));
        let mut reversed = a.clone(); reversed.reverse();
        let mut b = b; b.rotate_left(1); b.reverse();
        check(&reversed, &[b]);
    }
    random = Rng(4649);
    for _ in 0..1_600 {
        let b = random.polygon(&pool);
        let candidates = pool.iter().copied().filter(|p| vertex_location(*p, slice::from_ref(&b)) >= 0).collect::<Vec<_>>();
        let a = random.polygon(&candidates);
        outside_despite_inside_corners[1] += usize::from(check(&a, slice::from_ref(&b)));
        let mut a = a; a.reverse(); a.rotate_left(1);
        let mut b = b; b.reverse(); b.rotate_left(1);
        check(&a, &[b]);
    }
    let pinch = ring(&[(0,0),(4,4),(8,0),(8,8),(4,4),(0,8)]);
    let pool = (0..=8).flat_map(|x| (0..=8).map(move |y| p(x,y))).collect::<Vec<_>>();
    random = Rng(1531);
    for i in 0..1_200 {
        let candidates = pool.iter().copied().filter(|p| i % 2 == 0
            || vertex_location(*p, slice::from_ref(&pinch)) >= 0).collect::<Vec<_>>();
        let a = random.polygon(&candidates);
        let expected = check(&a, slice::from_ref(&pinch));
        outside_despite_inside_corners[2] += usize::from(expected
            && a.iter().all(|p| vertex_location(*p, slice::from_ref(&pinch)) >= 0));
        let mut a = a; a.reverse(); a.rotate_left(1);
        let mut b = pinch.clone(); b.reverse(); b.rotate_left(1);
        check(&a, &[b]);
    }
    eprintln!("4000 random pairs; all-corners-inside/on yet outside by group={outside_despite_inside_corners:?}; total={}",
        outside_despite_inside_corners.iter().sum::<usize>());
    assert!(outside_despite_inside_corners.iter().sum::<usize>() > 0);
}

#[test]
fn multiple_loops_use_even_odd_parity() {
    let outer = ring(&[(0,0),(20,0),(20,20),(0,20)]);
    let hole = ring(&[(5,5),(15,5),(15,15),(5,15)]);
    let cases = [
        (ring(&[(1,1),(4,1),(4,4),(1,4)]), false),
        (ring(&[(6,6),(14,6),(14,14),(6,14)]), true),
        (ring(&[(1,10),(19,10),(19,19),(1,19)]), true),
        (ring(&[(5,5),(4,4),(5,4)]), false),
        (ring(&[(5,5),(6,6),(5,6)]), true),
    ];
    for outer in variants(&outer) {
        for hole in variants(&hole) {
            for (a, expected) in &cases { assert_eq!(check(a, &[outer.clone(),hole.clone()]), *expected); }
        }
    }
}

#[test]
fn grid_limit_translation_zero_area_and_checked_overflow() {
    let square = ring(&[(0,0),(10,0),(10,10),(0,10)]);
    let inside = ring(&[(1,1),(9,1),(9,9),(1,9)]);
    let crossing = ring(&[(1,1),(11,1),(11,9),(1,9)]);
    for shift in [0,9_999_999_000_000,GRID_LIMIT - 11,-GRID_LIMIT] {
        let translate = |r: &[GridPoint]| r.iter().map(|p| p.x.checked_add(shift)
            .map(|x| GridPoint { x, y: p.y }).unwrap()).collect::<Vec<_>>();
        let a = translate(&inside);
        let b = translate(&square);
        assert_eq!(strictly_outside(&a, &AllEdges::new(vec![b.clone()])), Ok(false));
        assert_eq!(strictly_outside(&translate(&crossing), &AllEdges::new(vec![b.clone()])), Ok(true));
        assert!(winding(&b).unwrap());
        for q in b {
            assert_eq!(grid(Point2::new(q.x as f64 / SCALE,q.y as f64 / SCALE)), Ok(q));
        }
    }
    for x in [GRID_LIMIT + 1,-GRID_LIMIT - 1] {
        assert!(grid(Point2::new(x as f64 / SCALE,0.0)).is_err());
        assert!(winding(&[p(x,0),p(x,1),p(0,0)]).is_err());
        assert!(strictly_outside(&[p(x,0),p(1,1),p(2,0)], &AllEdges::new(vec![square.clone()])).is_err());
    }
    for x in [f64::NAN,f64::INFINITY,f64::NEG_INFINITY] {
        assert!(grid(Point2::new(x,0.0)).is_err());
    }
    assert!(winding(&ring(&[(0,0),(1,1),(2,2)])).is_err());
    assert!(cross((i128::MAX,1),(1,2)).is_err());
    assert!(dot((i128::MAX,1),(2,1)).is_err());
    assert!(sub(p(i64::MIN,0),p(0,0)).is_err());
}
