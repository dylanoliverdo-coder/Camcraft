//! A setup's trunnion mount (#3592): the document side of
//! `camcraft_post::post::trunnion_mount`. An AC trunnion is bolted to the
//! table at a different place from job to job, so the setup states where
//! its `A` pivot stands (`SetupDef::trunnion_pivot`, machine mm) and the
//! point its work offset is set on (`SetupDef::work_datum`).
//!
//! The laws:
//! - **Stated or untouched.** A setup that states neither posts the
//!   stream it always did: no PARAM, the machine file's pivot.
//! - **One resolver.** [`effective`] gives the mount the post stream
//!   carries ([`insert`]); the machine checker (#1969) reads the same
//!   function, so the two never disagree.
//! - **Refused by name:** a stated mount with no machine mounted, on a
//!   machine that is no AC trunnion, or with no finite pivot anywhere.
//! - **The part offset is zero** until a setup can state it (#1970): the
//!   part WCS origin is read on the `C` platter centre, as the post
//!   always read it.
//!
//! Provenance: our own design (the `rotary_stack` shape, #821) over the
//! public XYZAC trunnion chain; no vendor material consulted.

use flecs_ecs::prelude::World;

use crate::post::cnc::Record;
use crate::post::trunnion_mount;
pub use crate::post::trunnion_mount::{MAX_COORD_MM, Mount, WorkDatum};
use crate::setup;

/// The part WCS origin from the `C` centre, mm: not stated by a setup
/// yet (#1970).
const WCS_OFFSET: [f64; 3] = [0.0; 3];

/// The setup's own stated pivot and work datum (`None`: not stated).
#[must_use]
pub fn stated(world: &World, declared: Option<&str>) -> (Option<[f64; 3]>, Option<WorkDatum>) {
    setup::effective(world, declared)
        .and_then(|name| setup::def_of(world, &name))
        .map_or((None, None), |d| (d.trunnion_pivot, d.work_datum))
}

/// Why a stated pivot or datum is no mount, or `None`.
#[must_use]
pub fn invalid(pivot: Option<[f64; 3]>, datum: Option<WorkDatum>) -> Option<String> {
    if let Some(why) = pivot.and_then(|p| trunnion_mount::invalid("trunnion A pivot", p)) {
        return Some(why);
    }
    match datum {
        Some(WorkDatum::Machine(v)) => trunnion_mount::invalid("stated work datum", v),
        _ => None,
    }
}

/// The mount the setup posts with; `None` when it states none.
///
/// # Errors
/// By name: no machine mounted, a machine that is no AC trunnion, or no
/// finite pivot in the setup or the machine file.
pub fn effective(world: &World, declared: Option<&str>) -> Result<Option<Mount>, String> {
    let (pivot, datum) = stated(world, declared);
    if pivot.is_none() && datum.is_none() {
        return Ok(None);
    }
    let name = setup::effective(world, declared).unwrap_or_default();
    let Some(machine) = crate::machine::of_setup(world, declared).1 else {
        return Err(format!(
            "setup '{name}' states a trunnion pivot or work datum, but no machine is mounted - mount its AC trunnion machine, or clear them"
        ));
    };
    trunnion_mount::mount_of(&machine, pivot, datum.unwrap_or(WorkDatum::CPlatter), WCS_OFFSET)
        .map(Some)
        .map_err(|why| format!("setup '{name}': {why}"))
}

/// The posted zero's shift from the part WCS at A = C = 0, mm.
/// An unstated mount keeps the post's original zero. Compare this resolved
/// shift, rather than datum modes, when setups share one work-offset register.
///
/// # Errors
/// As [`effective`].
pub(crate) fn datum_shift(world: &World, declared: Option<&str>) -> Result<[f64; 3], String> {
    let Some(mount) = effective(world, declared)? else {
        return Ok([0.0; 3]);
    };
    let machine = crate::machine::of_setup(world, declared)
        .1
        .ok_or_else(|| "the trunnion work datum needs a mounted machine".to_owned())?;
    let platter = trunnion_mount::mount_of(
        &machine,
        Some(mount.a_pivot),
        WorkDatum::CPlatter,
        mount.wcs_offset,
    )?;
    Ok(std::array::from_fn(|i| {
        platter.work_datum[i] + mount.wcs_offset[i] - mount.work_datum[i]
    }))
}

/// Write the setup's mount PARAMs ahead of the section in `records`. A
/// setup that states none leaves the stream as it is.
///
/// # Errors
/// As [`effective`].
pub fn insert(world: &World, declared: Option<&str>, records: &mut Vec<Record>) -> Result<(), String> {
    if let Some(mount) = effective(world, declared)? {
        trunnion_mount::insert(records, &mount);
    }
    Ok(())
}
