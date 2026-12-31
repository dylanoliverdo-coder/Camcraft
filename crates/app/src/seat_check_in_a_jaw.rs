//! A block or a pair of parallels that stands in a jaw of a built-in vise which the seat check
//! did not read (#10009, #10057, `seat_check`): a vise with no stock in it, a tilted one, or
//! one beside a stock that cannot be read. On the machine the steel stands against the jaw,
//! nearer to the cut than it is drawn, so the cutter can go into it.
//!
//! - **The same steel and the same words** as for a vise that holds the stock: the blocks are
//!   those of `soft::shims_between`, a plain jaw is read by `Shim::jaw` and soft jaws by
//!   `soft::deepest`. No stock is given, so no block carries anything here.
//! - **Each bar of a pair is a block of its own** (#10057): one bar can be in the steel while
//!   the other is clear, and a bar can stand clear behind a jaw. The deeper one is said.
//! - **One time for each piece**: one that the seat has named in a jaw (`Finding::in_jaw`) is
//!   not named again.
//! - **No seat is offered**: no step takes the piece for sure out of the jaw, and a vise that
//!   goes up to the stock can go into it. A vise that is the only workholding and stands
//!   beside the stock offers none either (`bed::say`).
//! - **In the frame of the vise**: each piece is read as it stands from the vise, so a tilted
//!   vise has the same rule as an upright one.
//! - **Not read here**: the jaws of a mod vise (#9966, #9984).
//!
//! Provenance: our own geometry over `seat_check_jaw`.

use flecs_ecs::prelude::World;

use super::{Finding, Steel, bed, soft};
use crate::accessory::Accessory;
use crate::geometry::{Aabb, Point3, quat_conjugate, quat_mul, transform_inverse_point, transform_point};
use crate::held_stock::{Plan, TOL};
use crate::schema::{FixtureDef, Location};
use crate::{fixture, model};

/// A vise, a block, a bar of a pair or a soft jaw, and where it stands in the setup.
struct Drawn {
    name: String,
    def: FixtureDef,
    at: Location,
    /// It is one of the two bars of the parallels `name`, and `def` has that bar as a block.
    bar: bool,
}

/// A block or a pair in a jaw: how deep it stands there, and in which jaw.
struct InJaw {
    name: String,
    bar: bool,
    deep: f64,
    whose: String,
}

/// Name each block and each pair in a jaw of a vise of setup `declared`, whose stock is from
/// `from`, where the seat has not named it.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let mut drawn: Vec<Drawn> = Vec::new();
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let at = model::transform_of(world, &e).unwrap_or_default();
        match def.accessory {
            Some(ref pair @ Accessory::Parallels { .. }) => {
                for ([length, width, height], at) in bed::blocks_of(pair, &at) {
                    let def = FixtureDef { accessory: Some(Accessory::Block { length, width, height }), ..def.clone() };
                    drawn.push(Drawn { name: name.clone(), def, at, bar: true });
                }
            }
            Some(Accessory::Block { .. } | Accessory::SoftJaw { .. }) => drawn.push(Drawn { name, def, at, bar: false }),
            _ if def.vise.is_some() => drawn.push(Drawn { name, def, at, bar: false }),
            _ => {}
        }
    }
    for v in drawn.iter().filter(|d| d.def.vise.is_some()) {
        for found in in_a_jaw(&drawn, v) {
            if out.iter().any(|f| bed::is_hold_on(f, &v.name, setup) && f.in_jaw.contains(&found.name)) {
                continue;
            }
            let (named, advice) = if found.bar {
                (format!("the parallels '{}' stand", found.name), soft::PAIR_ADVICE)
            } else {
                (format!("the block '{}' stands", found.name), soft::BLOCK_ADVICE)
            };
            let what = format!("{named} {:.3} mm in {}", found.deep, found.whose);
            bed::say(out, (&v.name, setup, from), what, advice, |_| true);
        }
    }
}

/// The blocks and the pairs of `drawn` that stand in a jaw of the vise `v`, or in a soft jaw
/// between its jaws. Of the two bars of a pair the deeper one.
fn in_a_jaw(drawn: &[Drawn], v: &Drawn) -> Vec<InJaw> {
    let Some(p) = v.def.vise.as_ref() else { return Vec::new() };
    let steel: Vec<Steel> = drawn.iter().filter(|d| d.def.vise.is_none()).map(|d| seen_from(&v.at, d)).collect();
    let own = Steel { name: v.name.clone(), def: v.def.clone(), at: Location::default(), solid: None, outline: None, mesh: None };
    let plan = Plan::WORLD;
    let jaws = soft::in_the_jaws(&steel, &own, p, &plan);
    let mut found: Vec<InJaw> = Vec::new();
    for t in soft::shims_between(&steel, None, &own, p, &plan, &jaws) {
        if jaws.is_empty() && t.jaw <= TOL {
            continue;
        }
        let name = &t.steel.name;
        let bar = drawn.iter().any(|d| d.bar && d.name == *name);
        // The seat says of a pair how far it reaches past the face of the jaw, also where that
        // is more than the thickness of its bar, and so does a soft jaw.
        let (deep, whose) = if jaws.is_empty() && !bar {
            (t.jaw, "a jaw".to_owned())
        } else {
            let (deep, whose, _) = soft::deepest(&t, &own, p, &plan, &jaws);
            (deep, whose)
        };
        if deep <= TOL {
            continue;
        }
        match found.iter_mut().find(|f| f.name == *name) {
            Some(f) if deep > f.deep => (f.deep, f.whose) = (deep, whose),
            Some(_) => {}
            None => found.push(InJaw { name: name.clone(), bar, deep, whose }),
        }
    }
    found
}

/// `d` as it stands in the frame of a vise at `vise`.
fn seen_from(vise: &Location, d: &Drawn) -> Steel {
    let at = Location { pos: transform_inverse_point(d.at.pos, vise.pos, vise.rot), rot: quat_mul(quat_conjugate(vise.rot), d.at.rot) };
    // Only a soft jaw is asked for its box: its frame is at its face, its body behind it.
    let solid = match d.def.accessory {
        Some(Accessory::SoftJaw { width, height, thickness, .. }) => Some(box_of(&at, [width, thickness, height])),
        _ => None,
    };
    Steel { name: d.name.clone(), def: d.def.clone(), at, solid, outline: None, mesh: None }
}

/// The box round a soft jaw of `width`, `thickness` and `height` that stands at `at`.
fn box_of(at: &Location, [width, thickness, height]: [f64; 3]) -> Aabb {
    let far = f64::INFINITY;
    let (mut min, mut max) = (Point3::new(far, far, far), Point3::new(-far, -far, -far));
    for k in 0..8 {
        let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
        let corner = Point3::new(pick(1, -0.5, 0.5) * width, pick(2, 0.0, thickness), pick(4, 0.0, height));
        let q = transform_point(corner, at.pos, at.rot);
        min = Point3::new(min.x.min(q.x), min.y.min(q.y), min.z.min(q.z));
        max = Point3::new(max.x.max(q.x), max.y.max(q.y), max.z.max(q.z));
    }
    Aabb { min, max }
}
