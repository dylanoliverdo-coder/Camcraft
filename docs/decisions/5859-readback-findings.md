## #5859 - the read-back report reaches clients as structured findings

### One structured view, built from the `Report`
- **Decided:** `posting_readback::ReadbackView` (`crates/app/src/posting_readback.rs`) holds a
  verdict, `blocks_post`, rows and `more`. A row has a rule id, a severity, a 1-based line or
  `None`, and a message. A finding is an `error` row with its line. A rule that did not judge is a
  `not-checked` row with its reason in the message. Clients read these fields. They do not read
  displayed text. `a_finding_is_a_row_with_its_rule_and_line_and_fails_the_read_back` checks the
  row fields and the program line.
- **Why:** the issue asks that clients identify findings without parsing text. A message that
  holds a semicolon stays one row (test `a_finding_is_a_row_with_its_rule_and_line_and_fails_the_read_back`).
- **Dropped:** a second report type in `camcraft-gcode` (the `Report` already has the data); JSON
  built by each client.
- **Cost to change:** one file. Add a field to `ReadbackRow` and set it in `from_report`.

### A passed verdict requires judged checks
- **Decided:** `failed` when a check fails or the report has findings, including omitted findings.
  With no passing or failing checks and no findings, the verdict is `not-checked`. This includes an
  empty report and a report whose checks give different reasons. `partial` requires a passing check
  and an unjudged check.
  `passed` requires at least one check and all checks to pass. The tests include
  `empty_report_is_not_checked`, `different_reasons_still_mean_nothing_was_checked`,
  `a_report_where_nothing_was_judged_is_not_checked_never_passed`,
  `one_rule_not_checked_makes_the_read_back_partial_and_names_the_reason`,
  and `only_a_report_where_every_rule_passed_is_passed`.
- **Why:** `Report::passed` checks for failures. Its result alone does not establish that a rule
  judged the program.
- **Dropped:** two words (`passed`, `failed`); a "passed" with a note.
- **Cost to change:** the `verdict` branch in `from_report`.

### The writer identifies the program source
- **Decided:** `qualify_source` checks the post reference, script, machine and records used by the
  writer. A single program from the built-in `Heidenhain Klartext` post can be read back. Other
  posts, native bundles, multiple program files and per-operation output give a `not-checked` row
  with rule `read-back` and a reason. The output tests include
  `explicit_post_overrides_select_the_reader_in_both_directions`,
  `a_program_that_read_back_does_not_read_is_not_checked_never_passed`,
  `script_post_reports_the_required_control_review_and_zero_working_steps`,
  `the_mcp_post_tool_takes_the_choice_through_the_undoable_command`, and
  `leftover_files_lists_earlier_matching_nc_files_without_removing_them`.
- **Why:** An explicit override can change the dialect. #2227 qualified the Klartext reader against
  the catalog. Each further dialect needs its own qualification.
- **Dropped:** Choosing the reader from the mount's stored post or using the RS-274 reader for
  every program.
- **Cost to change:** Qualify the additional source and provide its reader in `readback_of`.

### The expected plan follows the writer's operation list and resolved heights
- **Decided:** `plan_of` uses `posting::program_ops` and resolves the operation's clearance and
  retract heights separately. It applies the work offset origin. The writer records a named
  refusal for frames that read-back cannot reproduce. The tests are
  `suppressed_operations_with_and_without_cache_do_not_enter_the_readback_plan`,
  `clearance_and_retract_use_distinct_resolved_floors`, and
  `transformed_writer_frames_are_not_checked_by_name`. The stock Klartext writer
  refuses yawed and flipped work offsets before read-back. The frame fixture supplies a
  comment-only script through the built-in resolver during the tests. The real MCP `post`
  and `get_readback` calls return the frame refusal for yaw, flip, and a trunnion datum in
  `a_yawed_writer_frame_is_not_checked_by_post_or_get_readback`,
  `a_flipped_writer_frame_is_not_checked_by_post_or_get_readback`, and
  `a_trunnion_writer_frame_is_not_checked_by_post_or_get_readback`.
  The plan refuses active pattern copies and offsets outside its supported range.
  `active_pattern_copies_refuse_the_read_back_plan` checks the refusal before posting.
  `work_offset_above_six_refuses_the_read_back_plan` checks the first unsupported offset.
  Read-back also refuses a mismatch between the writer's and plan's operation counts, as
  checked by `read_back_refuses_a_mismatched_operation_count`.
- **Why:** Suppressed operations are outside the writer's program. An off-plan traverse must use
  the floor for its location in the program. A frame or pattern that changes the posted points
  needs an equivalent plan before the comparison can judge them. A count mismatch means
  the plan does not account for the program that the writer emitted.
- **Dropped:** Using all document operations, inferring both heights from the highest rapid, and
  assuming untransformed coordinates for every setup.
- **Cost to change:** Extend plan construction to use the writer's transforms or copy expansion.
  Add comparison tests for each frame or pattern that becomes supported.

### The findings are advice; the export gate is #5764
- **Decided:** The response sets `blocks_post` for every failed verdict. The export path builds this
  response after the writer succeeds. The tests `findings_without_a_failed_check_never_read_as_passed`
  and `omitted_findings_still_make_the_verdict_failed` pin blocking with no failed check.
  File retention after a failed read-back was not exercised.
- **Why:** The blocking field must agree with a failed verdict. #5764 owns export enforcement.
- **Dropped:** Copying the reader's blocking field when findings alone give a failed verdict.
- **Cost to change:** none here.

### The documentation gate follows the registered tool tables
- **Decided:** The drift test follows `mcp::tools::all()` and its nested tables. Each table must
  appear in the suite's Gate map. The guide and generated reference name `get_readback`.
- **Why:** The quick gate must select the drift tests when an existing table gains a tool.
  `the_drift_suite_maps_the_tool_table_catalog_and_prompt_context` checks for missing modules.
- **Dropped:** A separate list of tool modules in the drift test. It could drift with the header.
- **Cost to change:** When a tool moves to a new table, add that table to the drift suite's Gate map.

### Not carried yet
- The planned and the posted value of a finding. `Finding` has a message and no value fields, and
  its constructors are in the files of #6565. A follow-up adds them to `Finding` and `ReadbackRow`.
- The Issues card rows and the "go to line" action: a separate PR (UI), after this one.
- The structured finding for the gate warnings and the script warnings of the post path
  (`posting.rs` joins them as text). This stays open on #5859.
