//! Agie Wire EDM (AgieVision) job dispatch and posting preflight. Provenance: CAMCraft's
//! verified Wire Contour workflow and the local Agie controller job contract.

use std::collections::BTreeMap;
use std::path::Path;

use flecs_ecs::prelude::World;

use super::{Posted, mounts};
use crate::post::{cnc, options::OptionValue};
use crate::schema::{PostOptions, PostRef};
use crate::model;

#[path = "posting_agie_group.rs"]
mod group;
#[path = "posting_agie_separation.rs"]
mod separation;

pub use separation::{SeparationGap, SeparationInputs, separation_gap, separation_gap_of, separation_inputs};

pub(crate) use camcraft_post::agie::{AgieJob, AgieSide, MAX_PUNCH_WORKS, Quality};
pub use camcraft_post::agie::valid_name;

/// The registry name of the Agie Wire EDM post, the one place it is spelled (#3537, #4000).
/// Its old names are hidden aliases in [`super::aliases`].
pub const POST: &str = "Agie Wire EDM (AgieVision)";
const MODEL: &str = "AGIECUT CLASSIC 2S";
pub(crate) const PREVIEW_GAP: f64 = 0.005;

/// The work quality that a Wire Contour machine condition requests (#2966).
/// `AGIE_QN2` requests CCB030 (Ra 0.30 µm) for every qualified job.
/// `AGIE_BERCO_RA035` requests CCB035 (Ra 0.35 µm) for one 20 mm polygon punch.
/// `AGIE_COBRA_RA030` and `AGIE_COBRA_RA070` request CCD030 and CCD070 (Ra 0.30
/// and 0.70 µm) with Cobra Cut D 0.25 wire for one 40 mm polygon punch (#2986).
pub(crate) fn quality_of(condition: &str) -> Option<Quality> {
    match condition {
        "AGIE_QN2" => Some(Quality::Ccb030),
        "AGIE_BERCO_RA035" => Some(Quality::Ccb035),
        "AGIE_COBRA_RA030" => Some(Quality::Ccd030),
        "AGIE_COBRA_RA070" => Some(Quality::Ccd070),
        _ => None,
    }
}

/// The machine condition that requests `quality`: the inverse of [`quality_of`].
fn condition_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Ccb030 => "AGIE_QN2",
        Quality::Ccb035 => "AGIE_BERCO_RA035",
        Quality::Ccd030 => "AGIE_COBRA_RA030",
        Quality::Ccd070 => "AGIE_COBRA_RA070",
    }
}

pub fn is_native(post: &PostRef) -> bool {
    matches!(post, PostRef::Named(name) if super::aliases::current_name(name) == POST)
}

pub(super) fn post(
    world: &World,
    dest: &Path,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, String> {
    let mount = mounts::single(world, false)?;
    let Some(machine) = mount.machine.1.as_ref() else {
        return Err(format!("The Agie Wire EDM job requires the {MODEL} machine profile"));
    };
    if machine.model != MODEL
        || crate::machine::kind(Some(machine)) != crate::machine::Kind::WireEdm
    {
        return Err(format!("The Agie Wire EDM job requires the {MODEL} machine profile"));
    }
    if let Some(axis) = machine.axes.iter().find(|axis| {
        axis.travel.is_some()
            && (axis.name.eq_ignore_ascii_case("X") || axis.name.eq_ignore_ascii_case("Y"))
    }) {
        return Err(format!(
            "The Agie Wire EDM post cannot verify the declared {} travel against the control's resident rough and trim offsets at the installed work datum",
            axis.name
        ));
    }
    let name = dest.file_name().and_then(|x| x.to_str()).filter(|s| valid_name(s))
        .ok_or("Choose a new Agie Wire EDM job directory named with 1 to 8 uppercase letters or digits, starting with a letter")?;
    let ops = super::program_ops(world)?;
    if !(1..=MAX_PUNCH_WORKS).contains(&ops.len()) {
        return Err(format!("An Agie Wire EDM job requires one active Wire Contour operation, 2 to {MAX_PUNCH_WORKS} for a group of captured punches, or two for the openings of one die plate"));
    }
    let operations = ops
        .iter()
        .map(|(name, entity)| {
            model::operation_of(world, entity)
                .map(|op| (name.as_str(), op))
                .ok_or("The Wire Contour operation is unavailable")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (_, op) = operations
        .first()
        .ok_or("An Agie Wire EDM job requires an active Wire Contour operation")?;
    let setup = op.setup.as_deref();
    if operations
        .iter()
        .any(|(_, other)| other.setup != op.setup || other.tool != op.tool)
    {
        return Err("The works of a group must use the same setup and wire tool".into());
    }
    if crate::setup_post_options::of(world, setup) != PostOptions::default() {
        return Err("Agie Wire EDM jobs require default post options and One program output".into());
    }
    if crate::units::of(world) != crate::units::Unit::Millimeters {
        return Err("Agie Wire EDM jobs require a millimetre document".into());
    }
    let info = super::program_info(world);
    if info.number.is_some() || info.comment.is_some() {
        return Err(
            "The Agie Wire EDM job uses the job directory name; clear the NC program number and comment".into(),
        );
    }

    // Use the ordinary post's current operation order, freshness, warning
    // records, setup laws and verification. The wire centres in the stream
    // are only verification evidence; the writer receives the nominal ring.
    for (op_name, records) in super::op_streams_by(world, false)? {
        for record in records {
            if let cnc::Record::Warn { text } = record {
                return Err(format!("Agie Wire EDM post blocked - {op_name}: {text}"));
            }
        }
    }
    let report = super::verification_report(world);
    if !report.problems.is_empty() {
        return Err(format!(
            "Agie Wire EDM post blocked - {}",
            report.problems.join("; ")
        ));
    }
    // One selected DXF circle, racetrack (#2022) or convex tangent loop (#2983)
    // punch, or one die opening of lines and arcs (#3178), posts native arcs. A group reads modeled punches or the openings of one
    // modeled die plate.
    let round = match operations.as_slice() {
        [(op_name, op)] if crate::operation::wire_sketch::selected(&op.src, &op.params) => {
            Some(crate::operation::agie_sketch_job(world, op, op_name)?)
        }
        _ => None,
    };
    let jobs = if round.is_some() { Vec::new() } else { group::jobs(world, &operations)? };
    // The control checked CCB035 on one 20 mm polygon punch only (#2966), and
    // CCD030 and CCD070 on one 40 mm polygon punch only (#2986).
    let qualities = operations
        .iter()
        .map(|(_, op)| crate::operation::agie_quality(world, op))
        .collect::<Result<Vec<_>, _>>()?;
    // The piece registers one quality for all its works (#2984). Name a mixed
    // group in either work order before the single-punch limit of CCB035.
    let mut conditions: Vec<_> = qualities.iter().map(|q| condition_name(*q)).collect();
    conditions.sort_unstable();
    conditions.dedup();
    if conditions.len() > 1 {
        return Err(format!(
            "The works of a group must use the same wire condition. This group mixes {}",
            conditions.join(" and ")
        ));
    }
    let quality = match qualities.as_slice() {
        [quality] if round.is_none() => *quality,
        _ if qualities.iter().all(|q| *q == Quality::Ccb030) => Quality::Ccb030,
        [quality, ..] => {
            let height = if *quality == Quality::Ccb035 { 20 } else { 40 };
            return Err(format!(
                "{} is qualified for one closed polygon punch on a {height} mm plate only. Select AGIE_QN2 for a punch group or a DXF arc punch",
                condition_name(*quality)
            ));
        }
        [] => return Err("An Agie Wire EDM job requires an active Wire Contour operation".into()),
    };
    let options = super::program_options_for_script(
        world,
        super::builtin_post_text(POST)?,
        Some(&PostRef::Named(POST.into())),
        setup,
        extra,
    )?;
    let separation = options
        .get("separationLengthMm")
        .and_then(|v| v.as_f64())
        .ok_or("The Agie Wire EDM post must declare its separation cut length in millimetres")?;
    let (bundle, works) = match &round {
        Some((job, crate::operation::AgieSketch::Punch(shape))) => {
            (camcraft_post::agie::export_round_with_review(job, shape, dest, name, separation)?, 1)
        }
        Some((job, crate::operation::AgieSketch::Die(walls))) => {
            (camcraft_post::agie::export_opening_with_review(job, walls, dest, name, separation)?, 1)
        }
        None => match (quality, jobs.as_slice()) {
            (Quality::Ccb035 | Quality::Ccd030 | Quality::Ccd070, [job]) => (
                camcraft_post::agie::export_punch_with_review(
                    job, quality, dest, name, separation,
                )?,
                1,
            ),
            _ => (
                camcraft_post::agie::export_group_with_review(&jobs, dest, name, separation)?,
                jobs.len(),
            ),
        },
    };
    Ok(Posted {
        bundle_files: bundle.files,
        readback_source: Err("a native multi-file post has no program text to read back".into()),
        controller_review: Some(bundle.controller_review),
        ops: works,
        lines: 0,
        program: String::new(),
        line_pos: Vec::new(),
        blocks: Vec::new(),
        not_judged: report.not_judged,
        warnings: Vec::new(),
    })
}
