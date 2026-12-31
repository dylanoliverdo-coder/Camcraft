//! Align ONE model to a setup's Z plane from a picked face (#4565): the
//! face's outward normal turned onto the setup's -Z (face down, the part
//! above the plane) or +Z (face up), about that model's own bounds
//! centre, and optionally set on setup Z = 0. The result is the model's
//! new DOCUMENT pose, for `AlignModelToZPlane` to store through
//! `MoveModel`. Unlike [`super::plane`] (#330) it never produces a setup
//! alignment: the setup's transform for all parts is an input, not the
//! write target. Pure: nothing here writes the world.
//!
//! Let `A` be the setup's part alignment and `L` the model's document
//! pose. The solve runs on the setup pose `A * L`, and the solved setup
//! pose comes back to the document frame through `A^-1`.
//!
//! Provenance: our own design over plain datum-face practice (stand a
//! part on a datum face); the turn is the shortest-arc quaternion that
//! `super::plane` uses (Shoemake, "Animating rotation with quaternion
//! curves", SIGGRAPH 1985). No vendor material consulted.

use flecs_ecs::prelude::{Entity, World};

use crate::cl::ArcPlane;
use crate::geometry::{Point3, normalize_quat, quat_rotate_point, transform_point};
use crate::model;
use crate::operation::GeoSel;
use crate::schema::Location;
use crate::setup_align;

use super::align::{cross, dot, norm};
use super::plane::{Datum, LAND_TOL_RAD, datum_of, shortest_arc};

/// A step that moves the model less than this (mm) is no move.
const STILL_MM: f64 = 1e-9;

/// Which way the picked face's outside looks after the alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceDir {
    /// The face looks along setup -Z: the part stands above the plane.
    Down,
    /// The face looks along setup +Z.
    Up,
}

/// How to align the model: the face direction, and whether the picked
/// face is set on setup Z = 0 or the model keeps its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelLay {
    pub dir: FaceDir,
    /// Set the picked face's plane on setup Z = 0.
    pub place: bool,
}

/// A solved alignment of one model.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelZAlign {
    /// The model's new pose in the DOCUMENT frame (what `MoveModel` stores).
    pub pose: Location,
    /// The same pose as the setup holds it (what the viewport shows).
    pub setup_pose: Location,
    /// The setup-frame direction the picked face's outside now looks along.
    pub target: [f64; 3],
    /// The setup whose frame the solve ran in; `None` on a document
    /// without setups (the document frame).
    pub setup: Option<String>,
}

/// The target normal of a face direction, in the setup frame.
fn face_target(dir: FaceDir) -> [f64; 3] {
    match dir {
        FaceDir::Down => [0.0, 0.0, -1.0],
        FaceDir::Up => [0.0, 0.0, 1.0],
    }
}

fn finite(l: Location) -> bool {
    [l.pos.x, l.pos.y, l.pos.z].iter().chain(&l.rot).all(|v| v.is_finite())
}

/// A unit quaternion that `normalize_quat` returns unchanged, so the
/// pose-writing command stores exactly the solved bits.
fn settled(mut q: [f64; 4]) -> Option<[f64; 4]> {
    for _ in 0..4 {
        let n = normalize_quat(q)?;
        if n == q {
            break;
        }
        q = n;
    }
    Some(q)
}

/// The model and its picked face, checked: a live part, and exactly one
/// flat face of that part. The refusals name what is wrong.
fn checked_datum(world: &World, name: &str, picks: &[GeoSel]) -> Result<(Entity, Datum), String> {
    let entity = model::find_by_name(world, name).ok_or_else(|| format!("'{name}' is no longer in the document"))?;
    if model::is_fixture(world, &entity) {
        return Err(format!("'{name}' is a fixture - the Fixtures page places it; select a part"));
    }
    if !setup_align::is_part(world, &entity) {
        return Err(format!("'{name}' is not a part - select an imported model"));
    }
    if picks.is_empty() {
        return Err(format!("no face is picked - pick a flat face of '{name}'"));
    }
    if let Some(g) = picks.iter().find(|g| g.entity != name) {
        let steel = model::find_by_name(world, &g.entity).is_some_and(|e| model::is_fixture(world, &e));
        return Err(if steel {
            format!("'{}' is a fixture - pick a flat face of '{name}'", g.entity)
        } else {
            format!("{} is on '{}', not on '{name}' - pick a flat face of '{name}'", super::geo_label(world, g), g.entity)
        });
    }
    // The shared reader: one flat face, with the edge, vertex, curved,
    // sketch, degenerate, no-area and vanished refusals by name.
    Ok((entity, datum_of(world, picks)?))
}

/// Is `picks` exactly one flat face of the part `name`? The pick
/// refusals of [`align_model_to_z`], without the solve: the Model page
/// uses it to keep the last valid face when a click is refused.
pub fn model_face_pick(world: &World, name: &str, picks: &[GeoSel]) -> Result<(), String> {
    checked_datum(world, name, picks).map(|_| ())
}

/// Solve the alignment of model `name` from `picks` (exactly one flat
/// face of that model) in the frame of `setup` (`None`: the active
/// setup). Every refusal names what is wrong; nothing is written.
pub fn align_model_to_z(
    world: &World,
    name: &str,
    setup: Option<&str>,
    picks: &[GeoSel],
    lay: ModelLay,
) -> Result<ModelZAlign, String> {
    let setup = match setup {
        Some(s) if !crate::setup::exists(world, s) => return Err(format!("no setup named '{s}'")),
        Some(s) => Some(s.to_owned()),
        None => crate::setup::active(world),
    };
    let (entity, datum) = checked_datum(world, name, picks)?;
    let stored = setup.as_deref().and_then(|s| setup_align::stored(world, s));
    let held = stored.unwrap_or_default();
    if !finite(held) {
        let s = setup.as_deref().unwrap_or_default();
        return Err(format!("setup '{s}' holds the parts with a transform that is not finite - reset its part alignment"));
    }
    let doc = model::transform_of(world, &entity).unwrap_or_default();
    if !finite(doc) {
        return Err(format!("'{name}' has a pose that is not finite - type its position on the Model page"));
    }
    let now = setup_align::compose(held, doc);
    let datum = datum.through(held);
    let tris = model::facets_of(world, &entity).ok_or_else(|| format!("'{name}' has no geometry to align"))?;
    let b = setup_align::bounds(tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| transform_point(p, now.pos, now.rot)))
        .ok_or_else(|| format!("'{name}' has no geometry to align"))?;
    let c = Point3::new(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), 0.5 * (b.min.z + b.max.z));
    let target = face_target(lay.dir);
    let unusable = || format!("the picked face of '{name}' does not make a usable turn - pick another face");
    let rot = shortest_arc(datum.normal, target, ArcPlane::Xy).ok_or_else(unusable)?;
    // Prove the landing by the sine of the miss, as `plane::lay_datum`
    // does: a turn that misses the axis is refused, never stored.
    let landed = quat_rotate_point(rot, Point3::new(datum.normal[0], datum.normal[1], datum.normal[2]));
    let landed = [landed.x, landed.y, landed.z];
    if !(dot(landed, target) > 0.0 && norm(cross(landed, target)) <= LAND_TOL_RAD) {
        return Err(unusable());
    }
    // The turn about the model's bounds centre: p' = R (p - c) + c. The
    // centre keeps its X and Y; with `place` only Z carries the face.
    let rc = quat_rotate_point(rot, c);
    let mut pos = Point3::new(c.x - rc.x, c.y - rc.y, c.z - rc.z);
    if lay.place {
        let a = transform_point(Point3::new(datum.anchor[0], datum.anchor[1], datum.anchor[2]), pos, rot);
        pos.z -= a.z;
    }
    let step = Location { pos, rot };
    if !finite(step) {
        return Err(format!("the alignment of '{name}' is not finite - pick another face"));
    }
    let still = |v: f64| v.abs() <= STILL_MM;
    if setup_align::is_identity_rot(rot) && still(pos.x) && still(pos.y) && still(pos.z) {
        return Err(if lay.place {
            format!("'{name}' already has that face on the setup Z = 0 plane")
        } else {
            format!("'{name}' already has that face turned that way")
        });
    }
    let mut setup_pose = setup_align::compose(step, now);
    setup_pose.rot = settled(setup_pose.rot).ok_or_else(unusable)?;
    // No stored alignment: the document frame IS the setup frame, bit for bit.
    let mut pose = match stored {
        Some(a) => setup_align::compose(setup_align::inverse(a), setup_pose),
        None => setup_pose,
    };
    pose.rot = settled(pose.rot).ok_or_else(unusable)?;
    if !(finite(pose) && finite(setup_pose)) {
        return Err(format!("the solved pose of '{name}' is not finite - pick another face"));
    }
    Ok(ModelZAlign { pose, setup_pose, target, setup })
}
