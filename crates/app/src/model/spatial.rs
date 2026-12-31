//! Provenance: world-space model and stock placement from CamCraft design notes.

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::{Aabb, Point3, Triangle, transform_point};

use super::{facets_of, find_by_name, is_stock, model_entities, transform_of};

/// Facets with the entity's rigid transform applied - the frame the
/// slicers, regions and generators work in.
#[must_use]
pub fn world_facets(world: &World, entity: &Entity) -> Option<Vec<Triangle>> {
    let tris = facets_of(world, entity)?;
    let loc = transform_of(world, entity).unwrap_or_default();
    Some(
        tris.iter()
            .map(|t| Triangle::new(
                transform_point(t.a, loc.pos, loc.rot),
                transform_point(t.b, loc.pos, loc.rot),
                transform_point(t.c, loc.pos, loc.rot),
            ))
            .collect(),
    )
}

/// World-space bounds of one entity's geometry, `None` if it has none.
#[must_use]
pub fn entity_world_aabb(world: &World, entity: &Entity) -> Option<Aabb> {
    let tris = world_facets(world, entity)?;
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    let mut any = false;
    for t in tris {
        for p in [t.a, t.b, t.c] {
            for axis in 0..3 {
                let v = [p.x, p.y, p.z][axis];
                if v.is_finite() {
                    min[axis] = min[axis].min(v);
                    max[axis] = max[axis].max(v);
                    any = true;
                }
            }
        }
    }
    any.then(|| Aabb {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(max[0], max[1], max[2]),
    })
}

/// The models' largest horizontal distance from the vertical line through
/// `c` (world XY) - for a turned part standing on its axis there, its
/// revolved max radius (#230's snug cylinder fit). Stock and WCS are
/// excluded as in [`solid_world_aabb`]; `None` with no model geometry.
#[must_use]
pub fn solid_world_radius_about(world: &World, c: [f64; 2]) -> Option<f64> {
    let mut r_max: Option<f64> = None;
    for (_, entity) in model_entities(world) {
        let Some(tris) = facets_of(world, &entity) else {
            continue;
        };
        let loc = transform_of(world, &entity).unwrap_or_default();
        for t in tris.iter() {
            for p in [t.a, t.b, t.c] {
                let p = transform_point(p, loc.pos, loc.rot);
                let r = (p.x - c[0]).hypot(p.y - c[1]);
                if r.is_finite() {
                    r_max = Some(r_max.map_or(r, |m| m.max(r)));
                }
            }
        }
    }
    r_max
}

/// World-space bounding box of all model geometry. Stock and WCS are excluded
/// on purpose: fitting stock to a set that contains the stock would grow
/// forever on repeated Fit.
#[must_use]
pub fn solid_world_aabb(world: &World) -> Option<Aabb> {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    let mut any = false;
    for (_, entity) in model_entities(world) {
        let Some(tris) = facets_of(world, &entity) else {
            continue;
        };
        let loc = transform_of(world, &entity).unwrap_or_default();
        for t in tris.iter() {
            for p in [t.a, t.b, t.c] {
                let p = transform_point(p, loc.pos, loc.rot);
                for axis in 0..3 {
                    let v = [p.x, p.y, p.z][axis];
                    if v.is_finite() {
                        min[axis] = min[axis].min(v);
                        max[axis] = max[axis].max(v);
                        any = true;
                    }
                }
            }
        }
    }
    any.then(|| Aabb {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(max[0], max[1], max[2]),
    })
}

/// World-space bounding box of the Stock solid, if any. The WCS origin
/// anchor grid places on this box when stock exists, else on the model
/// bounds - the "pick a point on the model or the stock box" rule.
/// The default setup's stock; a caller standing in another setup (an
/// operation's height resolution, the active Setup page) asks for it
/// explicitly through [`stock_world_aabb_for`] (M3.2 stage A).
#[must_use]
pub fn stock_world_aabb(world: &World) -> Option<Aabb> {
    stock_world_aabb_for(world, None)
}

/// The same box for one declared setup context ([`crate::setup`]'s
/// implicit-setup law makes `None` byte-identical to the function above).
#[must_use]
pub fn stock_world_aabb_for(world: &World, setup: Option<&str>) -> Option<Aabb> {
    stock_world_aabb_named(world, &crate::setup::stock_entity_name(world, setup))
}

/// The same box for the stock entity `name` (#8281: `SetStock` holds the
/// name, not the setup).
#[must_use]
pub fn stock_world_aabb_named(world: &World, name: &str) -> Option<Aabb> {
    let entity = find_by_name(world, name)?;
    if !is_stock(world, &entity) {
        return None;
    }
    let tris = facets_of(world, &entity)?;
    placed_facets_aabb(&tris, transform_of(world, &entity).unwrap_or_default())
}

/// The world box of `tris` placed at `loc`; `None` when no vertex is
/// finite. `SetStock` reads its new box here before it lands (#8281).
#[must_use]
pub fn placed_facets_aabb(tris: &[Triangle], loc: crate::schema::Location) -> Option<Aabb> {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    let mut any = false;
    for t in tris {
        for p in [t.a, t.b, t.c] {
            let p = transform_point(p, loc.pos, loc.rot);
            for axis in 0..3 {
                let v = [p.x, p.y, p.z][axis];
                if v.is_finite() {
                    min[axis] = min[axis].min(v);
                    max[axis] = max[axis].max(v);
                    any = true;
                }
            }
        }
    }
    any.then(|| Aabb {
        min: Point3::new(min[0], min[1], min[2]),
        max: Point3::new(max[0], max[1], max[2]),
    })
}

/// One of the 27 box-anchor points: `index` on each axis picks the low
/// corner (0), the center (1), or the high corner (2) of `b`. Used by the
/// Setup pane's origin-placement grid. Centers are exact averages of
/// finite bounds, so a symmetric box anchors its faces at x=y=0.
#[must_use]
pub fn anchor_point(b: &Aabb, index: [usize; 3]) -> [f64; 3] {
    let pick = |lo: f64, hi: f64, i: usize| match i {
        0 => lo,
        2 => hi,
        _ => (lo + hi) * 0.5,
    };
    [
        pick(b.min.x, b.max.x, index[0]),
        pick(b.min.y, b.max.y, index[1]),
        pick(b.min.z, b.max.z, index[2]),
    ]
}

#[cfg(test)]
mod tests {
    use super::anchor_point;
    use crate::geometry::{Aabb, Point3};

    #[test]
    fn anchor_points_are_corners_centers_and_face_mid() {
        let b = Aabb {
            min: Point3::new(-30.0, -20.0, 0.0),
            max: Point3::new(30.0, 20.0, 10.0),
        };
        assert_eq!(anchor_point(&b, [0, 0, 0]), [-30.0, -20.0, 0.0]);
        assert_eq!(anchor_point(&b, [2, 2, 2]), [30.0, 20.0, 10.0]);
        assert_eq!(anchor_point(&b, [1, 1, 2]), [0.0, 0.0, 10.0]); // top face center
        assert_eq!(anchor_point(&b, [2, 1, 0]), [30.0, 0.0, 0.0]); // +X bottom edge mid
        assert_eq!(anchor_point(&b, [0, 2, 1]), [-30.0, 20.0, 5.0]);
        // Grid indices come from UI positions; anything out of range lands on
        // the center rather than misbehaving.
        assert_eq!(anchor_point(&b, [5, 5, 5]), [0.0, 0.0, 5.0]);
    }
}
