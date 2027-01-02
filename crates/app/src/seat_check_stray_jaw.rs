//! A block, a step block or a pair of parallels in the steel of a soft jaw that no vise with
//! sizes answers for (#10142, `seat_check`): the vise is an imported model, or the setup has
//! none. On the machine the steel stands against the soft jaw, nearer to the cut than it is
//! drawn, so the cutter can go into it.
//!
//! - **It only adds a hold**, and only in a setup that no other rule holds. So it is asked last,
//!   for all setups, and each other answer keeps its words. One fault is named one time.
//! - **A vise with sizes answers first** for a block or a pair in the soft jaws between its jaws
//!   (`in_a_jaw`). It reads no step block, so one in these soft jaws is held here.
//! - **No stock is read.** Steel in steel is wrong with each stock, and with none.
//! - **The steel as it is made**, in its real pose: the two bars of a pair, each step of a step
//!   block, and a soft jaw less its nest. A share of up to [`TOL`] is a touch.
//! - **An imported shape has no sizes**, so a piece or a jaw that has one is not read.
//! - **The depth is the shortest straight move** out of all soft jaws of the setup, along a side
//!   of the piece or of the jaw. A jaw stands on its base: nothing goes out down through it.
//!
//! Provenance: the separating axis test for convex solids, still and moving (public literature:
//! Gottschalk, Lin and Manocha, "OBBTree", 1996; Ericson, "Real-Time Collision Detection",
//! 2005); our own code.

use flecs_ecs::prelude::{Entity, World};

use super::{Finding, Level, finding};
use crate::accessory::Accessory;
use crate::accessory::mesh::same_facets;
use crate::geometry::{Point3, Triangle, quat_rotate_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::schema::{FixtureDef, Location};
use crate::{fixture, held_stock, model, setup};

/// A convex prism in the setup.
struct Prism {
    points: Vec<Point3>,
    /// The unit directions of its edges, and the unit normals of its faces.
    edges: Vec<Point3>,
    faces: Vec<Point3>,
}

/// A piece or a soft jaw: its steel, and the directions of its frame.
struct Body {
    name: String,
    parts: Vec<Prism>,
    axes: [Point3; 3],
}

fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

/// The direction across `a` and `b`; `None` where they are parallel.
fn across(a: Point3, b: Point3) -> Option<Point3> {
    let c = Point3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
    let len = dot(c, c).sqrt();
    (len > 1e-9).then(|| Point3::new(c.x / len, c.y / len, c.z / len))
}

fn axes(at: &Location) -> [Point3; 3] {
    [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)].map(|(x, y, z)| quat_rotate_point(at.rot, Point3::new(x, y, z)))
}

impl Prism {
    /// The prism over the convex outline `poly` in the frame `at`, over the heights `z`.
    fn new(at: &Location, poly: &[(f64, f64)], z: Range) -> Self {
        let [_, _, up] = axes(at);
        let (mut edges, mut faces) = (vec![up], vec![up]);
        for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            let long = (b.0 - a.0).hypot(b.1 - a.1);
            if long > 1e-9 {
                let edge = quat_rotate_point(at.rot, Point3::new((b.0 - a.0) / long, (b.1 - a.1) / long, 0.0));
                faces.extend(across(edge, up));
                edges.push(edge);
            }
        }
        let points = poly.iter().flat_map(|(x, y)| [z.0, z.1].map(|z| transform_point(Point3::new(*x, *y, z), at.pos, at.rot))).collect();
        Self { points, edges, faces }
    }

    fn cuboid(at: &Location, x: Range, y: Range, z: Range) -> Self {
        Self::new(at, &[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)], z)
    }

    fn along(&self, n: Point3) -> Range {
        self.points.iter().map(|p| dot(*p, n)).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)))
    }

    /// The directions along which two convex solids can be apart.
    fn sides<'a>(&'a self, o: &'a Self) -> impl Iterator<Item = Point3> + 'a {
        let edges = self.edges.iter().flat_map(|a| o.edges.iter().filter_map(|b| across(*a, *b)));
        self.faces.iter().chain(&o.faces).copied().chain(edges)
    }

    /// Do the two share more than a touch?
    fn meets(&self, o: &Self) -> bool {
        self.sides(o).all(|n| {
            let (a, b) = (self.along(n), o.along(n));
            a.1.min(b.1) - a.0.max(b.0) > TOL
        })
    }

    /// Between which distances along the unit direction `d` it is in `o`.
    fn meets_along(&self, o: &Self, d: Point3) -> Option<Range> {
        let mut in_it = (f64::NEG_INFINITY, f64::INFINITY);
        for n in self.sides(o) {
            let (a, b, rate) = (self.along(n), o.along(n), dot(d, n));
            let (near, far) = (b.0 - a.1, b.1 - a.0);
            if rate.abs() < 1e-9 {
                // It moves along this side. A touch of the side is no contact.
                if near >= -TOL || far <= TOL {
                    return None;
                }
                continue;
            }
            let (p, q) = (near / rate, far / rate);
            in_it = (in_it.0.max(p.min(q)), in_it.1.min(p.max(q)));
            if in_it.1 <= in_it.0 {
                return None;
            }
        }
        Some(in_it)
    }
}

impl Body {
    /// The steel of `a` at `at`, whose mesh is `made`: a block, a pair, a step block or a soft
    /// jaw. `None` for each other kind.
    fn of(name: &str, a: &Accessory, at: &Location, made: &[Triangle]) -> Option<Self> {
        let around = |wide: f64| (-0.5 * wide, 0.5 * wide);
        let part = |x: f64, y: Range, z: f64| Prism::cuboid(at, around(x), y, (0.0, z));
        let parts = match *a {
            Accessory::Block { length, width, height } => vec![part(length, around(width), height)],
            Accessory::Parallels { height, thickness, length, spacing } => {
                let (near, far) = (0.5 * spacing, 0.5 * spacing + thickness);
                vec![part(length, (-far, -near), height), part(length, (near, far), height)]
            }
            // Each step with all the steel behind it.
            Accessory::StepBlock { steps, rise, run, width } => {
                (0..steps).map(|i| part(width, (f64::from(i) * run, f64::from(steps) * run), f64::from(i + 1) * rise)).collect()
            }
            Accessory::SoftJaw { width, height, thickness, ref spec } => match &spec.nest {
                None => vec![part(width, (0.0, thickness), height)],
                Some(nest) => {
                    // Its top is what the nest leaves, and it goes down to the base as one steel.
                    let top = |t: &&Triangle| [t.a, t.b, t.c].iter().all(|p| p.z > height - 1e-6);
                    let column = |t: &Triangle| Prism::new(at, &[t.a, t.b, t.c].map(|p| (p.x, p.y)), (0.0, height));
                    let floor = (height - nest.depth > 0.0).then(|| part(width, (0.0, thickness), height - nest.depth));
                    floor.into_iter().chain(made.iter().filter(top).map(column)).collect()
                }
            },
            _ => return None,
        };
        Some(Self { name: name.to_owned(), parts, axes: axes(at) })
    }

    fn meets(&self, o: &Self) -> bool {
        self.parts.iter().any(|a| o.parts.iter().any(|b| a.meets(b)))
    }

    /// The shortest straight move that takes it out of all of `jaws`, mm. Out of one part it can
    /// come into the next one. `up`: the height of the jaw that it is in.
    fn way_out(&self, jaws: &[Body], up: Point3) -> f64 {
        let sides = self.axes.iter().chain(jaws.iter().flat_map(|j| &j.axes));
        let ways = sides.flat_map(|d| [*d, Point3::new(-d.x, -d.y, -d.z)]).filter(|d| dot(*d, up) > -1e-9);
        ways.map(|d| {
            let steel = || jaws.iter().flat_map(|j| &j.parts);
            let mut full: Vec<Range> = self.parts.iter().flat_map(|a| steel().filter_map(move |b| a.meets_along(b, d))).collect();
            full.sort_by(|a, b| a.0.total_cmp(&b.0));
            full.iter().fold(0.0, |gone, r| if r.0 <= gone + TOL { r.1.max(gone) } else { gone })
        })
        .fold(f64::INFINITY, f64::min)
    }
}

/// Ask each setup that nothing in `out` holds.
pub(super) fn judge(world: &World, out: &mut Vec<Finding>) {
    let names = setup::names(world);
    let all: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    for declared in all {
        let name = declared.unwrap_or_default();
        if !out.iter().any(|f| f.level == Level::Hold && f.setup == name) {
            out.extend(of_setup(world, declared));
        }
    }
}

/// One hold for each piece of setup `declared` in a soft jaw.
fn of_setup(world: &World, declared: Option<&str>) -> Vec<Finding> {
    let tagged: Vec<(String, Entity, FixtureDef, Location)> = fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(n, e)| Some((n, e, fixture::def_of(world, &e)?, model::transform_of(world, &e).unwrap_or_default())))
        .collect();
    // The steel of a fixture that is drawn as its sizes say.
    let body = |(name, e, def, at): &(String, Entity, FixtureDef, Location)| {
        let a = def.accessory.as_ref()?;
        let made = a.mesh().ok()?;
        let drawn = model::facets_of(world, e).unwrap_or_default();
        (drawn.is_empty() || same_facets(&made, &drawn)).then(|| Body::of(name, a, at, &made))?
    };
    let is_jaw = |def: &FixtureDef| matches!(def.accessory, Some(Accessory::SoftJaw { .. }));
    let (jaws, others): (Vec<_>, Vec<_>) = tagged.iter().partition(|t| is_jaw(&t.2));
    let jaws: Vec<Body> = jaws.into_iter().filter_map(body).collect();
    if jaws.is_empty() {
        return Vec::new();
    }
    let from = declared.and_then(|n| held_stock::taken(world, Some(n))).map(|t| t.1);
    let (setup, mut out) = (declared.unwrap_or_default(), Vec::new());
    for (t, b) in others.into_iter().filter_map(|t| Some((t, body(t)?))) {
        let in_it: Vec<&Body> = jaws.iter().filter(|j| b.meets(j)).collect();
        let Some(first) = in_it.first() else { continue };
        let deep = b.way_out(&jaws, first.axes[2]);
        let whose: Vec<String> = in_it.iter().map(|j| format!("'{}'", j.name)).collect();
        let whose = format!("the soft jaw{} {}", if whose.len() > 1 { "s" } else { "" }, whose.join(" and "));
        let (they, them) = if matches!(t.2.accessory, Some(Accessory::Parallels { .. })) { ("they stand", "them") } else { ("it stands", "it") };
        let it = if them == "it" { "it" } else { "they" };
        let what = format!("{they} {deep:.3} mm in {whose}. On the machine {it} cannot stand there: move {them} clear of the steel (the shortest way is {deep:.3} mm)");
        out.push(finding(&b.name, setup, from.as_deref().unwrap_or(setup), Level::Hold, "fixture_in_a_jaw", what));
    }
    out
}

#[cfg(test)]
#[path = "seat_check_stray_jaw_tests.rs"]
mod tests;
