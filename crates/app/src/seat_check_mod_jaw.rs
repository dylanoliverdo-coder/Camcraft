//! Steel of the table that is drawn in a jaw of a mod vise (#9966, #9984, #10134,
//! `seat_check`): a block, parallels, a step block, a strap clamp, a soft jaw, a
//! rotary subplate. On the machine it cannot stand there: the operator puts it
//! against the jaw, nearer to the cut, and every fixture check read it in the
//! wrong place.
//!
//! - **No stock is read.** Steel in steel is wrong with each stock, also with
//!   none, or with one that cannot be read. The callers ask before they read it.
//! - **The steel as it is.** A jaw is two boxes: the body, and the insert on its
//!   face, each with its own width and height. The drawn solid takes the wider
//!   of the two for both (`modvise::mesh`); steel can stand in that space.
//!   Each accessory is read by its own solids ([`shapes`]): the room between two
//!   bars, over a low step, under a strap or in a nest is no steel.
//! - **The real pose of both.** Turned or tilted steel is read as it stands,
//!   not by the box round it.
//! - **Each pair of a jaw and an accessory**, whether the vise has the stock or
//!   not: steel in steel is wrong beside a spare vise too.
//! - **The depth is the shortest way out**, mm, of all of the steel out of all
//!   of the jaw ([`way_out`]). Steel that is in no part of the jaw by more than
//!   [`TOL`] is a touch.
//! - **In more than one jaw** the move out of one can go deeper into the other, where the
//!   two are the sides of one opening. Two jaws side by side let one move clear them.
//!   The text names the two repairs: clear of each jaw, or steel that fits.
//! - **An imported shape has no sizes.** A jaw that is cut for a block keeps the
//!   sizes that it was made with, and they say nothing of the cut. Where the
//!   boxes round the two real shapes meet, the post says that it was not checked.
//! - **A shape that cannot be made from its sizes** holds the post where the box
//!   round it meets a jaw: nothing is known of its steel there.
//!
//! Provenance: the separating axis test for convex solids, still and moving
//! (public literature: Gottschalk, Lin and Manocha, "OBBTree", 1996; Ericson,
//! "Real-Time Collision Detection", 2005); our own code.

use super::steel::Steel;
use super::{Finding, Level, NOT_CHECKED, finding};
use crate::accessory::Accessory;
use crate::geometry::{Aabb, Point3, quat_rotate_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::modvise::JawParams;
use crate::schema::Location;

#[path = "seat_check_mod_jaw_shapes.rs"]
mod shapes;

/// A convex prism in space.
pub(super) struct Solid {
    /// The axes of the frame that it is made in.
    frame: [Point3; 3],
    points: Vec<Point3>,
    /// The unit normals of its faces and the unit directions of its edges, one for
    /// all that are parallel.
    faces: Vec<Point3>,
    edges: Vec<Point3>,
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

fn cross(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

/// `a` with the length 1; `None` for one with no direction.
fn unit(a: Point3) -> Option<Point3> {
    let len = dot(a, a).sqrt();
    (len > 1e-9).then(|| Point3::new(a.x / len, a.y / len, a.z / len))
}

/// The directions along which two convex solids can be apart: the faces of the
/// two, and an edge of the one against an edge of the other. For near parallel
/// edges the faces give the answer.
fn apart(faces: [&[Point3]; 2], edges: [&[Point3]; 2]) -> Vec<Point3> {
    let crossed = edges[0].iter().flat_map(|a| edges[1].iter().filter_map(|b| unit(cross(*a, *b))));
    faces[0].iter().chain(faces[1]).copied().chain(crossed).collect()
}

impl Solid {
    /// The box from `lo` to `hi` in the frame `at`.
    pub(super) fn new(at: &Location, lo: Point3, hi: Point3) -> Self {
        Self::prism(at, &[(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)], (lo.z, hi.z))
    }

    /// The prism over the convex `outline`, over the heights `z`, in the frame `at`.
    fn prism(at: &Location, outline: &[(f64, f64)], z: Range) -> Self {
        let turned = |x: f64, y: f64, z: f64| quat_rotate_point(at.rot, Point3::new(x, y, z));
        let frame = [turned(1.0, 0.0, 0.0), turned(0.0, 1.0, 0.0), turned(0.0, 0.0, 1.0)];
        let (mut faces, mut edges) = (vec![frame[2]], vec![frame[2]]);
        for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            // A side with no length has no direction.
            let Some((edge, side)) = unit(turned(x, y, 0.0)).zip(unit(turned(y, -x, 0.0))) else { continue };
            if edges.iter().all(|e| dot(*e, edge).abs() < 1.0 - 1e-12) {
                edges.push(edge);
                faces.push(side);
            }
        }
        let corner = |x: f64, y: f64, z: f64| transform_point(Point3::new(x, y, z), at.pos, at.rot);
        let points = outline.iter().flat_map(|p| [corner(p.0, p.1, z.0), corner(p.0, p.1, z.1)]).collect();
        Self { frame, points, faces, edges }
    }

    /// From where to where it goes along the unit direction `n`.
    fn along(&self, n: Point3) -> Range {
        self.points.iter().map(|p| dot(*p, n)).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)))
    }

    fn axes(&self, o: &Solid) -> Vec<Point3> {
        apart([&self.faces, &o.faces], [&self.edges, &o.edges])
    }

    /// The directions of [`way_out`]: those of a box in the frame of each.
    fn ways(&self, o: &Solid) -> Vec<Point3> {
        apart([&self.frame, &o.frame], [&self.frame, &o.frame])
    }

    /// How far it must move to be clear of `o`; zero or less when it is clear.
    pub(super) fn depth_in(&self, o: &Solid) -> f64 {
        let deep = |n: Point3| {
            let (a, b) = (self.along(n), o.along(n));
            (a.1 - b.0).min(b.1 - a.0)
        };
        self.axes(o).into_iter().map(deep).fold(f64::INFINITY, f64::min)
    }

    /// Between which distances along the unit direction `d` it is in `o`.
    fn meets_along(&self, o: &Solid, d: Point3) -> Option<Range> {
        let mut in_it = (f64::NEG_INFINITY, f64::INFINITY);
        for n in self.axes(o) {
            let (a, b, rate) = (self.along(n), o.along(n), dot(d, n));
            let (from, to) = (b.0 - a.1, b.1 - a.0);
            if rate.abs() < 1e-9 {
                // It moves along this side. A touch of the side is no contact.
                if from >= -TOL || to <= TOL {
                    return None;
                }
                continue;
            }
            let (p, q) = (from / rate, to / rate);
            in_it = (in_it.0.max(p.min(q)), in_it.1.min(p.max(q)));
            if in_it.1 <= in_it.0 {
                return None;
            }
        }
        Some(in_it)
    }
}

/// The shortest straight move that takes all of `steel` out of all of `jaw`,
/// along a face or an edge of the two, mm. One box alone can come out into the
/// next one: the insert into the body, a bar into the place of the other. A jaw
/// stands on its base, so nothing goes out down through it (`up` is its height).
fn way_out(steel: &[Solid], jaw: &[Solid], up: Point3) -> f64 {
    // The solids of each side have one frame, so the first two have all directions.
    let (Some(one), Some(two)) = (steel.first(), jaw.first()) else { return 0.0 };
    let ways = one.ways(two).into_iter().flat_map(|d| [d, Point3::new(-d.x, -d.y, -d.z)]).filter(|d| dot(*d, up) > -1e-9);
    ways.map(|d| {
        let mut full: Vec<Range> = steel.iter().flat_map(|s| jaw.iter().filter_map(move |j| s.meets_along(j, d))).collect();
        full.sort_by(|a, b| a.0.total_cmp(&b.0));
        full.iter().fold(0.0, |gone, r| if r.0 <= gone + TOL { r.1.max(gone) } else { gone })
    })
    .fold(f64::INFINITY, f64::min)
}

/// The steel of jaw `j` at `at`: its body, its insert, and what goes through the
/// two. Without the last one, steel on the seam is in each of them by a half.
fn steel_of(j: &JawParams, at: &Location) -> [Solid; 3] {
    let (x, face) = (j.centre_x(), j.face_y());
    let front = face - j.jaw_thickness;
    let rear = front - j.body_length;
    let part = |wide: f64, y0: f64, y1: f64, tall: f64| {
        Solid::new(at, Point3::new(x - 0.5 * wide, y0, 0.0), Point3::new(x + 0.5 * wide, y1, tall))
    };
    [
        part(j.body_width, rear, front, j.body_height),
        part(j.jaw_width, front, face, j.jaw_height),
        part(j.body_width.min(j.jaw_width), rear, face, j.body_height.min(j.jaw_height)),
    ]
}

/// How deep `steel` stands in the jaw `j` at `at`, mm, as [`way_out`] has it; `None` for a touch.
fn deep_in(steel: &[Solid], j: &JawParams, at: &Location) -> Option<f64> {
    let jaw = steel_of(j, at);
    let up = quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
    steel.iter().any(|s| jaw.iter().any(|j| s.depth_in(j) > TOL)).then(|| way_out(steel, &jaw, up))
}

/// Can the real shapes of `a` and `b` meet, by the boxes round them? Two that
/// have no box can.
fn can_meet(a: &Steel, b: &Steel) -> bool {
    a.solid.as_ref().zip(b.solid.as_ref()).is_none_or(|(a, b)| boxes_meet(a, b))
}

/// Do two boxes share more than a touch?
fn boxes_meet(a: &Aabb, b: &Aabb) -> bool {
    let over = |a0: f64, a1: f64, b0: f64, b1: f64| a1.min(b1) - a0.max(b0) > TOL;
    over(a.min.x, a.max.x, b.min.x, b.max.x) && over(a.min.y, a.max.y, b.min.y, b.max.y) && over(a.min.z, a.max.z, b.min.z, b.max.z)
}

/// One finding for each accessory of `setup` and each mod vise jaw that it
/// stands in. `from` is the setup that leaves the stock.
pub(super) fn judge(tagged: &[Steel], setup: &str, from: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    if tagged.iter().all(|s| s.def.mod_jaw.is_none()) {
        return out;
    }
    for b in tagged {
        let Some(read) = b.def.accessory.as_ref().and_then(|a| shapes::solids_of(a, &b.at)) else { continue };
        let (stands, it, them, they_are) = match b.def.accessory {
            Some(Accessory::Parallels { .. }) => ("they stand", "they", "them", "They are"),
            _ => ("it stands", "it", "it", "It is"),
        };
        let mut held: Vec<(&str, f64)> = Vec::new();
        for o in tagged {
            let Some(jaw) = &o.def.mod_jaw else { continue };
            let steel = match &read {
                Ok(steel) => steel,
                Err(why) => {
                    if can_meet(b, o) {
                        let what = format!(
                            "{stands} at the mod vise jaw '{}', and its shape cannot be read ({why}), so nothing checked if the two are in each other: move {them} clear of the jaw",
                            o.name
                        );
                        out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
                    }
                    continue;
                }
            };
            if let Some(shape) = [b, o].into_iter().find(|s| s.reshaped) {
                if can_meet(b, o) {
                    let what = format!(
                        "{stands} at the mod vise jaw '{}', and '{}' has an imported shape: nothing checked if the two are in each other",
                        o.name, shape.name
                    );
                    out.push(finding(&b.name, setup, from, Level::Unchecked, NOT_CHECKED, what));
                }
                continue;
            }
            let Some(deep) = deep_in(steel, jaw, &o.at) else { continue };
            held.push((&o.name, deep));
        }
        let advice = if held.len() > 1 {
            format!(". {they_are} in {} jaws at one time: move {them} clear of each jaw, or use steel that fits between the jaws", held.len())
        } else {
            format!(": move {them} clear of the jaw")
        };
        for (jaw, deep) in held {
            let what = format!("{stands} {deep:.3} mm in the mod vise jaw '{jaw}'. On the machine {it} cannot stand there{advice}");
            out.push(finding(&b.name, setup, from, Level::Hold, "fixture_in_a_jaw", what));
        }
    }
    out
}

#[cfg(test)]
#[path = "seat_check_mod_jaw_tests.rs"]
mod tests;
