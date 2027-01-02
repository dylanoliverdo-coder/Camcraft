//! The steel of each accessory that `mod_jaw` reads, as convex solids (#9966,
//! #9984, #10134), in the frames of `accessory::mesh`.
//!
//! - **The steel as it is made, not as it is drawn.** Parallels are two bars, a
//!   step block is its steps, a strap clamp is its strap, its heel and a round
//!   stud. A soft jaw is less its nest, and a subplate is less its two bores: the
//!   drawn plate has none, and a jaw can stand in the room of a wide one.
//! - **Round steel has flat sides** that are at most [`SAG`] off the circle, under
//!   the contact tolerance, and never inside the steel. Over a radius of about
//!   66 mm the number of sides stays, and the flats go further off.
//! - **A solid goes down to its base as one.** Two that lie on each other would
//!   each have a half of thin steel on the seam.
//!
//! Provenance: our own geometry over `accessory`; a round bar as the polygon
//! round its circle is plain geometry.

use super::Solid;
use crate::accessory::Accessory;
use crate::geometry::Point3;
use crate::held_stock::Range;
use crate::schema::Location;

/// How far a flat side can be off its circle, mm: a quarter of the contact tolerance.
const SAG: f64 = 0.005;

/// How many sides a circle of the radius `r` gets: a multiple of 8.
fn sides(r: f64) -> usize {
    let n = std::f64::consts::PI / (r / (r + SAG)).acos();
    // A radius that is no number gives the fewest.
    (n.clamp(16.0, 256.0) as usize).next_multiple_of(8)
}

/// The corner `k` of `n` on a circle of the radius `r`; a half is the middle of a side.
fn on_circle(r: f64, k: f64, n: usize) -> (f64, f64) {
    let (sin, cos) = (std::f64::consts::TAU * k / n as f64).sin_cos();
    (r * cos, r * sin)
}

/// The outline of a round bar at (`x`, 0). Its flats touch the circle, one of them
/// at each end of the two axes, so a bar that touches a flat face touches it here.
fn bar(x: f64, r: f64) -> Vec<(f64, f64)> {
    let n = sides(r);
    let out = r / (std::f64::consts::PI / n as f64).cos();
    (0..n).map(|k| on_circle(out, k as f64 + 0.5, n)).map(|(a, b)| (x + a, b)).collect()
}

/// The plate over `x` and `y`, less a bore of the radius `r` at X0 and at `next`, as
/// convex outlines: strips, and round each bore the pieces from its wall out to
/// the square round it. The corners of the wall are on the circle, so nothing of
/// the plate is left out.
fn bored(x: Range, y: Range, next: f64, r: f64) -> Vec<Vec<(f64, f64)>> {
    let mut strips = vec![((x.0, -r), y), ((r, next - r), y), ((next + r, x.1), y)];
    for c in [0.0, next] {
        strips.extend([((c - r, c + r), (y.0, -r)), ((c - r, c + r), (r, y.1))]);
    }
    let strips = strips.into_iter().filter(|(x, y)| x.1 - x.0 > 1e-9 && y.1 - y.0 > 1e-9);
    let mut out: Vec<Vec<(f64, f64)>> = strips.map(|(x, y)| vec![(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]).collect();
    let n = sides(r);
    for c in [0.0, next] {
        for k in 0..n {
            let (a, b) = (on_circle(r, k as f64, n), on_circle(r, (k + 1) as f64, n));
            // Straight out from the middle, to the square.
            let wide = |p: (f64, f64)| {
                let by = r / p.0.abs().max(p.1.abs());
                (p.0 * by, p.1 * by)
            };
            out.push([a, wide(a), wide(b), b].map(|p| (c + p.0, p.1)).to_vec());
        }
    }
    out
}

/// The solids of accessory `a` at `at`. `None` for a chuck, which this law does not
/// read. An error where its shape cannot be made, so nothing is known of it.
pub(super) fn solids_of(a: &Accessory, at: &Location) -> Option<Result<Vec<Solid>, String>> {
    // Centred in x, on its own floor.
    let part = |long: f64, y0: f64, y1: f64, tall: f64| {
        Solid::new(at, Point3::new(-0.5 * long, y0, 0.0), Point3::new(0.5 * long, y1, tall))
    };
    Some(Ok(match *a {
        Accessory::Block { length, width, height } => vec![part(length, -0.5 * width, 0.5 * width, height)],
        Accessory::Parallels { height, thickness, length, spacing } => {
            let (near, far) = (0.5 * spacing, 0.5 * spacing + thickness);
            vec![part(length, -far, -near, height), part(length, near, far, height)]
        }
        // Each step with all the steel behind it at its height.
        Accessory::StepBlock { steps, rise, run, width } => {
            let step = |i: u32| part(width, f64::from(i) * run, f64::from(steps) * run, f64::from(i + 1) * rise);
            (0..steps).map(step).collect()
        }
        Accessory::StrapClamp {
            strap_length,
            strap_width,
            strap_thickness,
            stud_diameter,
            stud_height,
            stud_offset,
            heel_length,
            clamp_height,
        } => {
            let (half, top) = (0.5 * strap_width, clamp_height + strap_thickness);
            let flat = |x: f64, z: f64| Solid::new(at, Point3::new(x, -half, z), Point3::new(strap_length, half, top));
            let stud = Solid::prism(at, &bar(stud_offset, 0.5 * stud_diameter), (0.0, top + stud_height));
            vec![flat(0.0, clamp_height), flat(strap_length - heel_length, 0.0), stud]
        }
        Accessory::SoftJaw { width, height, thickness, ref spec } => match &spec.nest {
            None => vec![part(width, 0.0, thickness, height)],
            Some(nest) => {
                let left = nest.top("the soft jaw", width, thickness).and_then(|top| top.triangles().map_err(|e| e.to_string()));
                let left = match left {
                    Ok(left) => left,
                    Err(why) => return Some(Err(why)),
                };
                let floor = height - nest.depth;
                let floor = (floor > 0.0).then(|| part(width, 0.0, thickness, floor));
                let walls = left.iter().map(|t| Solid::prism(at, &t.map(|p| (p.x, p.y)), (0.0, height)));
                floor.into_iter().chain(walls).collect()
            }
        },
        Accessory::RotarySubplate { length, width, thickness, bore_spacing, bore_x, bore_y, bore_diameter } => {
            let (x, y) = ((-bore_x, length - bore_x), (-bore_y, width - bore_y));
            bored(x, y, bore_spacing, 0.5 * bore_diameter).iter().map(|o| Solid::prism(at, o, (0.0, thickness))).collect()
        }
        Accessory::ThreeJawChuck(_) | Accessory::FourJawChuck(_) | Accessory::ColletChuck(_) => return None,
    }))
}

#[cfg(test)]
#[path = "seat_check_mod_jaw_shapes_tests.rs"]
mod tests;
