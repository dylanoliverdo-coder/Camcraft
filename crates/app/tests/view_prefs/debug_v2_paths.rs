//! #7382: "DEBUGGING V2 PATHS" rides the per-user file (written only when
//! on, the absent key reads off = v1), never the project file; the choice
//! on a world refuses a phase-1 kind that v2 does not plan by name, with
//! no v1 fallback; and `CAMCRAFT_PLANNER` overrides it.
//! Provenance: our own tests, specced from the issue's "Done means".

use super::{dir, world};
use camcraft_app::operation::OpType;
use camcraft_app::operation::planner_choice::{
    DEBUG_V2_PATHS, check_choice, check_world, effective_engine, override_of, override_shown, planner_choice,
    planner_env_override, set_planner_choice,
};
use camcraft_app::pathkernel::{PLANNER_ENV, PlannerEngine};
use camcraft_app::prefs::{self, FILE_NAME, ViewPrefs};

#[test]
fn debug_v2_paths_survives_a_restart_and_off_is_the_absent_key() {
    let path = dir("debug-v2-paths").join(FILE_NAME);
    assert!(!ViewPrefs::default().debug_v2_paths, "off (v1) by default");
    assert!(!ViewPrefs::default().to_json().contains("debugV2Paths"), "off is the absent key");
    let on = ViewPrefs { debug_v2_paths: true, ..ViewPrefs::default() };
    assert!(on.to_json().contains("\"debugV2Paths\": true"), "{}", on.to_json());
    prefs::save(&path, &on).expect("save");
    let (back, note) = prefs::load(&path);
    assert_eq!(note, None);
    assert_eq!(back, on, "the choice survives a restart");
    let (old, notes) = ViewPrefs::from_json(r#"{"format":"camcraft-prefs/1"}"#).expect("old file");
    assert!(notes.is_empty() && !old.debug_v2_paths, "a file from before #7382 reads v1");
}

#[test]
fn the_choice_on_a_world_is_never_in_the_project_file() {
    let w = world();
    assert!(!planner_choice(&w), "a new world reads v1");
    let before = camcraft_app::project::save_text(&w).expect("save");
    set_planner_choice(&w, true);
    assert!(planner_choice(&w));
    let after = camcraft_app::project::save_text(&w).expect("save");
    assert_eq!(before, after, "the project file does not hold the planner choice");
}

#[test]
fn v2_on_a_world_refuses_a_kind_by_name_with_no_v1_fallback() {
    assert!(std::env::var_os(PLANNER_ENV).is_none(), "{PLANNER_ENV} is set: unset it to run this pin");
    assert_eq!(planner_env_override(), None);
    let w = world();
    assert_eq!(check_world(&w, OpType::Pocket), Ok(()), "v1: the old planner runs");
    set_planner_choice(&w, true);
    for kind in [OpType::Contour, OpType::Pocket, OpType::Pocket3D] {
        let text = check_world(&w, kind).expect_err("refused by name, never v1 in silence").to_string();
        assert!(text.contains(&format!("the new path planner does not plan {kind} yet")), "{text}");
        assert!(text.contains(DEBUG_V2_PATHS), "the refusal names the setting: {text}");
    }
    assert_eq!(check_world(&w, OpType::Drill), Ok(()), "a kind outside phase 1 keeps its planner");
    set_planner_choice(&w, false);
    assert_eq!(check_world(&w, OpType::Pocket), Ok(()), "off again at the next generate, no restart");
}

#[test]
fn camcraft_planner_overrides_the_settings_choice() {
    assert_eq!(override_of(None), None, "unset: the setting decides");
    assert_eq!(override_of(Some("")), None, "empty: the setting decides");
    assert_eq!(override_of(Some("new")), Some(PlannerEngine::New));
    assert_eq!(override_of(Some("old")), Some(PlannerEngine::Old));
    assert_eq!(effective_engine(Some(PlannerEngine::Old), true), PlannerEngine::Old, "the variable wins over on");
    assert_eq!(effective_engine(Some(PlannerEngine::New), false), PlannerEngine::New, "the variable wins over off");
    assert_eq!(effective_engine(None, true), PlannerEngine::New);
    assert_eq!(effective_engine(None, false), PlannerEngine::Old);
    // With the variable set, the setting refuses nothing here: the switch
    // (`check_engine`, which names the variable) decides at the run.
    assert_eq!(check_choice(OpType::Pocket, Some(PlannerEngine::Old), true), Ok(()));
    // The control shows the override: its state and why.
    assert_eq!(override_shown(None), None);
    let (on, why) = override_shown(Some(PlannerEngine::New)).expect("shown");
    assert!(on && why.contains(&format!("{PLANNER_ENV}=new")), "{why}");
    let (on, why) = override_shown(Some(PlannerEngine::Old)).expect("shown");
    assert!(!on && why.contains("v1"), "{why}");
}
