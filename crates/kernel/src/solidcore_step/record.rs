//! Build and validate imported solids with the public solidcore-convert and solidcore B-rep APIs.

use solidcore::mass::integrator::properties::brep_area;
use solidcore::topology::Brep;
use solidcore::topology::brep::validation::{CheckLevel, check_brep};
use solidcore_convert::brep::{to_kernel, to_kernel_body};
use solidcore_record::brep::Brep as Record;

use super::StepSolid;
use crate::solidcore_impl::{SolidcoreKernel, VOLUME_ACCURACY, checked, failed};
use crate::solidcore_import::{EdgeEndpoint, HEAL_GAP_LIMIT, vertex_gaps_with_edge};
use crate::step_vertex_gap::VertexGapLimit;
use crate::{Kernel, Measure};

/// The note that solidcore-step gives a solid that it turned outward
/// (its `assembly.rs`, at the commit pinned in Cargo.toml).
const READER_TURNED_OUTWARD: &str = "solid turned outward: its shells faced inward";

type Refusal = (&'static str, String);

pub(crate) enum RecordSource {
    Step(u64),
    Solidcraft,
}

struct Candidate {
    brep: Brep,
    gap: f64,
    worst_edge: Option<EdgeEndpoint>,
}

/// Both candidate bodies must pass the same checks. The converter leaves the
/// face-shell cache behind the face-use links; refresh it before checking (#916).
fn check_topology(k: &SolidcoreKernel, mut brep: Brep) -> Result<Candidate, Refusal> {
    brep.refresh_cached_topology();
    let brep = checked("read_step", brep).map_err(|e| ("check", e.to_string()))?;
    // The healer can enlarge vertex tolerances without moving a vertex.
    // Keep measuring the physical gap (RECOMMENDED.md, #27, stage 3, point 3).
    let (gaps, worst_edge) =
        vertex_gaps_with_edge(k, &brep).map_err(|e| ("check", e.to_string()))?;
    if gaps.unjudged_edges > 0 {
        return Err((
            "check",
            format!(
                "{} edge(s) without a 3D curve: gaps cannot be judged",
                gaps.unjudged_edges
            ),
        ));
    }
    Ok(Candidate {
        brep,
        gap: gaps.gap,
        worst_edge,
    })
}

/// Integrate only the selected solid, after its endpoint and validity checks.
fn measure_body(k: &mut SolidcoreKernel, brep: &mut Brep) -> Result<(Measure, f64), Refusal> {
    let measure = k.measure(brep).map_err(|e| ("measure", e.to_string()))?;
    let area = brep_area(&k.k, brep, VOLUME_ACCURACY)
        .map_err(|e| ("measure", failed("read_step", &e).to_string()))?;
    if !(area.is_finite() && area > 0.0) {
        return Err(("measure", format!("not a positive finite area {area}")));
    }
    Ok((measure, area))
}

/// The original topology of a STEP record, built without the converter's
/// healer, with the place of its worst vertex gap for a refusal.
struct Source {
    candidate: Candidate,
    location: String,
}

/// Build the original topology of `record`. Skipping the converter's healer
/// here only constructs the candidate; its full kernel validity report gates
/// its use ([`judge_source`], #3252).
fn build_source(k: &mut SolidcoreKernel, record: &Record) -> Result<Source, Refusal> {
    k.k.check_cancelled("STEP source recovery")
        .map_err(|e| ("check", e.to_string()))?;
    // The STEP reader exports no source entity IDs for edges. The converter
    // explicitly maps each input-record edge index to the unhealed edge ID.
    let (brep, order) = to_kernel(&mut k.k, record, true).map_err(|e| ("build", e.to_string()))?;
    let candidate = check_topology(k, brep)?;
    let location = candidate
        .worst_edge
        .as_ref()
        .and_then(|worst| {
            let index = order.edges.iter().position(|&e| e == worst.edge)?;
            let vertex = worst.vertex;
            Some(format!(
                "Input-record edge index {index} (zero-based), vertex ({:.6}, {:.6}, {:.6}) mm.",
                vertex.x, vertex.y, vertex.z
            ))
        })
        .unwrap_or_else(|| "Could not identify the input-record edge.".to_string());
    Ok(Source {
        candidate,
        location,
    })
}

/// Judge the original topology in place of a healed body that removed edges
/// and was not kept: over the limit (#3252), or with a wider gap than the
/// source (#3252, a heal never widens the gap). The source must meet the
/// limit and the full validity check, or the solid is refused by name with
/// the readings before and after healing. `why` says why the heal was not
/// kept; it leads each refusal.
fn judge_source(
    k: &mut SolidcoreKernel,
    source: Source,
    healed_edges: usize,
    healed_gap: f64,
    limit: VertexGapLimit,
    why: &str,
) -> Result<(Candidate, String), Refusal> {
    let Source {
        candidate: mut source,
        location,
    } = source;
    let source_edges = source.brep.edge_list().len();
    if source.gap > limit.limit_mm {
        return Err((
            "check",
            format!(
                "{why}The source endpoint gap is {} mm, above the {} mm limit. {location} \
                 Before healing: {source_edges} edges; after healing: {healed_edges} edges, maximum gap {} mm. \
                 The limit: {}.",
                over_limit_gap_mm(source.gap, limit.limit_mm),
                limit.limit_text(),
                over_limit_gap_mm(healed_gap, limit.limit_mm),
                limit.source()
            ),
        ));
    }
    let comparison = format!(
        "before healing: {source_edges} edges, maximum vertex-to-endpoint gap {:.3e} mm; \
         after healing: {healed_edges} edges, maximum gap {healed_gap:.3e} mm",
        source.gap
    );
    k.k.check_cancelled("STEP source validation")
        .map_err(|e| ("check", e.to_string()))?;
    let validity = check_brep(&mut k.k, &mut source.brep, CheckLevel::Level2).map_err(|e| {
        (
            "check",
            format!("{why}{comparison}; source validation failed: {e}"),
        )
    })?;
    if let Some(reason) = validity.lines().first() {
        return Err((
            "check",
            format!("{why}{comparison}; source validation failed: {reason}"),
        ));
    }
    Ok((source, comparison))
}

/// The least widening of the maximum vertex gap (mm) that counts as the
/// heal widening it: a nanometre, under any reading of a part and over the
/// rounding of two measurements of the same vertex.
const HEAL_WIDENING_MM: f64 = 1e-6;

/// Keep a small excess visible even when six decimal places would hide it.
fn over_limit_gap_mm(gap: f64, limit: f64) -> String {
    let rounded = format!("{gap:.6}");
    if rounded == format!("{limit:.6}") {
        gap.to_string()
    } else {
        rounded
    }
}

/// A reader record in mm, measured and checked before the mesher gets it.
pub(crate) fn build_record(
    k: &mut SolidcoreKernel,
    source: RecordSource,
    name: String,
    record: Record,
    mut notes: Vec<String>,
    limit: VertexGapLimit,
) -> Result<StepSolid, Refusal> {
    // A file is untrusted. Run the converter's ordinary healing pass first.
    let brep = to_kernel_body(&mut k.k, &record, false).map_err(|e| ("build", e.to_string()))?;
    let mut body = check_topology(k, brep)?;
    let mut recovered = None;
    let healed_away = matches!(source, RecordSource::Step(_))
        && body.brep.edge_list().len() < record.edges.len();
    if body.gap > limit.limit_mm {
        if !healed_away {
            let location = match (&source, body.worst_edge) {
                (RecordSource::Step(_), Some(worst)) => {
                    let vertex = worst.vertex;
                    format!(
                        ". Worst-edge vertex ({:.6}, {:.6}, {:.6}) mm.",
                        vertex.x, vertex.y, vertex.z
                    )
                }
                _ => String::new(),
            };
            return Err((
                "check",
                format!(
                    "a vertex sits {:.3e} mm off its edges ({}){location}",
                    body.gap,
                    limit.describe()
                ),
            ));
        }
        // Healing removed edges and left a gap over the limit: the file's
        // own edges are judged instead (#3252).
        let (healed_edges, healed_gap) = (body.brep.edge_list().len(), body.gap);
        // The rejected body can be large. Keep only its measurements.
        drop(body);
        let source = build_source(k, &record).map_err(|(stage, why)| {
            (
                stage,
                format!(
                    "after healing: {healed_edges} edges, maximum gap {healed_gap:.3e} mm ({}); \
                     could not check the source topology: {why}",
                    limit.describe()
                ),
            )
        })?;
        let (original, comparison) = judge_source(k, source, healed_edges, healed_gap, limit, "")?;
        body = original;
        recovered = Some(comparison);
    } else if healed_away {
        // #3252: a heal that removed edges must not widen the largest
        // vertex gap. Compare with the file's own edges; when the heal
        // widened it, the heal is not kept and the source is judged as above.
        let (healed_edges, healed_gap) = (body.brep.edge_list().len(), body.gap);
        match build_source(k, &record) {
            Ok(source) if healed_gap > source.candidate.gap + HEAL_WIDENING_MM => {
                let why = format!(
                    "The healing removed {} edge(s) and widened the maximum vertex gap from {:.3e} mm to {healed_gap:.3e} mm, so the original STEP edges were judged: ",
                    record.edges.len().saturating_sub(healed_edges),
                    source.candidate.gap
                );
                drop(body);
                let (original, comparison) =
                    judge_source(k, source, healed_edges, healed_gap, limit, &why)?;
                body = original;
                recovered = Some(comparison);
            }
            // The heal kept or narrowed the gap: keep the healed body.
            Ok(_) => {}
            Err((_, why)) => {
                // The healed body is inside the limit and passed its checks;
                // only the comparison is missing. Say so, never silently.
                k.k.check_cancelled("STEP source recovery")
                    .map_err(|e| ("check", e.to_string()))?;
                notes.push(format!(
                    "Kept the healed edges ({healed_edges} of {}, maximum vertex gap {healed_gap:.3e} mm, {}); \
                     the original STEP edges could not be built to compare: {why}.",
                    record.edges.len(),
                    limit.describe()
                ));
            }
        }
    }
    k.k.check_cancelled("import solid measurement")
        .map_err(|e| ("measure", e.to_string()))?;
    let (measure, area) =
        measure_body(k, &mut body.brep).map_err(|(stage, why)| match &recovered {
            Some(comparison) => (
                stage,
                format!("{comparison}; source measurement failed: {why}"),
            ),
            None => (stage, why),
        })?;
    if let Some(comparison) = recovered {
        notes.push(format!("Kept the original STEP edges. {comparison}."));
    }
    // #6304: the reader turns an inside-out solid outward and notes it.
    // The machining mesh says the turn, so the note is taken out here.
    let before = notes.len();
    notes.retain(|n| n != READER_TURNED_OUTWARD);
    let turned_outward = notes.len() < before;
    // Never a silent widening (#3252): a gap kept over the default limit is
    // noted with the limit that let it pass.
    if body.gap > HEAL_GAP_LIMIT {
        notes.push(format!(
            "a vertex sits {:.3e} mm off its edges, over the {} mm default and within this file's {}",
            body.gap,
            VertexGapLimit::default().limit_text(),
            limit.describe()
        ));
    }
    Ok(StepSolid {
        item: match source {
            RecordSource::Step(item) => item,
            RecordSource::Solidcraft => 0,
        },
        name,
        brep: body.brep,
        record,
        measure,
        area,
        vertex_gap: body.gap,
        notes,
        turned_outward,
        // Measured by the STEP import only (#6594): empty is not measured.
        edge_gaps: Vec::new(),
    })
}
