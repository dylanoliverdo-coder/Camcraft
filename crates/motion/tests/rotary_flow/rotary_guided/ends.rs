//! The steep end law of Rotary Guided (#7176): a pass that meets a
//! steep end face - a radius change of more than the ball radius
//! between neighbouring stations that the pass never comes back from -
//! stops at the last station before it. The steep span and all past it
//! are left uncut and named in the notes; the rest of the program is
//! planned. Read independently of the kernel: every emitted cut run
//! keeps the jump law (no two centres within half a ball radius along
//! the axis differ in radius by more than the ball radius), and the
//! swept ball clears the part. A pass whose last station meets the
//! end face beside the ball, at or above its equator, stops before
//! that station as well. A flute crossing keeps its refusal
//! (`flutes`), and so does a pocket the pass comes back from
//! (`containment`).
//!
//! Provenance: our own fixtures - an oval bar cut off by a tilted
//! plane, and a bar with a spigot - built here from plane geometry.

use camcraft_motion::geometry::Triangle;

use super::parts::*;

/// An oval bar about world Z - semi-axes `a` along X and `b` along Y -
/// from station 0 (a square end) to the plane `z = l0 + t * x` (an
/// angled end).
fn oval_bar(a: f64, b: f64, l0: f64, t: f64, nv: usize, nth: usize) -> Vec<Triangle> {
    bar(&|th: f64| a * b / ((b * th.cos()).hypot(a * th.sin())), l0, t, nv, nth)
}

/// A stadium bar about world Z - flats at `y = +-h`, half circles of
/// radius `h` about `x = +-c` - ended as [`oval_bar`] is.
fn stadium_bar(c: f64, h: f64, l0: f64, t: f64, nv: usize, nth: usize) -> Vec<Triangle> {
    let rim = |th: f64| {
        let (dx, dy) = (th.cos(), th.sin());
        // The ray from the axis meets a flat, or else a half circle.
        let flat = if dy.abs() > 1e-12 { h / dy.abs() } else { f64::INFINITY };
        if (flat * dx).abs() <= c {
            return flat;
        }
        let q = c * dx.signum();
        dx * q + (h * h - q * q * dy * dy).sqrt()
    };
    bar(&rim, l0, t, nv, nth)
}

/// A bar about world Z whose section is `rim(theta)`, from station 0
/// (a square end) to the plane `z = l0 + t * x` (an angled end). Both
/// ends are capped by fans: the square end to the axis at station 0,
/// the angled end to `(0, 0, l0)` on its plane.
fn bar(rim: &dyn Fn(f64) -> f64, l0: f64, t: f64, nv: usize, nth: usize) -> Vec<Triangle> {
    let at = |i: usize, j: usize| {
        let th = TAU * (j % nth) as f64 / nth as f64;
        let r = rim(th);
        let top = l0 + t * r * th.cos();
        gp(r, th, top * i as f64 / nv as f64)
    };
    let mut out = Vec::with_capacity(2 * nv * nth + 2 * nth);
    for i in 0..nv {
        for j in 0..nth {
            let (p, q, r, s) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
            out.push(Triangle::new(p, q, r));
            out.push(Triangle::new(p, r, s));
        }
    }
    let (c0, c1) = (p3(0.0, 0.0, 0.0), p3(0.0, 0.0, l0));
    for j in 0..nth {
        out.push(Triangle::new(c0, at(0, j + 1), at(0, j)));
        out.push(Triangle::new(c1, at(nv, j), at(nv, j + 1)));
    }
    out
}

/// The jump law over every emitted cut run, read from the posted
/// moves alone: the largest radius change between two centres of one
/// run within half a ball radius `r` along the axis.
fn worst_jump(path: &camcraft_motion::cl::Toolpath, r: f64) -> f64 {
    let mut worst = 0.0f64;
    for run in runs(path, r) {
        for (i, a) in run.iter().enumerate() {
            for b in &run[i + 1..] {
                if (b.z - a.z).abs() <= 0.5 * r {
                    worst = worst.max((cyl(*b).1 - cyl(*a).1).abs());
                }
            }
        }
    }
    worst
}

#[test]
fn an_oval_bar_with_an_angled_end_plans_and_names_the_steep_span_it_leaves() {
    // The reporter's part family: an oval bar (20 by 14 mm) whose end
    // is cut off by a plane tilted 27 degrees off square, under a
    // quarter-inch ball. On origin/main the first pass to meet the
    // face refused the whole program as "a flight or a flute".
    let facets = oval_bar(10.0, 7.0, 30.0, 0.5, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let path = match plan(&[helix(14.0, 400.0, 0.0, 30.0)], &facets, &params(&tool, None)) {
        Ok(path) => path,
        Err(e) => panic!("the angled end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    assert!(notes.contains("the steep span and all past it are left uncut"), "{notes}");
    // Each stop is named by its pass, its station and its radius change.
    assert!(notes.contains(" mm (") && notes.contains(": pass "), "{notes}");
    assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn a_square_end_face_inside_the_pass_span_stops_every_pass_before_it() {
    // A bar of radius 10 to station 30, then a spigot of radius 4 to
    // station 40: the square end face of the bar stands inside the
    // passes' span. On origin/main every pass refused at it.
    let mut facets = body(|_, _| 10.0, 0.0, 30.0, 8, 64);
    facets.extend(body(|_, _| 4.0, 30.0, 40.0, 8, 64));
    let tool = ball(4.0);
    let r = 2.0;
    let path = match plan(&[helix(12.0, 300.0, 0.0, 40.0)], &facets, &params(&tool, Some(1.5))) {
        Ok(path) => path,
        Err(e) => panic!("the square end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    // No centre goes down the face: every cut centre stands on the bar,
    // at most one ball radius past its end, over its rim.
    for run in runs(&path, r) {
        for q in run {
            assert!(q.z <= 30.0 + r + 1e-6, "a cut centre stands on the spigot at {q:?}");
            assert!(cyl(q).1 > 10.0, "a cut centre stands below the bar's rim at {q:?}");
        }
    }
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn an_end_that_thins_past_the_ball_stops_the_passes_that_reach_it() {
    // A 45-degree end: on part of the turn the face is shallow enough
    // to follow, down to where the ball would cross the rotation axis.
    // Those passes stop at the last station before, and the notes say
    // why; on origin/main the first axis crossing refused the program.
    let facets = oval_bar(10.0, 7.0, 30.0, 1.0, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let path = match plan(&[helix(14.0, 400.0, 0.0, 30.0)], &facets, &params(&tool, None)) {
        Ok(path) => path,
        Err(e) => panic!("the thinning end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("stop where the end of the part is thinner than the ball"), "{notes}");
    assert!(notes.contains("the ball would cross the rotation axis, and the end past them is left uncut"), "{notes}");
    for run in runs(&path, r) {
        for q in run {
            assert!(cyl(q).1 > r, "a cut centre stands within a ball radius of the axis at {q:?}");
        }
    }
    let w = worst_jump(&path, r);
    assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn an_angled_end_beside_the_ball_stops_the_passes_that_meet_it_on_the_flank() {
    // The same oval bar under an eighth-inch ball. Where the 27-degree
    // end crosses a pass at a slant, the last station the pass keeps
    // meets the end face beside the ball, 90 degrees from the tool tip:
    // at a grid station when the pass runs straight along the axis, and
    // between grid stations, inside the walk, under a 400 mm helix. On
    // the #7176 jump stop alone the contact guard refused the whole
    // program there ("touches the part at or above the ball's equator
    // at axial station 31.111 mm", and 31.099 mm); now the pass stops
    // before it.
    let facets = oval_bar(10.0, 7.0, 30.0, 0.5, 30, 96);
    let tool = ball(3.175);
    let r = 1.5875;
    let mut p = params(&tool, None);
    p.clearance = 40.0;
    for guide in [curve(30.0, |_| 0.3, -1.0, 45.0, 50), helix(30.0, 400.0, -1.0, 45.0)] {
        let path = match plan(&[guide], &facets, &p) {
            Ok(path) => path,
            Err(e) => panic!("the angled end refuses the program on the ball's flank: {e}"),
        };
        let notes = path.notes.join("\n");
        assert!(notes.contains("pass end(s) stop beside an end face"), "{notes}");
        assert!(notes.contains("touches the ball at or above its equator"), "{notes}");
        assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
        let w = worst_jump(&path, r);
        assert!(w <= r + 1e-9, "a cut run changes {w} mm in radius within half a ball radius");
        no_swept_gouge(&path, &facets, r);
    }
}

#[test]
fn a_slanted_end_the_pass_rides_down_is_followed_while_its_fall_is_not_steep() {
    // A stadium bar (flats 14 mm apart, 30 mm across) with a 27-degree
    // end under a quarter-inch ball and a 200 mm helix: a pass rides
    // down the slanted face, and its walked centres fall about 3.2 mm
    // within half a ball radius of axial travel, past the ball radius.
    // On the axial law (#7176) the pass stopped there, beside the face.
    // Along the cylinder that fall spans about 1.7 mm of travel, under
    // the law's twice (#7340). The pass follows it and stops at the
    // steep step past it, named in the notes.
    let facets = stadium_bar(8.0, 7.0, 30.0, 0.5, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let mut p = params(&tool, None);
    p.clearance = 40.0;
    let path = match plan(&[helix(30.0, 200.0, -1.0, 45.0)], &facets, &p) {
        Ok(path) => path,
        Err(e) => panic!("the slanted end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop before a steep end face or wall"), "{notes}");
    assert!(!notes.contains("stop beside an end face"), "{notes}");
    assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
    let w = worst_climb(&path, r);
    assert!(w <= 1.0 + 1e-9, "a cut run climbs {w} times the law");
    no_swept_gouge(&path, &facets, r);
}

#[test]
fn a_slanted_end_whose_walk_falls_steeply_stops_the_pass_beside_it() {
    // The stadium bar with a 22-degree end under a quarter-inch ball and
    // a 150 mm helix: at the grid stations the pass rides down the end
    // inside the jump law, but its walked centres between them fall
    // more than the ball radius and more than twice their travel along
    // the cylinder, and never come back. The pass stops before that
    // span, beside the face (#7176), as the window jump law reads it.
    let facets = stadium_bar(8.0, 7.0, 30.0, 0.4, 30, 96);
    let tool = ball(6.35);
    let r = 3.175;
    let mut p = params(&tool, None);
    p.clearance = 60.0;
    let path = match plan(&[helix(55.0, 150.0, -1.0, 75.0)], &facets, &p) {
        Ok(path) => path,
        Err(e) => panic!("the slanted end refuses the program: {e}"),
    };
    let notes = path.notes.join("\n");
    assert!(notes.contains("pass end(s) stop beside an end face"), "{notes}");
    assert!(!notes.contains("flight") && !notes.contains("flute"), "{notes}");
    let w = worst_climb(&path, r);
    assert!(w <= 1.0 + 1e-9, "a cut run climbs {w} times the law");
    no_swept_gouge(&path, &facets, r);
}

/// A taper from radius 18 down to 10 over stations 2 to 10, then a
/// two-lobed cam (radius 10 to 14 twice a turn, 79-degree plane-ramp
/// flanks) to station 16 and a plain radius-12 neck to station 20, so
/// the lobes' first flank lies inside the pass, not on its end span,
/// and no grid pair across it stops the pass;
/// `mirror` turns it end for end.
fn tapered_cam(mirror: bool) -> Vec<Triangle> {
    let a = 2.0 * 3.8f64.to_radians();
    let rho = move |v: f64, th: f64| {
        let v = if mirror { 20.0 - v } else { v };
        let u = (2.0 * th).rem_euclid(TAU);
        let lobe = 10.0 + 4.0 * (u / a).min((TAU / 2.0 + a - u) / a).clamp(0.0, 1.0);
        if v <= 10.0 {
            18.0 - 8.0 * ((v - 2.0) / 8.0).clamp(0.0, 1.0)
        } else if v < 16.0 {
            lobe
        } else {
            12.0
        }
    };
    body(rho, 0.0, 20.0, 80, 720)
}

#[test]
fn a_lobe_past_a_taper_with_air_past_the_part_is_refused_not_stopped_as_an_end() {
    // A 2 mm lead over the tapered cam, a 4 mm ball, passes in a band
    // about 360 degrees, and a guide and an area 4 mm longer than the
    // cam: the stations past the cam's end are air. The pass meets a lobe flank
    // in the walk and climbs back out of it - a flute the guide does not
    // follow. Read against the taper's distant top (20 mm), the lobe
    // looked like an end face the pass never comes back from: falling,
    // the pass stopped at station 8 ("beside an end face") and planned;
    // rising, it stopped at the first flank and refused only at the
    // next. Against the wall's own top it is refused at the first
    // flank, falling and rising.
    let tool = ball(4.0);
    let mut p = params(&tool, Some(0.5));
    p.min_lead = Some(1.0);
    p.clearance = 26.0;
    p.angular_band = Some((358.0, 362.0));
    let mut wrong = Vec::new();
    for (mirror, v0, v1) in [(false, 0.0, 24.0), (true, -4.0, 20.0)] {
        // A small off-axis body 4 mm past the cam's thin end: the
        // area runs on to it, and the passes' stations between are air.
        let (at, h) = if mirror { (-4.0, 0.1) } else { (24.0, -0.1) };
        let (a, b, c, d) = (gp(12.0, 1.5, at), gp(12.2, 1.5, at), gp(12.0, 1.51, at), gp(12.0, 1.5, at + h));
        let mut part = tapered_cam(mirror);
        part.extend([Triangle::new(a, b, c), Triangle::new(a, c, d), Triangle::new(a, d, b), Triangle::new(b, d, c)]);
        let g = curve(24.0, |v| TAU * v / 2.0, v0, v1, 2400);
        match plan(&[g], &part, &p) {
            Ok(path) => wrong.push(format!("mirror {mirror}: planned {:?}", path.notes)),
            Err(e) if !e.to_string().contains("crosses a flight or drops into a flute") => {
                wrong.push(format!("mirror {mirror}: {e}"))
            }
            Err(e) => {
                // The refusal names the first flank the pass meets past
                // the neck that breaks the jump law (stations 5 to 6
                // rising - the travel law of #7340 passes the one at
                // 4.25 -, 9 to 10 falling), not one past a stop taken
                // at it.
                let e = e.to_string();
                let at: f64 = e.split("axial station ").nth(1).and_then(|t| t.split(' ').next()?.parse().ok()).unwrap_or(f64::NAN);
                let first = if mirror { 5.0..6.0 } else { 9.0..10.0 };
                if !first.contains(&at) {
                    wrong.push(format!("mirror {mirror}: refused past the first flank: {e}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
