//! The file mirror of a STEP model's B-rep face table (#6594,
//! `schema::BrepFaces`): the exact surface of each face, the exact curve of
//! each edge and the facet ranges each face became.
//!
//! No version step (the `source_faces` and `solids` precedent, condition (a)
//! of the order): the key is optional, and `EntityDto` does not deny unknown
//! keys, so an older build drops it and reads the model exactly as it did.
//! The key never refuses a file. A table that does not read, does not tile
//! the facets it rides, has lists that do not hold together, states a chord
//! coarser than its model's, belongs to a model of unknown fidelity, or has
//! a vertex off its face (past its chord plus one micrometre) is dropped at
//! load with a load note that names the model, never trusted; the model
//! still opens.
//! Provenance: our own DTO, the pattern of the other entity keys.

use std::ops::Range;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};
use serde::{Deserialize, Deserializer, Serialize};

use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;
use camcraft_geometry::geometry::Triangle;

use crate::model;

type V3 = [f64; 3];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SurfaceDto {
    Plane { origin: V3, normal: V3 },
    Cylinder { origin: V3, axis: V3, radius: f64 },
    Cone { origin: V3, axis: V3, radius_at_origin: f64, half_angle: f64 },
    Spline,
    Other,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct FaceDto {
    surface: SurfaceDto,
    forward: bool,
    edges: Vec<u32>,
    body: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
enum CurveDto {
    Line { a: V3, b: V3 },
    Circle { center: V3, axis: V3, x: V3, radius: f64, start: f64, sweep: f64 },
    Other,
    Unread,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct EdgeDto {
    curve: CurveDto,
    faces: Vec<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    seam: bool,
    tolerance: f64,
    /// The measured gap (mm), #6594. Optional: a file without it reads as
    /// "not measured", and an older build drops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gap: Option<f64>,
    ends: [V3; 2],
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum KindDto {
    Solid,
    Sheet,
    Partial,
}

/// `[start, end]` pairs: the body's facets, faces and edges.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
struct BodyDto {
    kind: KindDto,
    facets: [usize; 2],
    faces: [usize; 2],
    edges: [usize; 2],
}

/// The table, as in `source_faces`: `ranges` are `[start, end, face]`
/// triples, which say that facets `start..end` came from face `face`. A
/// face past `u32` does not read.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
pub struct BrepFacesDto {
    chord_mm: f64,
    ranges: Vec<(usize, usize, u32)>,
    faces: Vec<FaceDto>,
    edges: Vec<EdgeDto>,
    bodies: Vec<BodyDto>,
    /// Set only by [`lenient`] for a key that did not read: why. Never
    /// written; the load turns it into a note.
    #[serde(skip)]
    unread: Option<String>,
}

fn span(r: &Range<usize>) -> [usize; 2] {
    [r.start, r.end]
}

fn range(p: [usize; 2]) -> Range<usize> {
    p[0]..p[1]
}

impl BrepFacesDto {
    #[must_use]
    pub fn of(t: &BrepFaces) -> Self {
        BrepFacesDto {
            chord_mm: t.chord_mm,
            ranges: t.ranges.iter().map(|r| (r.start, r.end, r.face)).collect(),
            faces: t
                .faces
                .iter()
                .map(|f| FaceDto {
                    surface: match f.surface {
                        FaceSurface::Plane { origin, normal } => SurfaceDto::Plane { origin, normal },
                        FaceSurface::Cylinder { origin, axis, radius } => SurfaceDto::Cylinder { origin, axis, radius },
                        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
                            SurfaceDto::Cone { origin, axis, radius_at_origin, half_angle }
                        }
                        FaceSurface::Spline => SurfaceDto::Spline,
                        FaceSurface::Other => SurfaceDto::Other,
                    },
                    forward: f.forward,
                    edges: f.edges.clone(),
                    body: f.body,
                })
                .collect(),
            edges: t
                .edges
                .iter()
                .map(|e| EdgeDto {
                    curve: match e.curve {
                        EdgeCurve::Line { a, b } => CurveDto::Line { a, b },
                        EdgeCurve::Circle { center, axis, x, radius, start, sweep } => {
                            CurveDto::Circle { center, axis, x, radius, start, sweep }
                        }
                        EdgeCurve::Other => CurveDto::Other,
                        EdgeCurve::Unread => CurveDto::Unread,
                    },
                    faces: e.faces.clone(),
                    seam: e.seam,
                    tolerance: e.tolerance,
                    gap: e.gap_mm,
                    ends: e.ends,
                })
                .collect(),
            bodies: t
                .bodies
                .iter()
                .map(|b| BodyDto {
                    kind: match b.kind {
                        BodyKind::Solid => KindDto::Solid,
                        BodyKind::Sheet => KindDto::Sheet,
                        BodyKind::Partial => KindDto::Partial,
                    },
                    facets: span(&b.facets),
                    faces: span(&b.faces),
                    edges: span(&b.edges),
                })
                .collect(),
            unread: None,
        }
    }

    /// The table for a model of `facets`, meshed at `model_chord_mm`, or why
    /// it is dropped: the key did not read, the ranges or ids do not tile
    /// the facets, a body span is outside the table, the lists do not agree
    /// or hold a number that is not usable (`BrepFaces::list_check`), the
    /// table states a chord coarser than the model's, or a vertex is off its
    /// face. One pass over the facets.
    pub fn to_table(&self, facets: &[Triangle], model_chord_mm: f64) -> Result<BrepFaces, String> {
        if let Some(why) = &self.unread {
            return Err(format!("does not read ({why})"));
        }
        let table = self.build();
        if !table.tiles(facets.len()) {
            return Err(format!("does not tile its {} facets", facets.len()));
        }
        let within = |r: &Range<usize>, n: usize| r.start <= r.end && r.end <= n;
        let (nt, nf, ne) = (facets.len(), table.faces.len(), table.edges.len());
        if !table.bodies.iter().all(|b| within(&b.facets, nt) && within(&b.faces, nf) && within(&b.edges, ne)) {
            return Err("has a body span outside the table".to_string());
        }
        table.list_check().map_err(|why| format!("does not hold together ({why})"))?;
        // The vertex check allows the table's chord: a file must not widen it
        // past the chord its model was meshed at.
        if table.chord_mm.is_nan() || table.chord_mm > model_chord_mm + CHORD_SLACK_MM {
            return Err(format!("states a chord of {} mm, coarser than the {model_chord_mm} mm its model was meshed at", table.chord_mm));
        }
        table.vertex_check(facets).map_err(|why| format!("does not fit its facets ({why})"))?;
        Ok(table)
    }

    /// The table the key holds, with no check.
    fn build(&self) -> BrepFaces {
        BrepFaces {
            ranges: self.ranges.iter().map(|&(start, end, face)| FacetRange { start, end, face }).collect(),
            faces: self
                .faces
                .iter()
                .map(|f| BrepFace {
                    surface: match f.surface {
                        SurfaceDto::Plane { origin, normal } => FaceSurface::Plane { origin, normal },
                        SurfaceDto::Cylinder { origin, axis, radius } => FaceSurface::Cylinder { origin, axis, radius },
                        SurfaceDto::Cone { origin, axis, radius_at_origin, half_angle } => {
                            FaceSurface::Cone { origin, axis, radius_at_origin, half_angle }
                        }
                        SurfaceDto::Spline => FaceSurface::Spline,
                        SurfaceDto::Other => FaceSurface::Other,
                    },
                    forward: f.forward,
                    edges: f.edges.clone(),
                    body: f.body,
                })
                .collect(),
            edges: self
                .edges
                .iter()
                .map(|e| BrepEdge {
                    curve: match e.curve {
                        CurveDto::Line { a, b } => EdgeCurve::Line { a, b },
                        CurveDto::Circle { center, axis, x, radius, start, sweep } => {
                            EdgeCurve::Circle { center, axis, x, radius, start, sweep }
                        }
                        CurveDto::Other => EdgeCurve::Other,
                        CurveDto::Unread => EdgeCurve::Unread,
                    },
                    faces: e.faces.clone(),
                    seam: e.seam,
                    tolerance: e.tolerance,
                    gap_mm: e.gap,
                    ends: e.ends,
                })
                .collect(),
            bodies: self
                .bodies
                .iter()
                .map(|b| BodySpan {
                    kind: match b.kind {
                        KindDto::Solid => BodyKind::Solid,
                        KindDto::Sheet => BodyKind::Sheet,
                        KindDto::Partial => BodyKind::Partial,
                    },
                    facets: range(b.facets),
                    faces: range(b.faces),
                    edges: range(b.edges),
                })
                .collect(),
            chord_mm: self.chord_mm,
        }
    }
}

/// The round-off a stored chord may sit above its model's chord (mm): one
/// nanometre, as `geometry::import::step::coarse` allows.
const CHORD_SLACK_MM: f64 = 1e-9;

/// Read the key without ever refusing the file: a value that is not a table
/// becomes a table marked unread, which the load drops with a note naming
/// the model (the key carries no version step, so a file must open as it
/// would without it).
pub(super) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<BrepFacesDto>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    // A `null` key is no key: the model opens without a table and no note.
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_value::<BrepFacesDto>(value).unwrap_or_else(|e| BrepFacesDto {
        unread: Some(e.to_string()),
        ..BrepFacesDto::default()
    })))
}

/// The saved form of `entity`'s table: only one that stands for the facets
/// the model holds now (`brep_faces::of` is none for a stale table).
#[must_use]
pub(super) fn collect(world: &World, entity: &Entity) -> Option<BrepFacesDto> {
    crate::brep_faces::of(world, entity).map(|t| BrepFacesDto::of(&t))
}

/// Land a loaded table on model `owner` (`entity`), after its facets and
/// its revision (the table is read only at the revision it lands with). A
/// table that fails is not landed, and the load note that says so is
/// returned; the model opens without it.
#[must_use]
pub(super) fn land(world: &World, entity: &Entity, dto: Option<&BrepFacesDto>, owner: &str) -> Option<String> {
    let facets = model::facets_of(world, entity);
    // The chord the model's facets were made at: its recorded coarse chord,
    // else the importer's chord cap. A model of unknown fidelity has none
    // the table can be held to.
    let chord = crate::model_fidelity::chord_of(world, entity).unwrap_or(crate::geometry::import::step::CHORD_CAP);
    let unknown = crate::model_fidelity::is_unknown(chord);
    match dto.map(|d| if unknown { Err("belongs to a model of unknown fidelity".to_string()) } else { d.to_table(facets.as_deref().unwrap_or(&[]), chord) }) {
        Some(Ok(table)) => {
            crate::brep_faces::set(world, entity, Some(&Arc::new(table)));
            None
        }
        Some(Err(why)) => {
            crate::brep_faces::set(world, entity, None);
            Some(format!("model '{owner}': its B-rep face table {why}; it is dropped, and the model opens without it"))
        }
        None => {
            crate::brep_faces::set(world, entity, None);
            None
        }
    }
}

#[cfg(test)]
#[path = "brep_faces_dto_tests.rs"]
mod tests;
