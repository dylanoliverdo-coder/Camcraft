//! Modeled internal thread detector (#6374, slice S2): finds coaxial crest
//! and root cylinders with helical flank faces between them, fits each
//! boundary chain of the mesh alone to a helix for the lead, the hand and
//! the starts, and reads the major and minor diameters from the B-rep.
//! It returns measurements only; it matches no table and changes nothing.
//!
//! Provenance: the ISO 68-1 basic thread profile (crest and root flats,
//! 60 degree flanks), the definition of a circular helix (s = s0 + k theta,
//! lead = 2 pi |k|) and ordinary least-squares line fitting, as any
//! machine-tool handbook and numerical-methods text gives them. No output
//! of another product was inspected. The windows are the named constants
//! below; docs/decisions/6374-thread-detector.md records them.

mod candidates;
mod chains;
mod ends;
mod profile;
mod validate;
pub(crate) mod vec3;

use std::collections::HashMap;

use solidcore::kernel::CancelToken;
pub use crate::brep_view::{FaceKind, face_kind, faces_of};
use crate::machining_mesh::MachiningMesh;
use crate::solidcore_step::StepSolid;
use crate::{KernelError, P3};

/// Two axis directions are one line when they agree within 0.01 degrees.
pub const AXIS_ANGLE_DEG: f64 = 0.01;
/// Two axis lines are one line when they lie within this distance (mm).
pub const AXIS_OFFSET_MM: f64 = 0.005;
/// A narrow cone (half angle under this) can be a tapered crest or root.
pub const TAPER_HALF_ANGLE_DEG: f64 = 5.0;
/// Radii closer than this (mm) belong to one crest or root cluster.
pub const CLUSTER_GAP_MM: f64 = 0.05;
/// The faces of one cluster must agree within this (mm), or it is a taper.
pub const CLUSTER_SPREAD_MM: f64 = 0.01;
/// Flank and chain vertices must lie on the crest-root band within this (mm).
pub const RADIUS_TOL_MM: f64 = 0.02;
/// The largest residual of one chain's helix line (mm).
pub const FIT_RESIDUAL_MM: f64 = 0.01;
/// The leads of all chains must agree within this (mm).
pub const LEAD_AGREE_MM: f64 = 0.005;
/// Two chain phases closer than this (mm, along the axis) are one helix edge.
pub const PHASE_TOL_MM: f64 = 0.01;
/// A chain must turn at least this far (radians) to give a lead.
pub const MIN_CHAIN_SPAN_RAD: f64 = std::f64::consts::FRAC_PI_2;
/// A thread must cover the full circle over at least this many turns.
pub const MIN_TURNS: f64 = 2.0;
/// The included flank angle of an ISO 68-1 thread and its window (degrees).
pub const FLANK_DEG: f64 = 60.0;
/// The window around [`FLANK_DEG`] (degrees).
pub const FLANK_TOL_DEG: f64 = 2.0;
/// An end plane is square to the axis within this angle (degrees).
pub const END_SQUARE_DEG: f64 = 0.5;
/// A coaxial bore or cone below the crest by more than this (mm) closes the
/// hole under the thread.
pub const END_BELOW_CREST_MM: f64 = 0.05;
/// The default face budget of the helix fit.
pub const DEFAULT_MAX_FIT_FACES: usize = 4096;

/// The detector's own view of a solid: its faces and its closed mesh, with
/// the record face of each triangle.
#[derive(Debug, Clone, Copy)]
pub struct ThreadInput<'a> {
    pub faces: &'a [FaceKind],
    pub positions: &'a [P3],
    pub triangles: &'a [[u32; 3]],
    pub tri_face: &'a [u32],
}

/// The limits of one detection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectLimits {
    /// The most faces (crest, root and flank) that enter the helix fit.
    pub max_fit_faces: usize,
}

impl Default for DetectLimits {
    fn default() -> Self {
        DetectLimits { max_fit_faces: DEFAULT_MAX_FIT_FACES }
    }
}

/// The result of one detection. `NotChecked` never means "no threads".
#[derive(Debug, Clone, PartialEq)]
pub enum Detection {
    /// Every candidate was measured; the list can be empty.
    Complete(Vec<ThreadFind>),
    /// Detection could not run to its end.
    NotChecked(NotChecked),
}

/// Why a detection did not run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotChecked {
    /// Some mesh sides are not used by exactly two triangles.
    OpenMesh { open_sides: usize },
    /// More faces would enter the helix fit than the budget allows.
    OverBudget { faces: usize, budget: usize },
    /// The cancel token fired.
    Cancelled,
}

/// The hand of a helix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Right,
    Left,
}

/// The helix that the boundary chains of one thread gave.
#[derive(Debug, Clone, PartialEq)]
pub struct HelixFit {
    pub lead_mm: f64,
    pub pitch_mm: f64,
    pub starts: u32,
    pub hand: Hand,
    /// The included flank angle, from the axial flank widths and the depth.
    pub flank_deg: f64,
    pub root_width_mm: f64,
    pub crest_width_mm: f64,
    /// The full turns of the shortest fitted chain.
    pub turns: f64,
    pub max_residual_mm: f64,
    /// The chains that were fitted.
    pub chains: u32,
}

/// A thing that keeps a find from being a clean straight ISO thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadCause {
    /// A cone crest or root, or a radius that changes along the axis.
    Tapered,
    /// The included flank angle is outside 60 +/- 2 degrees.
    FlankAngle,
    /// More than one start.
    MultiStart,
    /// Under two full turns.
    Partial,
    /// The chains disagree in lead or hand, or a chain is not one helix.
    PitchNotConstant,
    /// A helix edge is interrupted: another feature cuts the thread.
    NotFullCircle,
    /// A thread end is not a flat face, a coaxial cone or a coaxial bore.
    EndNotBuildable,
    /// The boundary chains do not form a crest-flank-root-flank profile.
    ProfileUnread,
}

/// What closes one end of a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EndKind {
    /// A flat face square to the axis, open over the bore.
    Open,
    /// A coaxial cone that opens outward (a chamfer or a countersink).
    Chamfer,
    /// A coaxial bore that goes on past the thread.
    Bore,
    /// A flat ring that steps down to a narrower coaxial bore.
    StepToBore,
    /// A coaxial cone that closes inward (a drill point).
    DrillPoint,
    /// A flat face square to the axis that covers the axis (a floor).
    Floor,
    /// Any other face: a sloped plane, a free surface, a foreign feature.
    General,
    /// No face was found at this end.
    Missing,
}

/// One modeled internal thread, as measured.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreadFind {
    /// The point of the axis line nearest the model origin.
    pub axis_origin: P3,
    /// The unit axis; its largest component is positive.
    pub axis_dir: P3,
    /// 2 x the root radius, from the B-rep (the larger end of a taper).
    pub major_mm: f64,
    /// 2 x the crest radius, from the B-rep (the smaller end of a taper).
    pub minor_mm: f64,
    /// The extent along `axis_dir`, measured from `axis_origin`.
    pub bottom: f64,
    pub top: f64,
    /// The ends at `bottom` and at `top`.
    pub ends: [EndKind; 2],
    /// Both ends open (flat or chamfer) and no floor under the thread.
    pub through: bool,
    /// `None` when no chain could be fitted.
    pub helix: Option<HelixFit>,
    /// Sorted, without repeats; empty for a clean straight thread.
    pub causes: Vec<ThreadCause>,
    /// The record faces of the thread (crest, root, flanks), sorted.
    pub thread_faces: Vec<u32>,
    /// The record faces next to the thread, sorted.
    pub end_faces: Vec<u32>,
}

/// Detect the modeled threads of one solid and its machining mesh.
pub fn detect_step(
    solid: &StepSolid,
    mesh: &MachiningMesh,
    limits: DetectLimits,
    stop: &CancelToken,
) -> Result<Detection, KernelError> {
    let faces = faces_of(&solid.record);
    let input = ThreadInput {
        faces: &faces,
        positions: &mesh.positions,
        triangles: &mesh.triangles,
        tri_face: &mesh.tri_face,
    };
    detect(&input, limits, stop)
}

/// Detect the modeled threads of one closed mesh. Malformed input is an
/// `InvalidInput` error; an open mesh, the budget and the cancel token give
/// `NotChecked`.
pub fn detect(
    input: &ThreadInput<'_>,
    limits: DetectLimits,
    stop: &CancelToken,
) -> Result<Detection, KernelError> {
    validate::validate(input)?;
    if stop.is_cancelled() {
        return Ok(Detection::NotChecked(NotChecked::Cancelled));
    }
    let mesh = MeshIndex::new(input);
    if mesh.open_sides > 0 {
        let open_sides = mesh.open_sides;
        return Ok(Detection::NotChecked(NotChecked::OpenMesh { open_sides }));
    }
    let groups = candidates::find(input, &mesh);
    let faces: usize = groups.iter().map(|g| g.fit_faces()).sum();
    if faces > limits.max_fit_faces {
        let budget = limits.max_fit_faces;
        return Ok(Detection::NotChecked(NotChecked::OverBudget { faces, budget }));
    }
    let mut finds = Vec::with_capacity(groups.len());
    for group in &groups {
        if stop.is_cancelled() {
            return Ok(Detection::NotChecked(NotChecked::Cancelled));
        }
        finds.push(profile::measure(input, &mesh, group));
    }
    finds.sort_by(|a, b| {
        let ka = [a.axis_origin[0], a.axis_origin[1], a.axis_origin[2], a.bottom];
        let kb = [b.axis_origin[0], b.axis_origin[1], b.axis_origin[2], b.bottom];
        ka.iter().zip(kb.iter()).map(|(x, y)| x.total_cmp(y)).find(|o| o.is_ne()).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(Detection::Complete(finds))
}

/// The sides of the mesh with their two triangles, and the triangles of
/// each face.
pub(crate) struct MeshIndex {
    /// Each side `(lo, hi)` with its first two triangles.
    pub sides: HashMap<(u32, u32), [u32; 2]>,
    pub face_tris: Vec<Vec<u32>>,
    pub open_sides: usize,
}

impl MeshIndex {
    fn new(input: &ThreadInput<'_>) -> Self {
        let mut uses: HashMap<(u32, u32), (u32, [u32; 2])> = HashMap::new();
        let mut face_tris = vec![Vec::new(); input.faces.len()];
        for (t, tri) in input.triangles.iter().enumerate() {
            let t = t as u32;
            if let Some(list) = input.tri_face.get(t as usize).and_then(|&f| face_tris.get_mut(f as usize)) {
                list.push(t);
            }
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                let e = uses.entry((a.min(b), a.max(b))).or_insert((0, [t, t]));
                if e.0 < 2 {
                    e.1[e.0 as usize] = t;
                }
                e.0 += 1;
            }
        }
        let open_sides = uses.values().filter(|u| u.0 != 2).count();
        let sides = uses.into_iter().map(|(k, (_, t))| (k, t)).collect();
        MeshIndex { sides, face_tris, open_sides }
    }

    /// The face of triangle `t` (validated input: always in range).
    pub fn face_of(input: &ThreadInput<'_>, t: u32) -> u32 {
        input.tri_face.get(t as usize).copied().unwrap_or(u32::MAX)
    }
}
