## #9714 - Mark operations Stale when project load drops invalid move-indexed path records

**What was decided.** Project load checks each move-indexed cached record (`comps`, `probes`, `threads`, and `plasma`) against the loaded moves. When load drops an invalid record, it clears the operation `stamp` to `None`. Load also records a note that names the operation and the dropped record kind. The operation then opens as `OpStatus::Stale`, and every posting path refuses it until the user generates it again.

**Why.** `PathDto::to_cache` previously filtered out invalid `CompSpan` records silently and kept the saved `stamp`. A project saved with broken spans (such as from #9442) then loaded as `OpStatus::Ok`. It posted without `G41`/`G42` on the dropped rings and gave no warning. Clearing `stamp` on load keeps older `.camproj` files openable and keeps invalid move indices out of `Toolpath`. It shows the fault on open and blocks posting until regeneration replaces the cache. Applying the same rule to `probes`, `threads`, and `plasma` prevents silent drops on those records without changing the file schema.

**What was considered and dropped.**
- *Refuse to open the `.camproj` file in `validate.rs`.* Projects saved by earlier builds with #9442's fault would not open at all.
- *Keep invalid `CompSpan` records in memory so `program_order` refuses them at post time.* The operation would still show `OpStatus::Ok` after load, and out-of-bounds indices in `Toolpath::comps` could break other readers.

**Cost to change later.** Low. One loader module (`crates/app/src/project/cache_load.rs`) holds this rule with no schema change.
