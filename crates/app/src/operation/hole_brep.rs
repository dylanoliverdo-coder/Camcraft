//! Hole centres from the B-rep (#6594 S2): the holes are still found on the
//! mesh (the same set), and then the centre and the radius of each upright
//! hole come from the model's cylinder faces of the same axis, where the STEP
//! import kept its face table. Each such face is checked against its own
//! facets first. The mesh fit stays where no face answers, and each hole
//! says which source it took and why. Nothing here guesses: a face that does
//! not lie on its facets, faces that do not agree, or a hole that matches no
//! face keeps the mesh fit.
//! Provenance: our own design over the import's face table; the cylinder is
//! the ISO 10303-42 one (a point on the axis, the axis, the radius). No
//! HSMWorks material consulted.

use camcraft_geometry::brep_faces::{BrepFaces, FaceSurface};
use camcraft_geometry::geometry::{Point3, Triangle, quat_rotate_point, transform_point};
use flecs_ecs::prelude::World;

use crate::drilling::{Counterbore, Hole};
use crate::schema::Location;

/// How far (mm) the mesh fit's centre and radius may be from a face's for
/// the face to be the hole's: the recognizer's own fit limit.
pub const MATCH_MM: f64 = 0.02;
/// How closely (mm) the faces of one hole must agree on its axis and radius.
const AGREE_MM: f64 = 1e-6;
/// The sine of the largest tilt of an axis from Z that still counts as Z.
const AXIS_SIN: f64 = 1e-9;
/// The slack (mm) over the table's chord for a vertex off its face, as the
/// load check allows (`brep_faces_check`).
const VERTEX_SLACK_MM: f64 = 0.001;

const NO_TABLE: &str = "the model holds no B-rep face table";

/// Where a hole's centre and radius came from.
#[derive(Clone, Debug, PartialEq)]
pub enum HoleCentreSource {
    /// The model's cylinder faces (table-wide ids, sorted).
    Brep { faces: Vec<u32> },
    /// The recognizer's fit to the mesh, and why no face answered.
    MeshFit { why: String },
}

impl HoleCentreSource {
    /// The readout word.
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            Self::Brep { .. } => "brep_face",
            Self::MeshFit { .. } => "mesh_fit",
        }
    }
}

fn mesh(why: &str) -> HoleCentreSource {
    HoleCentreSource::MeshFit { why: why.to_owned() }
}

/// One upright cylinder face, in the frame of the facets.
struct Cyl {
    face: u32,
    origin: Point3,
    axis: Point3,
    radius: f64,
    zmin: f64,
    zmax: f64,
    on_facets: bool,
}

impl Cyl {
    fn centre_at(&self, z: f64) -> Option<(f64, f64)> {
        let t = (z - self.origin.z) / self.axis.z;
        let (x, y) = (self.origin.x + self.axis.x * t, self.origin.y + self.axis.y * t);
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }
}

fn finite(p: Point3) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

/// The upright cylinder faces of `table`, moved by `loc` into the frame of
/// `facets`, each with the Z span of its facets and whether every vertex of
/// them lies on it within the chord and the slack. A face with a frame that
/// is not usable, or with no facets, is left out.
fn cylinders(table: &BrepFaces, facets: &[Triangle], loc: Location) -> Vec<Cyl> {
    let limit = table.chord_mm + VERTEX_SLACK_MM;
    let mut out = Vec::new();
    for (id, face) in table.faces.iter().enumerate() {
        let FaceSurface::Cylinder { origin, axis, radius } = face.surface else {
            continue;
        };
        let Ok(id) = u32::try_from(id) else {
            break;
        };
        let origin = transform_point(Point3::new(origin[0], origin[1], origin[2]), loc.pos, loc.rot);
        let a = quat_rotate_point(loc.rot, Point3::new(axis[0], axis[1], axis[2]));
        let len = (a.x * a.x + a.y * a.y + a.z * a.z).sqrt();
        if !(len.is_finite() && len > 1e-12 && radius.is_finite() && radius > 0.0 && finite(origin)) {
            continue;
        }
        let axis = Point3::new(a.x / len, a.y / len, a.z / len);
        if axis.x.hypot(axis.y) > AXIS_SIN {
            continue;
        }
        let mut c = Cyl { face: id, origin, axis, radius, zmin: f64::INFINITY, zmax: f64::NEG_INFINITY, on_facets: true };
        for r in table.ranges.iter().filter(|r| r.face == id) {
            for t in facets.get(r.start..r.end).unwrap_or(&[]) {
                for p in [t.a, t.b, t.c] {
                    c.zmin = c.zmin.min(p.z);
                    c.zmax = c.zmax.max(p.z);
                    let off = c.centre_at(p.z).map(|(x, y)| ((p.x - x).hypot(p.y - y) - radius).abs());
                    if !off.is_some_and(|d| d <= limit) {
                        c.on_facets = false;
                    }
                }
            }
        }
        if c.zmin <= c.zmax {
            out.push(c);
        }
    }
    out
}

fn refine_one(h: &mut Hole, cyls: &[Cyl]) -> HoleCentreSource {
    if !h.is_usable() {
        return mesh("the hole's numbers are not usable");
    }
    let mid = 0.5 * (h.entry_z + h.floor_z);
    let near: Vec<(&Cyl, (f64, f64))> = cyls
        .iter()
        .filter(|c| c.zmin < h.entry_z && c.zmax > h.floor_z && (c.radius - h.radius).abs() <= MATCH_MM)
        .filter_map(|c| c.centre_at(mid).map(|xy| (c, xy)))
        .filter(|(_, (x, y))| (x - h.xy.x).hypot(y - h.xy.y) <= MATCH_MM)
        .collect();
    let Some(&(first, (cx, cy))) = near.first() else {
        return mesh("no cylinder face of the model has its axis and radius");
    };
    if let Some((c, _)) = near.iter().find(|(c, _)| !c.on_facets) {
        return HoleCentreSource::MeshFit { why: format!("cylinder face {} does not lie on its facets", c.face) };
    }
    if near.iter().any(|(c, (x, y))| (x - cx).hypot(y - cy) > AGREE_MM || (c.radius - first.radius).abs() > AGREE_MM) {
        return mesh("its cylinder faces do not agree on one axis and radius");
    }
    h.xy.x = cx;
    h.xy.y = cy;
    h.radius = first.radius;
    let mut faces: Vec<u32> = near.iter().map(|(c, _)| c.face).collect();
    faces.sort_unstable();
    faces.dedup();
    HoleCentreSource::Brep { faces }
}

/// Sets the centre and the radius of each hole of `holes` from the cylinder
/// faces of `table` where they answer (see the module doc), and returns the
/// source of each hole. `facets` are the facets the holes were found on, in
/// the table's facet order, moved by `loc` from the table's frame.
pub fn refine_hole_centres(holes: &mut [Hole], table: Option<&BrepFaces>, facets: &[Triangle], loc: Location) -> Vec<HoleCentreSource> {
    let Some(table) = table else {
        return holes.iter().map(|_| mesh(NO_TABLE)).collect();
    };
    if !table.tiles(facets.len()) {
        return holes.iter().map(|_| mesh("the face table does not tile the facets")).collect();
    }
    let cyls = cylinders(table, facets, loc);
    holes.iter_mut().map(|h| refine_one(h, &cyls)).collect()
}

/// The counterbore rings follow the refinement of their stepped holes
/// (#7092 review): a ring of a hole of `before` (`bore_rings::ring_of`)
/// takes that hole's radius in `after`, so a Bore still finds it, and the
/// ring's own centre and radius come from its own cylinder faces by the
/// rules of [`refine_hole_centres`]; where they do not answer, the ring
/// keeps its mesh fit.
pub fn refine_rings(rings: &mut [Counterbore], before: &[Hole], after: &[Hole], table: Option<&BrepFaces>, facets: &[Triangle], loc: Location) {
    for c in rings.iter_mut() {
        if let Some((_, a)) = before.iter().zip(after).find(|(b, _)| b.stepped && super::super::bore_rings::ring_of(b, c)) {
            c.hole_radius = a.radius;
        }
    }
    let Some(table) = table.filter(|t| t.tiles(facets.len())) else {
        return;
    };
    let cyls = cylinders(table, facets, loc);
    for c in rings.iter_mut() {
        let mut wide = Hole { xy: c.xy, radius: c.radius, entry_z: c.entry_z, floor_z: c.floor_z, through: false, stepped: false };
        if matches!(refine_one(&mut wide, &cyls), HoleCentreSource::Brep { .. }) {
            c.xy = wide.xy;
            c.radius = wide.radius;
        }
    }
}

/// The face table of the model `name` and the frame of its facets in
/// `setup` (`setup_align::facets_in`), or none when the model is gone.
fn frame(world: &World, setup: Option<&str>, name: &str) -> Option<(Option<std::sync::Arc<BrepFaces>>, Location)> {
    let entity = crate::model::find_by_name(world, name)?;
    let own = crate::model::transform_of(world, &entity).unwrap_or_default();
    let loc = match crate::setup_align::alignment(world, setup).filter(|_| crate::setup_align::is_part(world, &entity)) {
        Some(a) => crate::setup_align::compose(a, own),
        None => own,
    };
    Some((crate::brep_faces::of(world, &entity), loc))
}

/// [`refine_hole_centres`] for the holes found on the facets of the model
/// `name` in the frame of `setup`. A model that is gone, or that holds no
/// table, keeps the mesh fit of every hole.
pub fn brep_hole_centres(world: &World, setup: Option<&str>, name: &str, holes: &mut [Hole], facets: &[Triangle]) -> Vec<HoleCentreSource> {
    let Some((table, loc)) = frame(world, setup, name) else {
        return holes.iter().map(|_| mesh(NO_TABLE)).collect();
    };
    refine_hole_centres(holes, table.as_deref(), facets, loc)
}

/// [`refine_rings`] for the rings found on the facets of the model `name`.
pub fn brep_ring_centres(world: &World, setup: Option<&str>, name: &str, rings: &mut [Counterbore], before: &[Hole], after: &[Hole], facets: &[Triangle]) {
    if let Some((table, loc)) = frame(world, setup, name) {
        refine_rings(rings, before, after, table.as_deref(), facets, loc);
    }
}
