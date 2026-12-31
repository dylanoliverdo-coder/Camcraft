//! Which tools of the agent door read what the document says, so that the edits
//! of the open operation page go in first (`mcp_host::page_first`). Every tool
//! is in exactly one list: a new tool fails the test below until it is put in
//! one, so the list of readers is complete by construction.
//! Provenance: our own tool table (`camcraft_app::mcp`); no vendor material.

/// The tools that write what the document says, or leave it, or judge, post,
/// simulate or export the program: the page's edits go in first.
pub(super) const READS_THE_PAGE: [&str; 17] = [
    "save_project", "post", "preview_post", "generate", "verify", "render_stock", "simulate_gcode",
    "export_setup_sheet_pdf", "get_sheet_report", "export_agie_inspection", "new_document", "open_project",
    "activate_document", "close_document", "get_readback", "export_sim_job", "save_cut_recipe",
];

/// Those of them that take the document away from the window: the edits of the
/// tool library go in first too (`State::activate_document`, the close).
pub(super) const LEAVES_THE_DOCUMENT: [&str; 2] = ["activate_document", "close_document"];

/// The tools that only read: they never wait for a number that is typed. This is
/// no list of what an agent may do without a question (`is_read_only_tool`).
pub(super) const ONLY_READS: [&str; 30] = [
    "get_job", "get_selection", "list_operation_types", "list_tool_catalog", "list_holder_library", "list_features",
    "get_operation_geometry", "get_operation_do_not_touch", "list_documents", "get_fixture_findings",
    "get_fixture_clearance", "get_fixture_profile", "list_threads", "list_shared_geometries",
    "get_tool_cutter_profile", "suggest_cutting_data", "get_tool_body", "get_plate_grid", "measure",
    "get_rotary_stack", "get_setup_trunnion", "get_thread_infeed", "get_setup_incoming_stock", "list_sheet_tabs",
    "get_post_options", "list_posts", "list_cut_recipes", "list_tool_components", "get_tool_assembly", "list_tips",
];

/// The tools that read or write something else than the operation's own
/// numbers as a program (their arguments name what they change), and can change
/// the document: they wait for a number that is typed. `get_job` returns the
/// document as it stands; the page's edits are not in it until they are applied.
#[cfg(test)]
const LEAVES_THE_PAGE: [&str; 169] = [
    "import_model", "set_tool_holder", "add_tool", "edit_tool", "delete_tool", "export_tool_library",
    "import_tool_library", "set_stock", "add_operation", "edit_operation", "detect_holes", "detect_pockets",
    "delete_operation", "set_tool", "set_operation_geometry", "set_operation_area", "set_operation_do_not_touch",
    "undo", "redo", "add_setup", "activate_setup", "set_operation_setup", "delete_setup", "set_wcs",
    "set_work_offset", "set_program", "set_raw_stock_only", "load_machine", "set_setup_post",
    "set_setup_probe_work_offset", "add_fixture", "remove_fixture", "move_fixture", "locate_part",
    "set_fixture_clearance_threshold", "turn_fixture", "set_fixture_fixed", "import_dxf_fixture",
    "set_fixture_profile", "derive_fixture_profile", "export_fixture_dxf", "align_part_cylinder", "turn_part",
    "place_setup_origin", "set_part_axes", "lay_part_on_points", "lay_part_on_face", "set_wcs_circle_centre",
    "set_operation_coolant", "set_wcs_from_features", "set_wcs_flip", "detect_threads", "replace_threads",
    "restore_threads", "duplicate_model", "delete_model", "move_model", "repair_model", "create_model_group",
    "rename_model_group", "set_model_group_members", "delete_model_group", "move_model_to_group", "move_model_group",
    "rotate_model_group", "remove_model_from_group", "create_shared_geometry", "rename_shared_geometry",
    "delete_shared_geometry", "align_model_to_z_plane", "set_tilt_from_face", "set_model_link", "model_brep",
    "vouch_model_fidelity", "add_builtin_vise", "seat_fixture", "confirm_fixture_gap", "set_vise", "add_accessory",
    "set_accessory", "set_tool_cutter_params", "set_tool_cutter_profile", "create_indexable_mill",
    "set_work_material", "set_stock_material", "apply_cutting_data", "set_tool_body", "set_lathe_tool_body",
    "attach_tool_body_piece", "remove_tool_body_piece", "set_lathe_insert_zone", "clear_tool_body",
    "add_fixture_plate", "set_fixture_plate", "place_on_plate", "detect_plate_grid", "add_mod_vise_pair",
    "set_mod_jaw", "refit_mod_vise", "set_units", "set_planner", "fit_stock", "pick_in_box", "set_setup_nose_to_axis",
    "set_setup_wcs_from_pivot", "set_setup_trunnion", "set_thread_infeed", "set_workholding_max_rpm", "set_sheet_job",
    "finish_setup_guide", "set_setup_stock_source", "set_part_in_spindle", "set_table_station", "face_to_size",
    "rename_operation", "reorder_operation", "reorder_setup", "mark_operation_reviewed", "add_program_entry",
    "edit_program_entry", "set_operation_suppressed", "create_pattern_folder", "edit_pattern_folder",
    "set_pattern_members", "set_pattern_instance_enabled", "delete_pattern_folder", "add_hole_pattern",
    "add_picked_hole", "remove_picked_hole", "pick_sheet_tab", "electrode_from_faces", "edit_machine",
    "set_tool_number", "duplicate_tool", "rename_tool", "create_agie_inspection", "import_probe_results",
    "set_post_options", "select_post", "save_post_script", "import_dxf", "move_dxf_profile", "move_profile_chains",
    "split_profile", "delete_profile", "insert_text", "add_sketch_recipe", "edit_sketch_recipe", "add_quick_op",
    "import_svg", "insert_outline_text", "import_tool_holder_dxf", "export_tool_holder_dxf",
    "convert_tool_step_to_profile", "apply_cut_recipe", "rename_cut_recipe", "delete_cut_recipe",
    "upsert_tool_component", "delete_tool_component", "sync_tool_component", "set_tool_component_mesh",
    "set_tool_assembly", "save_library_component", "delete_library_component", "edit_user_holder", "export_holders",
    "import_holders", "convert_tools_to_components", "nest_sheet",
];

#[cfg(test)]
mod tests {
    use super::{LEAVES_THE_PAGE, ONLY_READS, READS_THE_PAGE};

    #[test]
    fn every_tool_of_the_door_is_classed_once() {
        let live = camcraft_app::mcp::catalog::tool_names();
        let mut classed: Vec<&str> = READS_THE_PAGE.iter().chain(&ONLY_READS).chain(&LEAVES_THE_PAGE).copied().collect();
        classed.sort_unstable();
        let before = classed.len();
        classed.dedup();
        assert_eq!(before, classed.len(), "a tool is in both lists or twice");
        let unclassed: Vec<&&str> = live.iter().filter(|t| !classed.contains(t)).collect();
        assert!(unclassed.is_empty(), "class these tools in mcp_host_reads.rs, as reading the page or not: {unclassed:?}");
        let gone: Vec<&&str> = classed.iter().filter(|t| !live.contains(t)).collect();
        assert!(gone.is_empty(), "these classed tools do not exist any more: {gone:?}");
    }
}
