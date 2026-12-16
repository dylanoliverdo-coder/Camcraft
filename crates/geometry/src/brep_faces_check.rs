//! The load checks of a B-rep face table (#6594). The vertex check: every
//! vertex of every facet must lie on the surface of its face, within the
//! chord tolerance the mesh was made at and one micrometre. The list check:
//! the id lists are sorted and agree both ways, each face and edge is in its
//! body, and every number is finite. A table that fails is stale or wrong
//! and is dropped, never used (the load check of the project file).
//! Provenance: point-to-plane, point-to-cylinder and point-to-cone distance,
//! as any analytic-geometry text gives them. No HSMWorks material consulted.

use crate::brep_faces::{BrepFaces, EdgeCurve, FaceSurface};
use crate::geometry::{Point3, Triangle};

fn finite(p: &[f64; 3]) -> bool {
    p.iter().all(|c| c.is_finite())
}

/// A finite direction that is not zero.
fn direction_ok(p: &[f64; 3]) -> bool {
    finite(p) && p.iter().any(|c| *c != 0.0)
}

/// Strictly rising: sorted, without repeats (what `binary_search` needs).
fn rising(ids: &[u32]) -> bool {
    ids.windows(2).all(|w| w[0] < w[1])
}

fn surface_ok(s: &FaceSurface) -> bool {
    match s {
        FaceSurface::Plane { origin, normal } => finite(origin) && direction_ok(normal),
        FaceSurface::Cylinder { origin, axis, radius } => finite(origin) && direction_ok(axis) && radius.is_finite() && *radius > 0.0,
        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
            finite(origin) && direction_ok(axis) && radius_at_origin.is_finite() && half_angle.is_finite() && half_angle.abs() < std::f64::consts::FRAC_PI_2
        }
        FaceSurface::Spline | FaceSurface::Other => true,
    }
}

fn curve_ok(c: &EdgeCurve) -> bool {
    match c {
        EdgeCurve::Line { a, b } => finite(a) && finite(b),
        EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
            finite(center) && direction_ok(axis) && direction_ok(x) && radius.is_finite() && *radius > 0.0 && start.is_finite() && sweep.is_finite()
        }
        EdgeCurve::Other | EdgeCurve::Unread => true,
    }
}

impl BrepFaces {
    /// Check what [`tiles`](Self::tiles) does not and what the lookups
    /// trust: each face's edges and each edge's faces rise (sorted, no
    /// repeats; `faces_between` uses `binary_search`); face `f` lists edge
    /// `e` exactly when edge `e` lists face `f`; each face is in its body's
    /// face span and each edge in the edge span of the bodies of its faces;
    /// the body spans run in order without overlap; every surface, curve,
    /// end point and tolerance is finite, every direction is not zero, every
    /// cylinder and circle radius is above zero, and a cone's radius and
    /// angle are finite with the angle less than a right angle (a cone of
    /// radius 0 at its origin is legal STEP). Call it only for a table that
    /// tiles. `Err` names the first fault.
    pub fn list_check(&self) -> Result<(), String> {
        for w in self.bodies.windows(2) {
            if w[0].facets.end > w[1].facets.start || w[0].faces.end > w[1].faces.start || w[0].edges.end > w[1].edges.start {
                return Err("its body spans overlap or are out of order".to_string());
            }
        }
        for (i, f) in self.faces.iter().enumerate() {
            let id = u32::try_from(i).map_err(|_| format!("face {i} is past the id range"))?;
            if !rising(&f.edges) {
                return Err(format!("face {i} lists its edges out of order or twice"));
            }
            if !surface_ok(&f.surface) {
                return Err(format!("face {i} has a surface with a number that is not usable"));
            }
            let body = self.bodies.get(usize::try_from(f.body).map_err(|_| format!("face {i} names no body"))?).ok_or_else(|| format!("face {i} names no body"))?;
            if !body.faces.contains(&i) {
                return Err(format!("face {i} is outside the faces of its body {}", f.body));
            }
            for &e in &f.edges {
                let edge = self.edge(e).ok_or_else(|| format!("face {i} names edge {e}, which is not in the table"))?;
                if edge.faces.binary_search(&id).is_err() {
                    return Err(format!("face {i} lists edge {e}, but the edge does not list the face"));
                }
                if !body.edges.contains(&usize::try_from(e).map_err(|_| format!("edge {e} is past the id range"))?) {
                    return Err(format!("edge {e} is outside the edges of body {}", f.body));
                }
            }
        }
        for (i, e) in self.edges.iter().enumerate() {
            let id = u32::try_from(i).map_err(|_| format!("edge {i} is past the id range"))?;
            if !rising(&e.faces) {
                return Err(format!("edge {i} lists its faces out of order or twice"));
            }
            if !e.tolerance.is_finite() || e.tolerance < 0.0 || !finite(&e.ends[0]) || !finite(&e.ends[1]) || !curve_ok(&e.curve) {
                return Err(format!("edge {i} has a number that is not usable"));
            }
            if e.gap_mm.is_some_and(|g| !g.is_finite() || g < 0.0) {
                return Err(format!("edge {i} has a measured gap that is not a length"));
            }
            for &f in &e.faces {
                let face = self.face(f).ok_or_else(|| format!("edge {i} names face {f}, which is not in the table"))?;
                if face.edges.binary_search(&id).is_err() {
                    return Err(format!("edge {i} lists face {f}, but the face does not list the edge"));
                }
            }
        }
        Ok(())
    }
}

/// The slack above the chord (mm): one micrometre.
pub const VERTEX_SLACK_MM: f64 = 0.001;

fn sub(a: [f64; 3], b: Point3) -> [f64; 3] {
    [a[0] - b.x, a[1] - b.y, a[2] - b.z]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The distance (mm) of `p` from `surface`, for a plane, cylinder or cone;
/// `None` for a face that is a spline or other (not checked) and for a
/// degenerate frame.
#[must_use]
pub fn distance_to(surface: &FaceSurface, p: Point3) -> Option<f64> {
    let direction = |axis: [f64; 3]| {
        let n = dot(axis, axis).sqrt();
        (n.is_finite() && n > 1e-12).then(|| [axis[0] / n, axis[1] / n, axis[2] / n])
    };
    match surface {
        FaceSurface::Plane { origin, normal } => {
            let n = direction(*normal)?;
            Some(dot(sub(*origin, p), n).abs())
        }
        FaceSurface::Cylinder { origin, axis, radius } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = dot(q, d);
            let perp = [q[0] - along * d[0], q[1] - along * d[1], q[2] - along * d[2]];
            Some((dot(perp, perp).sqrt() - radius).abs())
        }
        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = -dot(q, d);
            let perp = [q[0] + along * d[0], q[1] + along * d[1], q[2] + along * d[2]];
            let radius = radius_at_origin + along * half_angle.tan();
            Some((dot(perp, perp).sqrt() - radius).abs() * half_angle.cos().abs())
        }
        FaceSurface::Spline | FaceSurface::Other => None,
    }
}

impl BrepFaces {
    /// Check that each vertex of each facet lies on its face's plane,
    /// cylinder or cone within `chord_mm` + [`VERTEX_SLACK_MM`]. A spline or
    /// other face is not checked. `Err` names the first facet that fails, a
    /// chord that is not a finite length of zero or more, or a plane,
    /// cylinder or cone with a zero or not finite direction (it is not
    /// skipped: a table read from a file must not pass by a broken frame).
    pub fn vertex_check(&self, facets: &[Triangle]) -> Result<(), String> {
        if !self.chord_mm.is_finite() || self.chord_mm < 0.0 {
            return Err(format!("its chord {} is not a length", self.chord_mm));
        }
        let limit = self.chord_mm + VERTEX_SLACK_MM;
        for r in &self.ranges {
            let face = self.face(r.face).ok_or_else(|| format!("facets {}..{} name face {}, which is not in the table", r.start, r.end, r.face))?;
            let checked = !matches!(face.surface, FaceSurface::Spline | FaceSurface::Other);
            for i in r.start..r.end {
                let t = facets.get(i).ok_or_else(|| format!("facet {i} is not in the mesh"))?;
                for p in [t.a, t.b, t.c] {
                    match distance_to(&face.surface, p) {
                        Some(d) if d.is_nan() || d > limit => {
                            return Err(format!("facet {i} has a vertex {d:.6} mm off its face {} (limit {limit:.6} mm)", r.face));
                        }
                        None if checked => return Err(format!("face {} has no usable direction", r.face)),
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep_faces::{BodyKind, BodySpan, BrepFace};
    use crate::face_ranges::FacetRange;

    /// One facet on the plane z = 0, held by one face of `surface`.
    fn one(surface: FaceSurface, chord_mm: f64) -> (BrepFaces, Vec<Triangle>) {
        let facets = vec![Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0))];
        let table = BrepFaces {
            ranges: vec![FacetRange { start: 0, end: 1, face: 0 }],
            faces: vec![BrepFace { surface, forward: true, edges: Vec::new(), body: 0 }],
            edges: Vec::new(),
            bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..1, faces: 0..1, edges: 0..0 }],
            chord_mm,
        };
        (table, facets)
    }

    fn plane(normal: [f64; 3], z: f64) -> FaceSurface {
        FaceSurface::Plane { origin: [0.0, 0.0, z], normal }
    }

    #[test]
    fn vertex_check_passes_a_plane_its_facets_lie_on() {
        let (t, f) = one(plane([0.0, 0.0, 2.0], 0.0), 0.01);
        assert_eq!(t.vertex_check(&f), Ok(()));
        // Off by the chord plus less than the slack: still on.
        let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0105), 0.01);
        assert_eq!(t.vertex_check(&f), Ok(()));
    }

    #[test]
    fn vertex_check_refuses_a_plane_past_the_chord_and_the_slack() {
        let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0115), 0.01);
        assert!(t.vertex_check(&f).is_err());
    }

    #[test]
    fn vertex_check_refuses_a_degenerate_frame_instead_of_skipping_it() {
        for surface in [
            plane([0.0, 0.0, 0.0], 0.0),
            plane([f64::NAN, 0.0, 1.0], 0.0),
            FaceSurface::Cylinder { origin: [0.0; 3], axis: [0.0; 3], radius: 1.0 },
            FaceSurface::Cone { origin: [0.0; 3], axis: [0.0; 3], radius_at_origin: 1.0, half_angle: 0.1 },
        ] {
            let (t, f) = one(surface.clone(), 0.01);
            assert!(t.vertex_check(&f).is_err(), "{surface:?}");
        }
    }

    #[test]
    fn vertex_check_refuses_a_chord_that_is_not_a_length() {
        for chord in [f64::NAN, f64::INFINITY, -1.0] {
            let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0), chord);
            assert!(t.vertex_check(&f).is_err(), "chord {chord}");
        }
    }

    #[test]
    fn vertex_check_does_not_check_spline_and_other_faces() {
        for surface in [FaceSurface::Spline, FaceSurface::Other] {
            let (t, f) = one(surface, 0.01);
            assert_eq!(t.vertex_check(&f), Ok(()));
        }
    }

    /// One facet with the corners `p`, held by one face of `surface`.
    fn on(surface: FaceSurface, p: [[f64; 3]; 3]) -> Result<(), String> {
        let (mut t, _) = one(surface, 0.01);
        let at = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        t.chord_mm = 0.01;
        t.vertex_check(&[Triangle::new(at(p[0]), at(p[1]), at(p[2]))])
    }

    #[test]
    fn vertex_check_holds_a_cylinder_to_the_chord_and_the_slack() {
        // Three corners one millimetre from the x axis; the limit is 0.011.
        let p = [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]];
        let cyl = |radius: f64| FaceSurface::Cylinder { origin: [0.0; 3], axis: [2.0, 0.0, 0.0], radius };
        assert_eq!(on(cyl(1.0), p), Ok(()));
        assert_eq!(on(cyl(1.0105), p), Ok(()));
        assert!(on(cyl(1.0115), p).is_err());
        assert!(on(cyl(0.9885), p).is_err());
    }

    #[test]
    fn vertex_check_holds_a_cone_to_the_chord_and_the_slack_along_its_normal() {
        // Half angle 0.5 rad: the radius grows by tan(0.5) per millimetre
        // along +x, and a radius error d is d cos(0.5) off the surface.
        let h: f64 = 0.5;
        let p = [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0 + h.tan()], [0.0, 1.0, 0.0]];
        let cone = |r0: f64| FaceSurface::Cone { origin: [0.0; 3], axis: [1.0, 0.0, 0.0], radius_at_origin: r0, half_angle: h };
        assert_eq!(on(cone(1.0), p), Ok(()));
        // 0.012 cos(0.5) = 0.01053: inside 0.011 only with the cos.
        assert_eq!(on(cone(1.012), p), Ok(()));
        // 0.0135 cos(0.5) = 0.01185: outside.
        assert!(on(cone(1.0135), p).is_err());
        // The axis the other way round: the second corner is now off.
        let flipped = FaceSurface::Cone { origin: [0.0; 3], axis: [-1.0, 0.0, 0.0], radius_at_origin: 1.0, half_angle: h };
        assert!(on(flipped, p).is_err());
    }

    /// Two plane faces that share edge 0, in one body: a table whose lists agree.
    fn two() -> BrepFaces {
        let face = |edges: Vec<u32>| BrepFace { surface: plane([0.0, 0.0, 1.0], 0.0), forward: true, edges, body: 0 };
        BrepFaces {
            ranges: vec![FacetRange { start: 0, end: 1, face: 0 }, FacetRange { start: 1, end: 2, face: 1 }],
            faces: vec![face(vec![0]), face(vec![0, 1])],
            edges: vec![
                crate::brep_faces::BrepEdge { curve: EdgeCurve::Line { a: [0.0; 3], b: [1.0, 0.0, 0.0] }, faces: vec![0, 1], seam: false, tolerance: 0.01, gap_mm: Some(0.002), ends: [[0.0; 3], [1.0, 0.0, 0.0]] },
                crate::brep_faces::BrepEdge { curve: EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 1.0, start: 0.0, sweep: 1.0 }, faces: vec![1], seam: true, tolerance: 0.01, gap_mm: None, ends: [[1.0, 0.0, 0.0], [0.5, 0.8, 0.0]] },
            ],
            bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..2, faces: 0..2, edges: 0..2 }],
            chord_mm: 0.01,
        }
    }

    #[test]
    fn list_check_passes_lists_that_agree() {
        assert_eq!(two().list_check(), Ok(()));
        // A gap of zero is a length (#6594): a bare edge with no measured trim gap.
        let mut t = two();
        t.edges[0].gap_mm = Some(0.0);
        assert_eq!(t.list_check(), Ok(()));
    }

    #[test]
    fn list_check_refuses_each_fault_by_name() {
        let mut cases: Vec<(&str, BrepFaces)> = Vec::new();
        let mut t = two();
        t.faces[1].edges = vec![1, 0];
        cases.push(("face edges out of order", t));
        // Repeats keep every `binary_search` of the two-way check true, so
        // only the rising rule catches them.
        let mut t = two();
        t.faces[1].edges = vec![0, 0, 1];
        cases.push(("face edges repeated", t));
        let mut t = two();
        t.edges[0].faces = vec![0, 0, 1];
        cases.push(("edge faces repeated", t));
        let mut t = two();
        t.edges[0].faces = vec![1];
        cases.push(("face lists an edge that does not list it", t));
        let mut t = two();
        t.faces[0].edges = Vec::new();
        cases.push(("edge lists a face that does not list it", t));
        let mut t = two();
        t.bodies[0].faces = 0..1;
        cases.push(("face outside its body", t));
        let mut t = two();
        t.bodies[0].edges = 0..1;
        cases.push(("edge outside its body", t));
        let mut t = two();
        t.bodies.push(BodySpan { kind: BodyKind::Sheet, facets: 1..2, faces: 2..2, edges: 2..2 });
        cases.push(("body facet spans overlap", t));
        // Facets in order, so only the face or the edge part of the rule
        // catches these.
        let mut t = two();
        t.bodies.push(BodySpan { kind: BodyKind::Sheet, facets: 2..2, faces: 1..2, edges: 2..2 });
        cases.push(("body face spans overlap", t));
        let mut t = two();
        t.bodies.push(BodySpan { kind: BodyKind::Sheet, facets: 2..2, faces: 2..2, edges: 1..2 });
        cases.push(("body edge spans overlap", t));
        let mut t = two();
        t.edges[0].tolerance = -0.1;
        cases.push(("negative tolerance", t));
        for (name, gap) in [("negative gap", -1e-9), ("gap not a number", f64::NAN), ("gap not finite", f64::INFINITY)] {
            let mut t = two();
            t.edges[1].gap_mm = Some(gap);
            cases.push((name, t));
        }
        let mut t = two();
        t.edges[0].ends[1][2] = f64::INFINITY;
        cases.push(("an end that is not finite", t));
        let mut t = two();
        t.edges[0].curve = EdgeCurve::Line { a: [f64::NAN, 0.0, 0.0], b: [1.0, 0.0, 0.0] };
        cases.push(("a line that is not finite", t));
        let mut t = two();
        t.edges[1].curve = EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 0.0, start: 0.0, sweep: 1.0 };
        cases.push(("a circle of zero radius", t));
        let mut t = two();
        t.edges[1].curve = EdgeCurve::Circle { center: [0.0; 3], axis: [0.0; 3], x: [1.0, 0.0, 0.0], radius: 1.0, start: 0.0, sweep: 1.0 };
        cases.push(("a circle with no axis", t));
        let mut t = two();
        t.faces[0].surface = FaceSurface::Cylinder { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius: 0.0 };
        cases.push(("a cylinder of zero radius", t));
        let mut t = two();
        t.faces[0].surface = FaceSurface::Cone { origin: [0.0; 3], axis: [0.0, 0.0, 1.0], radius_at_origin: 1.0, half_angle: 2.0 };
        cases.push(("a cone past a right angle", t));
        for (case, t) in cases {
            assert!(t.list_check().is_err(), "{case}");
        }
    }
}
