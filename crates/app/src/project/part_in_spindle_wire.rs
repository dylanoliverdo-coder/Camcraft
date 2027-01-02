//! Validate saved spindle work before loading any entities (#3406).
//! Provenance: our own project grammar and command validation rules.

use super::*;
use crate::cut_recipe::{FLOOR_STOCK_VERSION, PARAMS_STEP_VERSION};

/// A `ParamsDto` key whose presence steps the project file version and the
/// cut recipe library version (#10006).
pub(crate) struct ParamsStep {
    /// The name of the key, as a failing test names the row.
    #[cfg_attr(not(test), allow(dead_code))]
    pub key: &'static str,
    pub project_version: u32,
    /// The cut recipe library version of a recipe with the key.
    pub recipe_version: u64,
    pub check: fn(&ParamsDto) -> bool,
}

fn has_contour_finish(params: &ParamsDto) -> bool {
    matches!(params, ParamsDto::Contour { finish: Some(_), .. })
}

fn has_contour_finish_feed(params: &ParamsDto) -> bool {
    matches!(params, ParamsDto::Contour { finish_feed: Some(_), .. })
}

fn has_retract_feed(params: &ParamsDto) -> bool {
    matches!(
        params,
        ParamsDto::Pocket { links: Some(l), .. }
            if l.approach.as_ref().is_some_and(|a| a.retract_feed.is_some())
    )
}

fn has_edge_follow(params: &ParamsDto) -> bool {
    matches!(params, ParamsDto::Trace { edge: Some(_), .. })
}

fn has_tab_positions(params: &ParamsDto) -> bool {
    matches!(params, ParamsDto::Contour { picks, .. } if !picks.tabs.is_empty())
}

fn has_deep_peck(params: &ParamsDto) -> bool {
    matches!(params, ParamsDto::Drill { deep_peck: Some(_), .. })
}

/// Every `ParamsDto` key that steps the project file version, with the
/// version of a cut recipe library that holds it (#10006). `written_version`
/// and `cut_recipe` both read this table. A version step for an operation
/// parameter goes here only: a step written as its own line in
/// `written_version` leaves the recipe library without it.
pub(crate) const PARAMS_STEPS: &[ParamsStep] = &[
    ParamsStep { key: "finish", project_version: super::file::CONTOUR_FINISH_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_contour_finish },
    ParamsStep { key: "finish_feed", project_version: super::file::CONTOUR_FINISH_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_contour_finish_feed },
    ParamsStep { key: "retract_feed", project_version: RETRACT_FEED_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_retract_feed },
    ParamsStep { key: "predrilled_only", project_version: super::file::PREDRILLED_ONLY_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: asks_predrilled_only },
    ParamsStep { key: "floor_stock", project_version: FLOOR_STOCK_PROJECT_VERSION, recipe_version: FLOOR_STOCK_VERSION, check: ParamsDto::has_nonzero_floor_stock },
    ParamsStep { key: "edge", project_version: super::edge_follow_dto::EDGE_FOLLOW_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_edge_follow },
    ParamsStep { key: "picks.tabs", project_version: super::contour_tab_version::CONTOUR_TAB_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_tab_positions },
    ParamsStep { key: "deep_peck", project_version: super::deep_peck_version::DEEP_PECK_PROJECT_VERSION, recipe_version: PARAMS_STEP_VERSION, check: has_deep_peck },
];

/// Select the version that can represent all records in the document.
pub(super) fn written_version(entities: &[EntityDto]) -> u32 {
    let holds_tip_form = entities
        .iter()
        .filter_map(|entity| entity.tool.as_ref())
        .any(|tool| !tool.tip_form.is_sharp());
    let ordinary = written_project_version(holds_tip_form);
    let holds_part_in_spindle = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.part_in_spindle.is_some());
    let spindle = if holds_part_in_spindle {
        ordinary.max(PART_IN_SPINDLE_PROJECT_VERSION)
    } else {
        ordinary
    };
    // #3592: a setup that states its trunnion pivot or work datum.
    let holds_trunnion_mount = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.trunnion_pivot.is_some() || setup.work_datum.is_some());
    let mounted = if holds_trunnion_mount { spindle.max(TRUNNION_MOUNT_PROJECT_VERSION) } else { spindle };
    // Every `ParamsDto` key step comes from `PARAMS_STEPS`, shared with `cut_recipe` (#10006).
    let mut ver = mounted;
    for op in entities.iter().filter_map(|entity| entity.operation.as_ref()) {
        for step in PARAMS_STEPS {
            if (step.check)(&op.params) {
                ver = ver.max(step.project_version);
            }
        }
        // #4095: a plain cached path whose cycle carries deep_peck also steps.
        if op.cache.as_ref().is_some_and(|c| c.cycles.iter().any(|cy| cy.deep.is_some())) {
            ver = ver.max(super::deep_peck_version::DEEP_PECK_PROJECT_VERSION);
        }
    }
    // #4596: a persistent model group steps above the finish step.
    let holds_model_group = entities.iter().any(|entity| matches!(entity.kind, Some(EntityKind::ModelGroup)));
    let grouped = if holds_model_group { ver.max(super::file::MODEL_GROUP_PROJECT_VERSION) } else { ver };
    // #4670: a non-default coarse_cause steps above v94.
    let holds_coarse_cause = entities.iter().any(|entity| !entity.coarse_cause.is_default());
    let coarse = if holds_coarse_cause { grouped.max(super::file::COARSE_CAUSE_PROJECT_VERSION) } else { grouped };
    // #5985: a shared geometry steps above coarse_cause (v96).
    let geometry = if super::shared_geometry_dto::holds_geometry(entities) {
        coarse.max(super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION)
    } else {
        coarse
    };
    // #5455: a setup that states its WCS origin from its rotary pivot steps
    // above shared geometry (v97).
    let holds_wcs_from_pivot =
        entities.iter().filter_map(|entity| entity.setup.as_ref()).any(|setup| setup.wcs_from_pivot.is_some());
    let pivot =
        if holds_wcs_from_pivot { geometry.max(super::file::WCS_FROM_PIVOT_PROJECT_VERSION) } else { geometry };
    // #5172: a per-operation spindle speed override steps above every other
    // step, the edge-follow step included: a file with it is v101, whatever
    // other keys it holds.
    let holds_op_spindle_rpm =
        entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| op.spindle_rpm.is_some());
    let spindle =
        if holds_op_spindle_rpm { pivot.max(super::op_spindle_version::OP_SPINDLE_RPM_PROJECT_VERSION) } else { pivot };
    // #7127: a tool loaded by hand steps above v101 (v102).
    let holds_manual_load = entities.iter().filter_map(|entity| entity.tool.as_ref()).any(|tool| tool.manual_load);
    let spindle = super::manual_load_version::written(spindle, holds_manual_load);
    // #5447: a cached ramp-law finding steps above every other step (v112).
    // An older reader has no `ramp_too_steep` tag and must refuse the file
    // by its version.
    let holds_ramp_finding = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .filter_map(|op| op.cache.as_ref())
        .any(|cache| cache.warnings.iter().any(|w| matches!(w, Warning::RampTooSteep { .. })));
    let spindle =
        if holds_ramp_finding { spindle.max(super::ramp_limit_version::RAMP_LIMIT_PROJECT_VERSION) } else { spindle };
    // #6137: a tool that states a maximum chip load steps above it (v103).
    let holds_chip_load = entities.iter().filter_map(|entity| entity.tool.as_ref()).any(|tool| tool.max_chip_load.is_some());
    let chip = super::max_chip_load_version::written(spindle, holds_chip_load);
    // #6374: a replaced modeled thread steps above every other step (v109).
    let threaded = super::thread_callouts_dto::written(chip, entities);
    // #6645: a setup-managed "Probe work offset" op steps above every other step (v110).
    let probed = if super::setup_probe_wire::holds_setup_probe(entities) {
        threaded.max(super::setup_probe_wire::SETUP_PROBE_PROJECT_VERSION)
    } else {
        threaded
    };
    // A stock that is only proposed steps above every other step.
    let proposed = super::proposed_stock_version::written(probed, entities.iter().any(|entity| entity.stock_proposed));
    // A feed that nobody gave, on another kind than a Face, steps above it.
    let feeds = super::open_feeds_version::written(proposed, entities);
    // #10168: a profile that keeps the boundary of a skipped HATCH steps above it.
    super::skipped_hatch_version::written(feeds, entities)
}

/// #1449: the operation's saved approach says "pre-drilled only", on any
/// kind. A params record that does not serialize steps the file too: an
/// old reader refuses a file it might misread.
fn asks_predrilled_only(params: &ParamsDto) -> bool {
    let Ok(value) = serde_json::to_value(params) else {
        return true;
    };
    let on = |v: &serde_json::Value| v.pointer("/links/approach/predrilled_only") == Some(&serde_json::Value::Bool(true));
    on(&value) || value.as_object().is_some_and(|kinds| kinds.values().any(on))
}

pub(super) fn check(file: &ProjectFile) -> Result<(), ProjectError> {
    super::setup_probe_wire::check(file)?;
    for dto in &file.entities {
        let Some(setup) = &dto.setup else { continue };
        let Some(mode) = &setup.part_in_spindle else {
            continue;
        };
        if let Some(why) = crate::part_in_spindle::invalid(mode) {
            return Err(corrupt(format!("setup '{}': {why}", dto.name)));
        }
        let machine = match &setup.machine {
            Some(own) => own.machine.as_ref(),
            None => file.machine.as_ref().map(|m| &m.machine),
        };
        let kind = crate::machine::kind(machine);
        if kind != crate::machine::Kind::Mill {
            return Err(corrupt(format!(
                "setup '{}': part-in-spindle mode requires a mill; its machine is a {}",
                dto.name,
                kind.word()
            )));
        }
        for station in &mode.stations {
            if !file.entities.iter().any(|tool| {
                tool.name == station.tool
                    && tool.kind == Some(EntityKind::Tool)
                    && tool.tool.is_some()
            }) {
                return Err(corrupt(format!(
                    "setup '{}': table station '{}' does not name a tool",
                    dto.name, station.tool
                )));
            }
        }
    }
    Ok(())
}
