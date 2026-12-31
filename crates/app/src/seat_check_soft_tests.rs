//! How deep a nest is open from the face of its jaw (#9470).
//! Provenance: our own geometry of a circle and of straight walls.

use super::*;

fn outline(points: &[[f64; 2]]) -> NestShape {
    NestShape::Outline { loops: vec![points.to_vec()] }
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} is not {want}");
}

#[test]
fn a_circle_is_open_to_its_lower_end() {
    let circle = |y: f64| NestShape::Circle { diameter: 50.0, centre: [0.0, y] };
    // 3-4-5: at x 15 the wall is 20 from the middle, at x 7 it is 24.
    near(open_depth(&circle(0.0), (-15.0, 7.0)), 20.0);
    near(open_depth(&circle(-5.0), (-7.0, 15.0)), 15.0);
    // Steel stands at the face beside the bore, or the bar is longer than it.
    near(open_depth(&circle(21.0), (-15.0, 0.0)), 0.0);
    near(open_depth(&circle(0.0), (-26.0, 0.0)), 0.0);
    near(open_depth(&circle(-30.0), (-7.0, 7.0)), 0.0);
}

/// The clearance is cut on each side of the shape, at its ends also.
#[test]
fn a_nest_is_as_open_as_it_is_cut() {
    let cut = |shape: NestShape, clearance: f64| Nest { shape, depth: 5.0, clearance }.cut().expect("a pocket");
    // 7-24-25 on a radius of 24.5 + 0.5.
    let bore = NestShape::Circle { diameter: 49.0, centre: [0.0, 0.0] };
    near(open_depth(&cut(bore, 0.5), (-7.0, 7.0)), 24.0);
    let close = |got: f64, want: f64| assert!((got - want).abs() < 1e-3, "{got} is not {want}");
    let square = |y: f64| outline(&[[-30.0, y], [30.0, y], [30.0, 5.0], [-30.0, 5.0]]);
    close(open_depth(&cut(square(-1.0), 0.0), (-20.0, 20.0)), 5.0);
    close(open_depth(&cut(square(-1.0), 0.5), (-20.0, 20.0)), 5.5);
    // A round corner is cut in short chords: never deeper than the arc.
    let corner = open_depth(&cut(square(-1.0), 0.5), (-30.4, 30.4));
    let arc = 5.0 + 0.09_f64.sqrt();
    assert!(corner <= arc + 1e-9 && corner > arc - 0.02, "{corner} is not just under {arc}");
    close(open_depth(&cut(square(-1.0), 0.5), (-30.6, 30.6)), 0.0);
    // One that starts behind the face, and one that its clearance opens there.
    close(open_depth(&cut(square(0.8), 0.5), (-20.0, 20.0)), 0.0);
    close(open_depth(&cut(square(0.3), 0.5), (-20.0, 20.0)), 5.5);
}

#[test]
fn an_outline_is_open_to_its_nearest_wall() {
    let slope = outline(&[[-30.0, 0.0], [30.0, 0.0], [30.0, 4.0], [-30.0, 10.0]]);
    near(open_depth(&slope, (-20.0, 20.0)), 5.0);
    near(open_depth(&slope, (-20.0, 0.0)), 7.0);
    near(open_depth(&slope, (0.0, 31.0)), 0.0);
    near(open_depth(&slope, (40.0, 50.0)), 0.0);
    near(open_depth(&slope, (5.0, 5.0)), 0.0);
    // A tooth between the ends of the bar, and one that comes to the face.
    let tooth = |y: f64| outline(&[[-30.0, -1.0], [30.0, -1.0], [30.0, 9.0], [1.0, 9.0], [0.0, y], [-1.0, 9.0], [-30.0, 9.0]]);
    near(open_depth(&tooth(3.0), (-20.0, 20.0)), 3.0);
    near(open_depth(&tooth(3.0), (2.0, 20.0)), 9.0);
    near(open_depth(&tooth(0.0), (-20.0, 20.0)), 0.0);
    // A nest that starts behind the face.
    near(open_depth(&outline(&[[-30.0, 2.0], [30.0, 2.0], [30.0, 9.0], [-30.0, 9.0]]), (-20.0, 20.0)), 0.0);
}

#[test]
fn an_island_of_steel_in_a_nest_is_a_wall() {
    let square = |x: f64, y0: f64, y1: f64| vec![[-x, y0], [x, y0], [x, y1], [-x, y1]];
    let nest = |y0: f64| NestShape::Outline { loops: vec![square(30.0, -1.0, 9.0), square(5.0, y0, 6.0)] };
    near(open_depth(&nest(4.0), (-20.0, 20.0)), 4.0);
    near(open_depth(&nest(4.0), (6.0, 20.0)), 9.0);
    near(open_depth(&nest(-0.5), (-20.0, 20.0)), 0.0);
    near(open_depth(&nest(-0.5), (-4.0, 4.0)), 0.0);
}
