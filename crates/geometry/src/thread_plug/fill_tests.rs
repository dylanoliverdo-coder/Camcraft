//! Unit pins of the end-face fill (#6374 S5): each refusal arm of `fill`
//! is reached with hand-made loops in the plane z = 0.

use super::{fill, FaceLoop};
use crate::geometry::Point3;
use crate::thread_plug::PlugCause;

/// Loops from 2D outlines; `circle` marks the bore circle loops.
fn setup(outlines: &[(&[[f64; 2]], bool)]) -> (Vec<Point3>, Vec<FaceLoop>) {
    let mut pos = Vec::new();
    let mut loops = Vec::new();
    for (pts, circle) in outlines {
        let start = pos.len();
        pos.extend(pts.iter().map(|p| Point3::new(p[0], p[1], 0.0)));
        loops.push(FaceLoop { ids: (start..pos.len()).collect(), circle: circle.then_some(0) });
    }
    (pos, loops)
}

const UP: Point3 = Point3 { x: 0.0, y: 0.0, z: 1.0 };

fn square(c: [f64; 2], h: f64, ccw: bool) -> Vec<[f64; 2]> {
    let mut v = vec![[c[0] - h, c[1] - h], [c[0] + h, c[1] - h], [c[0] + h, c[1] + h], [c[0] - h, c[1] + h]];
    if !ccw {
        v.reverse();
    }
    v
}

fn circle(r: f64) -> Vec<[f64; 2]> {
    (0..32).map(|k| {
        let a = std::f64::consts::TAU * k as f64 / 32.0;
        [r * a.cos(), r * a.sin()]
    }).collect()
}

fn cause(outlines: &[(&[[f64; 2]], bool)], n: Point3, max: usize) -> PlugCause {
    let (pos, loops) = setup(outlines);
    fill(&pos, n, loops, &[], 9, max).expect_err("refused").cause
}

#[test]
fn a_plain_face_with_a_bore_fills() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    let (pos, loops) = setup(&[(&outer, false), (&c, true)]);
    let tris = fill(&pos, UP, loops, &[], 9, 100).expect("filled");
    assert_eq!(tris.len(), 4 + 32);
}

#[test]
fn too_many_vertices_refuse() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    assert_eq!(cause(&[(&outer, false), (&c, true)], UP, 35), PlugCause::FaceTooLarge);
}

#[test]
fn a_zero_normal_refuses() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    assert_eq!(cause(&[(&outer, false), (&c, true)], Point3::ZERO, 100), PlugCause::FillFailed);
}

#[test]
fn a_flat_loop_refuses() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    let flat = [[3.0, 3.0], [3.5, 3.0], [4.0, 3.0]];
    assert_eq!(cause(&[(&outer, false), (&c, true), (&flat, false)], UP, 100), PlugCause::FillFailed);
}

#[test]
fn a_loop_inside_the_circle_refuses() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    let inner = square([0.2, 0.0], 0.1, false);
    assert_eq!(cause(&[(&outer, false), (&c, true), (&inner, false)], UP, 100), PlugCause::CircleNearLoop);
}

#[test]
fn a_circle_inside_another_hole_refuses() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    let around = square([0.0, 0.0], 2.0, false);
    assert_eq!(cause(&[(&outer, false), (&c, true), (&around, false)], UP, 100), PlugCause::CircleNearLoop);
}

#[test]
fn a_circle_near_another_loop_refuses() {
    let (outer, c) = (square([0.0, 0.0], 5.0, true), circle(1.0));
    let close = square([1.1, 0.0], 0.06, false);
    assert_eq!(cause(&[(&outer, false), (&c, true), (&close, false)], UP, 100), PlugCause::CircleNearLoop);
}

#[test]
fn a_hole_without_an_outer_loop_refuses() {
    let c = circle(1.0);
    let hole = square([3.0, 3.0], 0.5, false);
    assert_eq!(cause(&[(&c, true), (&hole, false)], UP, 100), PlugCause::FillFailed);
}

#[test]
fn a_hole_inside_a_hole_refuses() {
    // No bridge can reach the inner hole: every path to the outer loop
    // crosses the hole around it.
    let outer = square([0.0, 0.0], 5.0, true);
    let (big, small) = (square([0.0, 0.0], 3.0, false), square([0.0, 0.0], 1.0, false));
    assert_eq!(cause(&[(&outer, false), (&big, false), (&small, false)], UP, 100), PlugCause::FillFailed);
}
