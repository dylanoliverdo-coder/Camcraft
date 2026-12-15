//! #6366: `Loop::crosses_itself` answers with a typed bool where `Region::new`
//! refuses a loop that crosses itself. A bow-tie and a pentagram cross, a square
//! does not, and the answer agrees with `Region::new` for a loop that only
//! touches itself at one vertex.

use camcraft_geometry::geo2d::{Loop, Point2, Region};

fn lp(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("fixture loop")
}

#[test]
fn a_bow_tie_crosses_itself() {
    let bow = lp(&[(0.0, 0.0), (2.0, 2.0), (2.0, 0.0), (0.0, 2.0)]);
    assert_eq!(bow.crosses_itself(), Ok(true));
    assert!(Region::new(vec![bow]).is_err(), "Region::new refuses what crosses_itself names");
}

#[test]
fn a_square_does_not_cross_itself() {
    let square = lp(&[(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)]);
    assert_eq!(square.crosses_itself(), Ok(false));
    // The winding does not matter.
    let cw = lp(&[(0.0, 0.0), (0.0, 2.0), (2.0, 2.0), (2.0, 0.0)]);
    assert_eq!(cw.crosses_itself(), Ok(false));
}

#[test]
fn a_pentagram_crosses_itself_by_even_odd_not_by_winding() {
    // The centre of the star winds twice: a non-zero fill hides it, even-odd leaves a hole.
    let r = 10.0_f64;
    let pts: Vec<(f64, f64)> = [0usize, 2, 4, 1, 3]
        .iter()
        .map(|&k| {
            let a = std::f64::consts::FRAC_PI_2 + k as f64 * std::f64::consts::TAU / 5.0;
            (r * a.cos(), r * a.sin())
        })
        .collect();
    assert_eq!(lp(&pts).crosses_itself(), Ok(true));
}

#[test]
fn a_loop_that_touches_itself_at_a_vertex_gives_the_answer_that_region_new_gives() {
    // Two triangles joined at the vertex (1, 1): the edges meet but do not cross.
    let touch = lp(&[(0.0, 0.0), (2.0, 0.0), (1.0, 1.0), (2.0, 2.0), (0.0, 2.0), (1.0, 1.0)]);
    let answer = touch.crosses_itself().expect("a finite loop");
    assert_eq!(answer, Region::new(vec![touch]).is_err(), "crosses_itself must agree with Region::new");
}
