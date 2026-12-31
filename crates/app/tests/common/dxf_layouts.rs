//! #9675: the drawings in which each way out of a DXF text is followed, and the measure of a good
//! one: no plunge and no feed comes nearer to a contour than the tool permits, and each contour that
//! is cut is cut on its right side. For the 2D Contour, 2D Chamfer, Plasma Profile and Laser Profile
//! suites. The measure reads the whole of each move, not only its end: a lead that goes through an
//! island ends beside it (reviews 6566180687 and 5103135411 of #9707).
//! Provenance: our own made-up drawings in public ASCII DXF group codes.

#![allow(dead_code)] // each test binary uses part of it

use super::open_contours::{circle, drawing, lines, sides};
use camcraft_app::cl::{Move, MoveKind};

#[derive(Clone, Copy, Debug)]
pub enum Form {
    /// Centre and radius.
    Ring([f64; 3]),
    /// Lowest and highest corner.
    Rect([f64; 4]),
}

/// One closed contour. A hole is cut inside, each other one outside.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// `cut` for an outline, `holes`, or `stays` for an island in a hole.
    pub layer: &'static str,
    pub form: Form,
}

pub struct Layout {
    pub tag: &'static str,
    pub shapes: Vec<Shape>,
}

/// The layers of the part, in each layout that has them.
pub const PART: [&str; 3] = ["cut", "holes", "stays"];

fn rect(layer: &'static str, r: [f64; 4]) -> Shape {
    Shape { layer, form: Form::Rect(r) }
}

fn ring(layer: &'static str, c: [f64; 3]) -> Shape {
    Shape { layer, form: Form::Ring(c) }
}

pub fn layouts() -> Vec<Layout> {
    let plate = rect("cut", [20.0, 20.0, 140.0, 100.0]);
    let holes = [ring("holes", [40.0, 60.0, 8.0]), ring("holes", [120.0, 60.0, 9.0])];
    vec![
        Layout { tag: "holes", shapes: [&[plate][..], &holes].concat() },
        // An island that stays in a round hole.
        Layout {
            tag: "island",
            shapes: [&[plate][..], &holes, &[ring("holes", [80.0, 60.0, 14.0]), ring("stays", [80.0, 60.0, 5.0])]].concat(),
        },
        // An island in a window, with a hole of its own.
        Layout {
            tag: "hole-in-island",
            shapes: vec![
                rect("cut", [20.0, 20.0, 180.0, 120.0]),
                rect("holes", [80.0, 40.0, 130.0, 90.0]),
                ring("stays", [105.0, 65.0, 15.0]),
                ring("holes", [105.0, 65.0, 7.0]),
            ],
        },
        // A part in the window of another one, 6 mm from its wall.
        Layout {
            tag: "nested",
            shapes: vec![
                rect("cut", [20.0, 20.0, 180.0, 140.0]),
                rect("holes", [50.0, 40.0, 150.0, 120.0]),
                rect("stays", [56.0, 46.0, 144.0, 114.0]),
                ring("holes", [80.0, 80.0, 10.0]),
            ],
        },
        // Two parts, 6 mm apart.
        Layout {
            tag: "pair",
            shapes: vec![
                rect("cut", [20.0, 20.0, 80.0, 90.0]),
                ring("holes", [50.0, 55.0, 10.0]),
                rect("cut", [86.0, 20.0, 146.0, 90.0]),
                ring("holes", [116.0, 55.0, 10.0]),
            ],
        },
    ]
}

impl Layout {
    /// The drawing. `mark` adds an engraving line in the part, and `frames` closed frames round all.
    pub fn dxf(&self, mark: bool, frames: usize) -> String {
        let mut text = String::new();
        for s in &self.shapes {
            text += &match s.form {
                Form::Ring(c) => circle(s.layer, c),
                Form::Rect(r) => sides(s.layer, r, 0.0),
            };
        }
        if mark {
            text += &lines("mark", &[[24.0, 26.0, 34.0, 26.0]]);
        }
        for i in 0..frames {
            let d = 4.0 + 5.0 * i as f64;
            text += &sides("frame", [d, d, 200.0 - d, 160.0 - d], 0.0);
        }
        drawing(&text)
    }

    /// The layers of the part that this layout has, of those in `of`.
    pub fn layers(&self, of: &[&'static str]) -> Vec<&'static str> {
        of.iter().copied().filter(|l| self.shapes.iter().any(|s| s.layer == *l)).collect()
    }
}

impl Shape {
    /// The distance of `p` from the contour; below zero inside it.
    pub fn off(&self, [x, y]: [f64; 2]) -> f64 {
        match self.form {
            Form::Ring([cx, cy, r]) => (x - cx).hypot(y - cy) - r,
            Form::Rect([x0, y0, x1, y1]) => {
                let (dx, dy) = ((x0 - x).max(x - x1), (y0 - y).max(y - y1));
                if dx.max(dy) > 0.0 { dx.max(0.0).hypot(dy.max(0.0)) } else { dx.max(dy) }
            }
        }
    }

    /// Points on the right side of the contour, `r` from it.
    fn ride(&self, r: f64) -> Vec<[f64; 2]> {
        let r = if self.layer == "holes" { -r } else { r };
        match self.form {
            Form::Ring([cx, cy, own]) => {
                (0..48).map(|i| (f64::from(i) * 7.5).to_radians().sin_cos()).map(|(s, c)| [cx + (own + r) * c, cy + (own + r) * s]).collect()
            }
            Form::Rect([x0, y0, x1, y1]) => (0..12)
                .map(|i| 0.1 + 0.8 * f64::from(i) / 11.0)
                .flat_map(|t| {
                    let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
                    [[x, y0 - r], [x, y1 + r], [x0 - r, y], [x1 + r, y]]
                })
                .collect(),
        }
    }
}

/// Points of `m` in the plan, 0.05 mm apart, with its two ends.
fn walk(m: &Move) -> Vec<[f64; 2]> {
    let (a, b) = (m.from, m.to);
    let steps = |length: f64| (length / 0.05).ceil().max(1.0) as usize;
    let Some(arc) = m.arc else {
        let n = steps((b.x - a.x).hypot(b.y - a.y));
        return (0..=n).map(|i| i as f64 / n as f64).map(|t| [a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t]).collect();
    };
    let c = arc.center;
    let turn = std::f64::consts::TAU;
    let (from, to) = ((a.y - c.y).atan2(a.x - c.x), (b.y - c.y).atan2(b.x - c.x));
    let sweep = if arc.ccw { (to - from).rem_euclid(turn) } else { -(from - to).rem_euclid(turn) };
    let r = (a.x - c.x).hypot(a.y - c.y);
    let n = steps(r * sweep.abs());
    (0..=n).map(|i| from + sweep * i as f64 / n as f64).map(|t| [c.x + r * t.cos(), c.y + r * t.sin()]).collect()
}

/// What is wrong with a cut of the contours on the layers `cut`: nothing in a good one. The centre of
/// the tool rides `r` from a contour that is cut, and stays `clear` away from each other one.
pub fn faults(moves: &[Move], shapes: &[Shape], cut: &[&str], r: f64, clear: f64) -> Vec<String> {
    const SLACK: f64 = 0.03;
    let at: Vec<[f64; 2]> = moves.iter().filter(|m| m.kind != MoveKind::Rapid).flat_map(walk).collect();
    let mut wrong = Vec::new();
    for s in shapes {
        let taken = cut.contains(&s.layer);
        let need = if taken { r } else { clear };
        let near = at.iter().map(|p| s.off(*p).abs()).fold(f64::INFINITY, f64::min);
        if near < need - SLACK {
            wrong.push(format!("the tool comes to {near:.2} of {s:?}, and it needs {need}"));
        }
        if taken {
            let ride = s.ride(r);
            let on = ride.iter().filter(|q| at.iter().any(|p| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.08)).count();
            if on * 10 < ride.len() * 8 {
                wrong.push(format!("only {on} of {} places on the right side of {s:?} are cut", ride.len()));
            }
        }
    }
    wrong
}

/// The measure finds a lead that goes through an island and ends beside it, and a hole that is cut
/// on its outside.
pub fn the_measure_finds_a_bad_cut() {
    use camcraft_app::geo2d::Point2;
    use camcraft_app::geometry::Point3;
    let shapes = [ring("holes", [80.0, 60.0, 14.0]), ring("stays", [80.0, 60.0, 5.0])];
    let round = |r: f64| {
        let (a, b) = (Point3::new(80.0 + r, 60.0, 0.0), Point3::new(80.0 - r, 60.0, 0.0));
        [(a, b), (b, a)].map(|(a, b)| Move::new(MoveKind::Feed, a, b, None).with_arc(Point2::new(80.0, 60.0), false))
    };
    assert_eq!(faults(&round(12.0), &shapes, &["holes"], 2.0, 2.0), Vec::<String>::new());
    let through = Move::new(MoveKind::Feed, Point3::new(80.0, 48.0, 0.0), Point3::new(80.0, 72.0, 0.0), None);
    let bad = faults(&[round(12.0).to_vec(), vec![through]].concat(), &shapes, &["holes"], 2.0, 2.0);
    assert!(bad.len() == 1 && bad[0].contains("stays"), "{bad:?}");
    let plunge = Move::new(MoveKind::Plunge, Point3::new(80.0, 60.0, 5.0), Point3::new(80.0, 60.0, 0.0), None);
    assert_eq!(faults(&[round(12.0).to_vec(), vec![plunge]].concat(), &shapes[1..], &[], 2.0, 6.0).len(), 1);
    let outside = faults(&round(16.0), &shapes, &["holes"], 2.0, 2.0);
    assert!(outside.len() == 1 && outside[0].contains("right side"), "{outside:?}");
}
