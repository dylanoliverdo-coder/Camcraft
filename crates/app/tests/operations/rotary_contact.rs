//! Provenance: nearest triangle contact from Euclidean plane and segment projections.

use camcraft_app::geometry::{Mesh, Point3};

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn along(a: V, direction: V, t: f64) -> V {
    [
        a[0] + t * direction[0],
        a[1] + t * direction[1],
        a[2] + t * direction[2],
    ]
}

/// Project onto every facet and edge. The closest candidate is the model contact.
/// This independent test helper does not use the generator's contact implementation.
pub fn nearest_point(mesh: &Mesh, centre: Point3) -> Point3 {
    let p = [centre.x, centre.y, centre.z];
    assert!(p.iter().all(|x| x.is_finite()), "non-finite ball centre");
    let mut best = None;
    let mut best_distance = f64::INFINITY;
    let mut consider = |q: V| {
        let delta = sub(p, q);
        let distance = dot(delta, delta);
        if distance < best_distance {
            best = Some(q);
            best_distance = distance;
        }
    };
    for triangle in mesh.facets.iter() {
        let a = [triangle.a.x, triangle.a.y, triangle.a.z];
        let b = [triangle.b.x, triangle.b.y, triangle.b.z];
        let c = [triangle.c.x, triangle.c.y, triangle.c.z];
        for (start, end) in [(a, b), (b, c), (c, a)] {
            let edge = sub(end, start);
            let length2 = dot(edge, edge);
            let t = if length2 > 0.0 {
                (dot(sub(p, start), edge) / length2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            consider(along(start, edge, t));
        }
        let ab = sub(b, a);
        let ac = sub(c, a);
        let ap = sub(p, a);
        let (bb, bc, cc) = (dot(ab, ab), dot(ab, ac), dot(ac, ac));
        let determinant = bb * cc - bc * bc;
        if determinant > 0.0 {
            let u = (dot(ap, ab) * cc - dot(ap, ac) * bc) / determinant;
            let v = (dot(ap, ac) * bb - dot(ap, ab) * bc) / determinant;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                consider(along(along(a, ab, u), ac, v));
            }
        }
    }
    let q = best.expect("the fixture must have a finite model contact");
    Point3::new(q[0], q[1], q[2])
}

/// #4983: the Bottom bound of one cut, with a ball of `radius` on the
/// posed `tip` along `axis`. The model point nearest the ball centre is at
/// or over `bottom - tolerance`. A ball that touches nothing (its centre
/// more than `radius + tolerance` from the model) also keeps its tip at or
/// over `bottom - tolerance`, so no cut is outside the bound.
pub fn bottom_bound(mesh: &Mesh, tip: Point3, axis: V, radius: f64, tolerance: f64, bottom: f64) -> Result<(), String> {
    let floor = bottom - tolerance;
    let centre = along([tip.x, tip.y, tip.z], axis, radius);
    let touch = nearest_point(mesh, Point3::new(centre[0], centre[1], centre[2]));
    if touch.z < floor {
        return Err(format!("the ball touches at {touch:?}, under {floor}"));
    }
    let gap = sub(centre, [touch.x, touch.y, touch.z]);
    if dot(gap, gap).sqrt() > radius + tolerance && tip.z < floor {
        return Err(format!("the ball touches nothing and its tip z {} is under {floor}", tip.z));
    }
    Ok(())
}

/// #4983 review: a feed under the Bottom that touches nothing fails the
/// bound, on the laid bar and on a model whose nearest point is over it.
#[test]
fn bottom_bound_refuses_a_cut_under_the_bottom_that_touches_nothing() {
    use camcraft_app::geometry::Triangle;
    let z = [0.0, 0.0, 1.0];
    let fake = Point3::new(0.0, 0.0, -20.0);
    assert!(bottom_bound(&super::laid_mesh(), fake, z, 3.0, 0.1, -4.0).is_err());
    let flat = |h: f64| {
        Mesh::from_facets(vec![Triangle::new(
            Point3::new(-5.0, -5.0, h),
            Point3::new(5.0, -5.0, h),
            Point3::new(0.0, 5.0, h),
        )])
    };
    let low = Point3::new(0.0, 0.0, -20.0);
    assert!(nearest_point(&flat(0.0), Point3::new(0.0, 0.0, -17.0)).z >= -4.1);
    assert!(bottom_bound(&flat(0.0), low, z, 3.0, 0.1, -4.0).is_err());
    assert!(bottom_bound(&flat(0.0), Point3::new(0.0, 0.0, 0.0), z, 3.0, 0.1, -4.0).is_ok());
    assert!(bottom_bound(&flat(-4.2), Point3::new(0.0, 0.0, -4.2), z, 3.0, 0.1, -4.0).is_err());
}

#[test]
fn nearest_point_projects_to_face_edge_and_vertex() {
    use camcraft_app::geometry::Triangle;
    let mesh = Mesh::from_facets(vec![Triangle::new(
        Point3::new(0.0, 0.0, -4.2),
        Point3::new(2.0, 0.0, -4.2),
        Point3::new(0.0, 2.0, -4.2),
    )]);
    for (centre, expected) in [
        (Point3::new(0.5, 0.5, -1.2), Point3::new(0.5, 0.5, -4.2)),
        (Point3::new(2.0, 2.0, -1.2), Point3::new(1.0, 1.0, -4.2)),
        (Point3::new(-1.0, -1.0, -1.2), Point3::new(0.0, 0.0, -4.2)),
    ] {
        let actual = nearest_point(&mesh, centre);
        assert!((actual.x - expected.x).abs() < 1e-12);
        assert!((actual.y - expected.y).abs() < 1e-12);
        assert!((actual.z - expected.z).abs() < 1e-12);
    }
}
