//! Cutter radius compensation at radius 0, at tangent joins and at cusps (#2223).
//! Provenance: plane offset geometry; G41/G42/G40 from RS-274/NGC (NISTIR 6556 §3.5.16).
//! The contours are invented. At radius 0 (wear mode: the NC path is already the cutter
//! centre) the centre path is the programmed path, move for move. Each expected point is
//! worked by hand from the NC words, never read from parser output.

use std::f64::consts::TAU;

use camcraft_cl::cl::Move;
use camcraft_gcode::ParsedProgram;

use crate::cutter_comp::{arc, assert_centre_path, line, with_d, Want};
use crate::parse_in_time;

type P = (f64, f64);

/// An S-curve: a G3 arc about (0, 0) of radius 3 from (0, -3) to `p`, a tangent G2 arc
/// (centre `p` + `ij`) to `q`, and a line from `q` back to `e`, which reverses at `q`.
struct SCurve {
    p: P,
    ij: P,
    q: P,
    e: P,
}

/// The S-curves at 37, 60, 100 and 150 degrees on the 3 mm circle. The NC words have three
/// decimals, so the arcs end up to 4e-4 mm off their circles and the tangent joins turn by
/// up to 4e-4 rad.
const S_CURVES: [SCurve; 4] = [
    SCurve { p: (2.396, 1.805), ij: (1.198, 0.903), q: (2.213, 3.294), e: (0.259, -1.308) },
    SCurve { p: (1.5, 2.598), ij: (0.75, 1.299), q: (0.75, 3.897), e: (0.75, -1.103) },
    SCurve { p: (-0.521, 2.954), ij: (-0.26, 1.477), q: (-1.93, 3.467), e: (1.283, -0.363) },
    SCurve { p: (-2.598, 1.5), ij: (-1.299, 0.75), q: (-3.897, 0.75), e: (1.103, 0.75) },
];

impl SCurve {
    fn nc(&self) -> String {
        let SCurve { p, ij, q, e } = self;
        format!(
            "G21 G90 G17\nG0 X-10. Y-10. Z5.\nG1 Z-1. F100.\nG41 D1 X0. Y-3.5\nG1 X0. Y-3.\n\
             G3 X{} Y{} I0. J3.\nG2 X{} Y{} I{} J{}\nG1 X{} Y{}\nG40 X-10. Y10.\nG0 Z5.\nM30",
            p.0, p.1, q.0, q.1, ij.0, ij.1, e.0, e.1
        )
    }

    fn g2_centre(&self) -> P {
        (self.p.0 + self.ij.0, self.p.1 + self.ij.1)
    }

    /// The programmed contour between the engage and the cancel.
    fn contour(&self) -> Vec<Want> {
        vec![
            line(5, (0.0, -3.5), (0.0, -3.0)),
            arc(6, (0.0, -3.0), self.p, (0.0, 0.0), true),
            arc(7, self.p, self.q, self.g2_centre(), false),
            line(8, self.q, self.e),
        ]
    }
}

fn parse_r(nc: &str, r: f64) -> ParsedProgram {
    match parse_in_time(nc, &with_d(&[(1, r)])) {
        Ok(p) => p,
        Err(e) => panic!("refused at radius {r}: {e}\n{nc}"),
    }
}

#[test]
fn at_radius_zero_s_curves_run_the_programmed_path() {
    for s in &S_CURVES {
        let p = parse_r(&s.nc(), 0.0);
        let mut want = vec![line(4, (-10.0, -10.0), (0.0, -3.5))];
        want.extend(s.contour());
        want.push(line(9, s.e, (-10.0, 10.0)));
        assert_centre_path(&p, 4, 9, &want);
    }
}

/// Line, G3, line, G3, G2, line: every join is tangent when `xe` is 15. With `xe` 15.001 the
/// first arc ends 0.001 mm off its circle and the G3 to G2 join turns by 2e-4 rad.
fn rounded_nc(xe: f64) -> String {
    format!(
        "G21 G90 G17\nG0 X-5. Y-5. Z5.\nG1 Z-1. F100.\nG41 D1 X0. Y0.\nG1 X10. Y0.\nG3 X{xe} Y5. I0. J5.\n\
         G1 Y10.\nG3 X10. Y15. I-5. J0.\nG2 X5. Y20. I0. J5.\nG1 Y25.\nG40 X-5. Y30.\nG0 Z5.\nM30"
    )
}

/// The centre path of `rounded_nc(xe)` at radius `r` (G41), by hand. Each arc ends on the
/// ray from its centre through its programmed end, `r` inside it (G3) or outside it (G2).
/// A tangent join gets no corner element: the next move starts where the last one ends.
fn rounded_want(xe: f64, r: f64) -> Vec<Want> {
    let c2 = (xe - 5.0, 10.0);
    let r2 = ((15.0 - xe).powi(2) + 25.0).sqrt();
    let k = 1.0 - r / r2;
    let end2 = (c2.0 + (15.0 - xe) * k, c2.1 + 5.0 * k);
    vec![
        line(4, (-5.0, -5.0), (0.0, r)),
        line(5, (0.0, r), (10.0, r)),
        arc(6, (10.0, r), (xe - r, 5.0), (10.0, 5.0), true),
        line(7, (xe - r, 5.0), (xe - r, 10.0)),
        arc(8, (xe - r, 10.0), end2, c2, true),
        arc(9, end2, (5.0 - r, 20.0), (10.0, 20.0), false),
        line(10, (5.0 - r, 20.0), (5.0 - r, 25.0)),
        line(11, (5.0 - r, 25.0), (-5.0, 30.0)),
    ]
}

#[test]
fn at_radius_zero_tangent_and_near_tangent_joins_run_the_programmed_path() {
    for xe in [15.0, 15.001] {
        let p = parse_r(&rounded_nc(xe), 0.0);
        assert_centre_path(&p, 4, 11, &rounded_want(xe, 0.0));
    }
}

/// Tangent line-arc and arc-arc joins need no corner element and are not refused, at a
/// small and at a common radius.
#[test]
fn tangent_and_near_tangent_joins_get_no_corner_element() {
    for xe in [15.0, 15.001] {
        for r in [0.01, 1.0] {
            let p = parse_r(&rounded_nc(xe), r);
            assert_centre_path(&p, 4, 11, &rounded_want(xe, r));
        }
    }
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The angle of `a` about `c` past `t0`, in the sense of the arc, in [0, TAU).
fn turned(a: P, c: P, t0: f64, ccw: bool) -> f64 {
    let t = (a.1 - c.1).atan2(a.0 - c.0);
    (if ccw { t - t0 } else { t0 - t }).rem_euclid(TAU)
}

/// Points along a line or arc from `a` to `b`. On an arc the radius runs linearly from the
/// start radius to the end radius, as a control runs an arc whose ends are off its circle.
fn along(a: P, b: P, arc: Option<(P, bool)>, f: f64) -> P {
    let Some((c, ccw)) = arc else {
        return (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
    };
    let t0 = (a.1 - c.1).atan2(a.0 - c.0);
    let t = t0 + if ccw { 1.0 } else { -1.0 } * f * turned(b, c, t0, ccw);
    let rad = dist(a, c) + f * (dist(b, c) - dist(a, c));
    (c.0 + rad * t.cos(), c.1 + rad * t.sin())
}

/// The distance from `x` to one programmed element.
fn dist_to(w: &Want, x: P) -> f64 {
    let Some((c, ccw)) = w.arc else {
        let d = (w.to.0 - w.from.0, w.to.1 - w.from.1);
        let l2 = d.0 * d.0 + d.1 * d.1;
        let f = (((x.0 - w.from.0) * d.0 + (x.1 - w.from.1) * d.1) / l2).clamp(0.0, 1.0);
        return dist(x, along(w.from, w.to, None, f));
    };
    let t0 = (w.from.1 - c.1).atan2(w.from.0 - c.0);
    let (sweep, at) = (turned(w.to, c, t0, ccw), turned(x, c, t0, ccw));
    if at <= sweep {
        (dist(x, c) - dist(along(w.from, w.to, w.arc, at / sweep), c)).abs()
    } else {
        dist(x, w.from).min(dist(x, w.to))
    }
}

fn xy(m: &Move) -> (P, P, Option<(P, bool)>) {
    let a = m.arc.map(|a| ((a.center.x, a.center.y), a.ccw));
    ((m.from.x, m.from.y), (m.to.x, m.to.y), a)
}

/// At radius 0.01 the S-curves are not refused, and each point of each centre move of the
/// contour is 0.01 mm from the programmed contour: no closer (a gouge), no farther (a lost
/// offset). The tolerance 5e-4 mm covers the arc ends that lie off their circles.
#[test]
fn at_a_small_radius_s_curves_keep_the_radius_from_the_contour() {
    let r = 0.01;
    for s in &S_CURVES {
        let p = parse_r(&s.nc(), r);
        let contour = s.contour();
        let sec = &p.sections[0];
        for (m, l) in sec.toolpath.moves.iter().zip(&sec.move_lines).filter(|(_, l)| (5..=8).contains(*l)) {
            let (a, b, arc) = xy(m);
            for i in 0..=32 {
                let x = along(a, b, arc, f64::from(i) / 32.0);
                let d = contour.iter().map(|w| dist_to(w, x)).fold(f64::INFINITY, f64::min);
                assert!((d - r).abs() <= 5e-4, "S-curve to {:?}: line {l} point {x:?} is {d} mm from the contour", s.q);
            }
        }
    }
}

/// A cusp: a G2 arc about (0, 5) of radius 5 ends at (0, 0) heading -X, and the line goes
/// back along +X. Under G41 (r = 1) the cutter is outside the circle and above the line, in
/// the thin space between them: an inside corner. The offset circle of radius 6 meets the
/// offset line y = 1 at x = sqrt(36 - 16) = sqrt(20), on both elements. A roll about the cusp
/// would put the cutter inside the circle (a gouge).
#[test]
fn a_cusp_into_the_space_between_arc_and_line_is_an_inside_corner() {
    let nc = "G21 G90 G17\nG0 X15. Y5. Z0.\nG1 G41 X5. Y5. D1 F300\nG2 X0. Y0. I-5. J0.\nG1 X10.\nG40 X10. Y-5.\nM30";
    let p = parse_r(nc, 1.0);
    let x = 20.0_f64.sqrt();
    assert_centre_path(&p, 3, 6, &[
        line(3, (15.0, 5.0), (6.0, 5.0)),
        arc(4, (6.0, 5.0), (x, 1.0), (0.0, 5.0), false),
        line(5, (x, 1.0), (10.0, 1.0)),
        line(6, (10.0, 1.0), (10.0, -5.0)),
    ]);
}

/// The same cusp under G42: the cutter is inside the circle and below the line, and rolls
/// counter-clockwise about the cusp from (0, 1) to (0, -1), round the tip of the part.
#[test]
fn a_cusp_round_the_tip_of_the_part_is_an_outside_corner() {
    let nc = "G21 G90 G17\nG0 X15. Y5. Z0.\nG1 G42 X5. Y5. D1 F300\nG2 X0. Y0. I-5. J0.\nG1 X10.\nG40 X10. Y-5.\nM30";
    let p = parse_r(nc, 1.0);
    assert_centre_path(&p, 3, 6, &[
        line(3, (15.0, 5.0), (4.0, 5.0)),
        arc(4, (4.0, 5.0), (0.0, 1.0), (0.0, 5.0), false),
        arc(4, (0.0, 1.0), (0.0, -1.0), (0.0, 0.0), true),
        line(5, (0.0, -1.0), (10.0, -1.0)),
        line(6, (10.0, -1.0), (10.0, -5.0)),
    ]);
}

/// At radius 0 a lead-in and a lead-out of 0.01 mm are not shorter than the radius, and an
/// inside arc of radius 1 is larger than it: none is refused, and the path is as programmed.
#[test]
fn at_radius_zero_a_short_engage_and_cancel_and_a_small_inside_arc_are_accepted() {
    let short = "G21 G90 G17\nG0 X0. Y-0.01 Z0.\nG1 G41 X0. Y0. D1 F300\nX10.\nG40 Y-0.01\nM30";
    let p = parse_r(short, 0.0);
    assert_centre_path(&p, 3, 5, &[
        line(3, (0.0, -0.01), (0.0, 0.0)),
        line(4, (0.0, 0.0), (10.0, 0.0)),
        line(5, (10.0, 0.0), (10.0, -0.01)),
    ]);
    let inside = "G21 G90 G17\nG0 X1. Y-5. Z0.\nG1 G41 X1. Y0. D1 F300\nG3 X-1. Y0. I-1. J0.\nG1 G40 X-1. Y-5.\nM30";
    let p = parse_r(inside, 0.0);
    assert_centre_path(&p, 3, 5, &[
        line(3, (1.0, -5.0), (1.0, 0.0)),
        arc(4, (1.0, 0.0), (-1.0, 0.0), (0.0, 0.0), true),
        line(5, (-1.0, 0.0), (-1.0, -5.0)),
    ]);
}
