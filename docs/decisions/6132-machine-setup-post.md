## #6132 - Machine setup post mismatch warning, setup-free work offset, and missing-assets cause

**What was decided.**
1. Keep `#2374`'s invariant that mounting a machine never switches the post by itself. Instead, emit a non-blocking post-time warning (`posting::post_mismatch_warning`, carried on `Posted::warnings`, MCP `post` `warning`, and GUI status) whenever a mounted machine names a built-in post that differs from the built-in post being run. A user `.cps` file post is never second-guessed.
2. Store a setup-free document's work offset in a `DocumentWorkOffset` singleton (persisted as optional top-level `work_offset` with conditional `DOC_WORK_OFFSET_PROJECT_VERSION = 99` when set) instead of silently auto-creating `Setup1`. The first `CreateSetup` adopts it on materialization and restores it on undo.
3. Derive the WCS page's work-offset group title from `setup::work_offset_names` (`offset_group_title`) so Fanuc keeps `"Work offset (G54-G59)"` and Heidenhain Klartext shows `"Work offset (preset 1-6)"`, and show the picker even without a declared setup.
4. Surface `machine_scan().problem` directly in the `load_machine` refusal when the machines assets folder is missing or empty, rather than formatting an empty `"names:"`.

**Why.**
- `#2374` established and pinned across multiple tests that `load_machine` offers the machine's post and never switches it automatically. Auto-switching would break those tests and silently change a user's chosen post. Warning at post time preserves `#2374` while preventing silent wrong-dialect output.
- Storing `DocumentWorkOffset` follows the existing implicit-setup law (`STOCK_NAME`, `G54`) and keeps `set_work_offset` a single undoable command without side-effecting `get_job`'s `setups` list.
- Using conditional project version 99 only when `work_offset` is set keeps every existing saved file byte-identical while ensuring older readers refuse a file with a document-level work offset rather than silently posting at offset 1.

**What was considered and dropped.**
- Auto-switching the post inside `LoadMachine` / `SetSetupMachine`: dropped because it violates `#2374` ("a mount never changes the post by itself").
- Auto-materializing `Setup1` inside `set_work_offset`: dropped because it violates the one-tool-one-command rule and creates an unexpected setup entity when the user only asked for a preset.

**Cost to change later.**
Low. `post_mismatch_warning` is isolated in `posting_offer.rs`; `DocumentWorkOffset` is a single component with one conditional project-version step (`v99`).
