//! #10168: random plates with holes, islands in them and holes in those, where each outline is drawn
//! or is only the edge of a fill. The side of each contour is known from how the drawing was made:
//! the judge reads no chain, no nesting and no hatch. A side that is wrong must have a doubt.
//! Provenance: our own made-up drawings in the public DXF HATCH group codes.

use super::hatch::{circle, drawing, hatch, poly, sketch};
use camcraft_geometry::sketch_chains::LoopRole;

/// Numbers that are the same in each run (a linear congruence, modulo 2^64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.below(10_000) as f64 / 10_000.0
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

type Walk = Vec<(f64, f64, f64)>;

/// A circle or a rectangle, with its half width and its half height.
#[derive(Clone, Copy)]
struct Shape {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    round: bool,
}

impl Shape {
    fn grown(self, by: f64) -> Shape {
        Shape { w: self.w + by, h: self.h + by, ..self }
    }

    /// From the right to the left below the middle, without the last point.
    fn under(self) -> Walk {
        let Shape { x, y, w, h, round } = self;
        if round { vec![(x + w, y, -1.0)] } else { vec![(x + w, y, 0.0), (x + w, y - h, 0.0), (x - w, y - h, 0.0)] }
    }

    /// From the left to the right above the middle, without the last point.
    fn over(self) -> Walk {
        let Shape { x, y, w, h, round } = self;
        if round { vec![(x - w, y, -1.0)] } else { vec![(x - w, y, 0.0), (x - w, y + h, 0.0), (x + w, y + h, 0.0)] }
    }

    fn all(self) -> Walk {
        [self.under(), self.over()].concat()
    }

    /// Once round from the lowest point and back to it, clockwise.
    fn once_round(self) -> Walk {
        let Shape { x, y, w, h, round } = self;
        if round {
            return vec![(x, y - w, -1.0), (x, y + w, -1.0), (x, y - w, 0.0)];
        }
        [(x, y - h), (x - w, y - h), (x - w, y + h), (x + w, y + h), (x + w, y - h), (x, y - h)].map(|(x, y)| (x, y, 0.0)).to_vec()
    }
}

/// A walk against its direction.
fn back(walk: &Walk, end: (f64, f64)) -> Walk {
    let mut points: Vec<(f64, f64)> = walk.iter().map(|v| (v.0, v.1)).collect();
    points.push(end);
    (0..walk.len()).rev().map(|i| (points[i + 1].0, points[i + 1].1, -walk[i].2)).collect()
}

/// How a fill is written.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// One path for the outline and one for each hole.
    Paths,
    /// One path with a slit to each hole.
    Slits,
    /// Two fills that meet on the line through the middles of the holes.
    Halves,
}

/// The paths of the fill of `outer` without `holes`, which stand in a row at its height.
fn fill(outer: Shape, holes: &[Shape], form: Form) -> Vec<Walk> {
    let (left, right) = ((outer.x - outer.w, outer.y), (outer.x + outer.w, outer.y));
    match form {
        Form::Paths => std::iter::once(outer).chain(holes.iter().copied()).map(Shape::all).collect(),
        Form::Slits => {
            // The outline from its lowest point, to the right.
            let Shape { x, y, w, h, round } = outer;
            let mut walk: Walk = if round { vec![(x, y - w, 1.0), (x, y + w, 1.0)] } else {
                vec![(x + w, y - h, 0.0), (x + w, y + h, 0.0), (x - w, y + h, 0.0), (x - w, y - h, 0.0)]
            };
            for hole in holes {
                walk.push((hole.x, y - h, 0.0));
                walk.extend(hole.once_round());
                if !round {
                    walk.push((hole.x, y - h, 0.0));
                }
            }
            vec![walk]
        }
        Form::Halves => {
            let mut low = back(&outer.under(), left);
            low.push((right.0, right.1, 0.0));
            for hole in holes.iter().rev() {
                low.extend(hole.under());
                low.push((hole.x - hole.w, hole.y, 0.0));
            }
            let mut high = back(&outer.over(), right);
            high.push((left.0, left.1, 0.0));
            for hole in holes {
                high.extend(hole.over());
                high.push((hole.x + hole.w, hole.y, 0.0));
            }
            vec![low, high]
        }
    }
}

struct Made {
    text: String,
    /// The layer of each contour that is drawn, and if it is a hole of the part.
    truth: Vec<(String, bool)>,
    /// Each outline is drawn, and no fill keeps away from one.
    good: bool,
}

/// One drawing. `whole` draws each outline.
fn make(seed: u64, whole: bool) -> Made {
    let mut dice = Dice(seed.wrapping_mul(7919).wrapping_add(17));
    let turn = if dice.one_in(3) { 0.0 } else { dice.between(0.0, std::f64::consts::TAU) };
    let (sin, cos) = turn.sin_cos();
    let place = |x: f64, y: f64| (x * cos - y * sin, x * sin + y * cos);
    let mut made = Made { text: String::new(), truth: Vec::new(), good: true };
    let mut contours: Vec<(Shape, usize, bool)> = Vec::new();
    let mut fills: Vec<(Shape, Vec<Shape>)> = Vec::new();
    for part in 0..1 + dice.below(3) {
        let plate = Shape { x: 140.0 * part as f64, y: 0.0, w: 60.0, h: dice.between(20.0, 40.0), round: false };
        let mut nest = vec![(plate, 0_usize)];
        let mut at = 0;
        while let Some((shape, depth)) = nest.get(at).copied() {
            at += 1;
            let room = shape.w.min(shape.h);
            if depth == 3 || (depth > 0 && dice.one_in(2)) {
                continue;
            }
            let count = if depth == 0 { 1 + dice.below(3) } else { 1 };
            let step = 2.0 * shape.w / count as f64;
            for k in 0..count {
                // An island can stand off the middle of its hole, on the line of the slit.
                let size = dice.between(0.3, 0.6) * room.min(step / 2.0);
                let off = if depth == 1 { dice.between(-0.3, 0.3) * (room - size) } else { 0.0 };
                let x = if depth == 0 { shape.x - shape.w + step * (k as f64 + 0.5) } else { shape.x };
                nest.push((Shape { x, y: shape.y + off, w: size, h: size, round: depth == 2 || dice.one_in(2) || shape.round }, depth + 1));
            }
        }
        let inside = |a: Shape, b: Shape| (a.x - b.x).abs() <= b.w && (a.y - b.y).abs() <= b.h && a.w < b.w;
        for &(shape, depth) in &nest {
            contours.push((shape, depth, whole || dice.below(5) < 3));
            if depth % 2 == 0 {
                fills.push((shape, nest.iter().filter(|(s, d)| *d == depth + 1 && inside(*s, shape)).map(|n| n.0).collect()));
            }
        }
    }
    let is_drawn = |s: Shape| contours.iter().any(|(c, _, drawn)| *drawn && c.x == s.x && c.y == s.y && c.w == s.w);
    for (i, (shape, depth, drawn)) in contours.iter().enumerate().filter(|(_, c)| c.2) {
        let layer = format!("c{i}");
        assert!(*drawn);
        let (x, y) = place(shape.x, shape.y);
        if shape.round {
            made.text += &circle(&layer, x, y, shape.w);
        } else {
            let corner = |(a, b): (f64, f64)| { let (x, y) = place(shape.x + a * shape.w, shape.y + b * shape.h); format!("10\n{x}\n20\n{y}\n") };
            let all: String = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(corner).concat();
            made.text += &format!("0\nLWPOLYLINE\n8\n{layer}\n90\n4\n70\n1\n{all}");
        }
        made.truth.push((layer, depth % 2 == 1));
    }
    for (outer, holes) in &fills {
        let needed = !is_drawn(*outer) || holes.iter().any(|h| !is_drawn(*h));
        if !needed && dice.one_in(3) {
            continue;
        }
        let form = [Form::Paths, Form::Slits, Form::Halves][dice.below(3) as usize];
        // A fill can keep away from a drawn hole.
        let gap = if dice.one_in(4) { 0.5 } else { 0.0 };
        let holes: Vec<Shape> = holes.iter().map(|h| h.grown(if is_drawn(*h) { gap } else { 0.0 })).collect();
        made.good &= !needed && (gap == 0.0 || holes.is_empty());
        let mut paths: Vec<String> = Vec::new();
        for walk in fill(*outer, &holes, form) {
            let moved: Walk = walk.iter().map(|(x, y, b)| { let (x, y) = place(*x, *y); (x + dice.between(-0.002, 0.002), y + dice.between(-0.002, 0.002), *b) }).collect();
            paths.push(poly(1, &moved));
        }
        if form == Form::Halves && dice.one_in(2) {
            made.text += &paths.iter().map(|p| hatch("fill", "", std::slice::from_ref(p))).collect::<String>();
        } else {
            made.text += &hatch("fill", "", &paths);
        }
    }
    made.text = drawing(4, "", &made.text);
    made
}

/// The sides of all the contours of a drawing.
#[derive(Default, Debug, PartialEq)]
struct Count {
    right: usize,
    /// Wrong, and it asks.
    asks: usize,
    /// Wrong with no question.
    turned: usize,
    /// Right, and it asks.
    asks_right: usize,
}

fn count(made: &Made) -> Count {
    let data = sketch(&made.text);
    let mut n = Count::default();
    for (layer, hole) in &made.truth {
        let id = data.chains().by_layer(layer)[0].id();
        let chain = data.chains().closed.iter().find(|c| c.id == id).expect("closed");
        let read = chain.nesting.as_ref().expect("a role").role == LoopRole::Hole;
        match (read == *hole, data.hatch_doubt(id).is_some()) {
            (true, false) => n.right += 1,
            (true, true) => n.asks_right += 1,
            (false, true) => n.asks += 1,
            (false, false) => n.turned += 1,
        }
    }
    n
}

#[test]
fn no_side_of_a_random_drawing_is_turned_with_no_question() {
    let (mut wrong, mut sum, mut asks_new, mut all_right) = (Vec::new(), Count::default(), 0, 0);
    for seed in 0..3000 {
        let made = make(seed, false);
        if made.truth.is_empty() {
            continue; // Only fills: there is nothing to cut.
        }
        let n = count(&made);
        if n.turned > 0 {
            wrong.push(seed);
        }
        if n.asks + n.turned == 0 {
            all_right += 1;
            asks_new += usize::from(n.asks_right > 0);
        }
        sum = Count { right: sum.right + n.right, asks: sum.asks + n.asks, turned: sum.turned + n.turned, asks_right: sum.asks_right + n.asks_right };
    }
    println!("contours: {sum:?}; drawings with each side right: {all_right}, of these ask: {asks_new}; turned: {wrong:?}");
    assert_eq!(wrong, [0_u64; 0]);
    assert!(sum.asks > 1000 && sum.right > 1000, "the drawings have both kinds: {sum:?}");
}

/// The control: each outline is drawn, and each fill goes to its edges.
#[test]
fn a_random_drawing_with_section_fills_in_drawn_outlines_asks_nothing() {
    let (mut drawings, mut asks) = (0, Vec::new());
    for seed in 0..1000 {
        let made = make(seed, true);
        if made.good {
            drawings += 1;
            let n = count(&made);
            assert_eq!(n.asks + n.turned, 0, "{seed}: the nesting knows each outline");
            if n.asks_right > 0 {
                asks.push(seed);
            }
        }
    }
    println!("good drawings: {drawings}, of these ask: {}", asks.len());
    assert!(drawings > 400);
    assert_eq!(asks, [0_u64; 0]);
}
