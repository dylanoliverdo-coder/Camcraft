//! A plug thread from a detector find (#6374 S5): the measurements of the
//! S2 detector become a `PlugThread`; each end or cause that this first plug
//! cannot build is refused by name, never approximated. Provenance: our own
//! design notes (plan 6.5 class B, 6.6 first version).

use camcraft_kernel::thread_detect::{EndKind, ThreadCause, ThreadFind};

use super::{PlugCause, PlugError, PlugThread};
use crate::geometry::Point3;

/// The cause that keeps `end` from this plug, if any.
fn end_cause(end: EndKind) -> Option<PlugCause> {
    match end {
        EndKind::Open => None,
        EndKind::Chamfer => Some(PlugCause::ConeEntry),
        EndKind::Bore | EndKind::StepToBore | EndKind::DrillPoint | EndKind::Floor => Some(PlugCause::BlindEnd),
        EndKind::General | EndKind::Missing => Some(PlugCause::EndNotBuildable),
    }
}

/// The plug refusal of a find cause.
fn cause_of(c: ThreadCause) -> PlugCause {
    match c {
        ThreadCause::NotFullCircle => PlugCause::CutByFeature,
        ThreadCause::EndNotBuildable => PlugCause::EndNotBuildable,
        ThreadCause::ProfileUnread => PlugCause::ProfileUnread,
        ThreadCause::Tapered => PlugCause::NotVerified("tapered thread"),
        ThreadCause::FlankAngle => PlugCause::NotVerified("not a 60 degree thread"),
        ThreadCause::MultiStart => PlugCause::NotVerified("multi-start thread"),
        ThreadCause::Partial => PlugCause::NotVerified("partial thread"),
        ThreadCause::PitchNotConstant => PlugCause::NotVerified("pitch is not constant"),
    }
}

/// Build the plug thread `id` of `find` with the bore radius `bore_radius`.
/// `thread_facets` and `end_facets` are the facets of the find's thread and
/// end record faces (the caller maps record faces to facets). The ends come
/// first, then the causes, so a blind or chamfered thread names its end.
pub fn from_find(id: u32, find: &ThreadFind, bore_radius: f64, thread_facets: Vec<usize>, end_facets: Vec<usize>) -> Result<PlugThread, PlugError> {
    for end in find.ends {
        if let Some(c) = end_cause(end) {
            return Err(PlugError::of(id, c));
        }
    }
    if !find.through {
        return Err(PlugError::of(id, PlugCause::BlindEnd));
    }
    if let Some(&c) = find.causes.first() {
        return Err(PlugError::of(id, cause_of(c)));
    }
    let helix = find.helix.as_ref().ok_or(PlugError::of(id, PlugCause::ProfileUnread))?;
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Ok(PlugThread {
        id,
        axis_origin: p(find.axis_origin),
        axis_dir: p(find.axis_dir),
        bottom: find.bottom,
        top: find.top,
        crest_radius: find.minor_mm / 2.0,
        root_radius: find.major_mm / 2.0,
        pitch: helix.pitch_mm,
        root_width: helix.root_width_mm,
        crest_width: helix.crest_width_mm,
        bore_radius,
        thread_facets,
        end_facets,
    })
}
