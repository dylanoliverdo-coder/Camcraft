## #6886 - boundary ratchet: what `cargo xtask boundary` counts

**Decided.** `cargo xtask boundary` counts five classes in the production code of `crates/ui/src/`,
`crates/app/src/mcp/`, `crates/app/src/script/` and the top-level `crates/app/src/cli*.rs` files.
It compares the counts with `xtask/boundary-baseline.txt`, exits 1 on a rise, and asks to lower the
baseline on a fall (`--lower` writes only a fall; `--list` prints each hit). The quick gate runs it
in-process as the step `boundary ratchet` when a scanned file, the baseline or the counter changed,
and in the batch fallback of quick.

- **Production code.** Comments, strings, char literals and raw strings are blanked by the gate's own
  lexer (`braces::code`). The syntax node under `#[test]`, `#[cfg(test)]` or
  `#[cfg(all(.., test, ..))]` is blanked, and nothing after it; `not(test)` and `any(test, ..)` are
  production. An item (`fn`, `struct`, `impl`, `use`, `const`, ...) ends at its `;` or the closing
  brace of its body; a field, variant, match arm, statement or argument also ends at a `,` at depth 0
  or before the parent's closing bracket. A `,` inside `<..>` or between closure parameters ends such
  a node early, so the rest counts (an over-count); a node that the file ends inside stays counted.
  Test-only files are excluded by the path inside the checkout (a checkout under a `tests/` directory
  counts the same): `tests.rs`, `*_tests.rs`, anything under a `tests/` directory, each target of a
  `#[cfg(test)] mod x;` (with its `#[path]`), each module that a test-only file declares, and the
  directory that a test-only `x.rs` owns.
- **Classes.** (1) lines that name `flecs_ecs`; (2) calls of the deny-list `clear_named` (also
  bare, when imported), `units::set`, `machine::set`, `post_source::reset`, `table_set`,
  `set_document_work_offset`, `theme_set`, `color_vision_set` (a `fn` definition or a `.method(` call
  is not counted; a bare imported `set(` or `reset(` is not counted, because the name alone is too
  generic: such a call is found only with its module path);
  (3) `history….execute(` (also across a line break and `history()`) and `execute_ephemeral(`,
  except in `crates/app/src/commands/mod.rs`, the history's own file; (4) `fs::write(` and
  `File::create(`; (5) `.apply(&` and `.invert(&` outside a `commands/` directory. Classes 2 to 5
  count occurrences, class 1 counts lines.
- **Baseline at d14c28c75:** flecs_ecs_lines 101, deny_list_calls 7, history_execute_sites 294,
  fs_writes 15, raw_apply_invert 2. Re-measured after the bounded test-node scan of the review fix:
  unchanged (no test-only field, arm or statement in the scope hides a site today).
- **Baseline at main 85b9c884b (merged into the branch):** flecs_ecs_lines 103, deny_list_calls 7,
  history_execute_sites 296, fs_writes 15, raw_apply_invert 2. Each rise since d14c28c75 is main's
  code, not this PR's (`git blame` of each new `--list` site, then the first-parent merge on main):
  - flecs_ecs_lines +2: PR #5514 (#5172, commit 15e85f820 and merge 3dde07c34) moves two lines from
    `crates/app/src/script/api.rs` to `crates/app/src/script/op_view.rs` and adds its
    `use flecs_ecs::prelude::Entity;` (+1); PR #7039 (#7015, commit b54998cb1) adds
    `use flecs_ecs::prelude::World;` in `crates/ui/src/gizmo_label.rs` (+1).
  - history_execute_sites +2: PR #5514 (#5172, commit 15e85f820) moves one `history.execute(` from
    `crates/ui/src/state.rs` into two in `crates/ui/src/state_op_edits.rs` (+1); PR #6949 (#6934,
    commit b1d117e3e) adds `History::execute_ephemeral(` in `crates/ui/src/selection_undo.rs` (+1).
  - The ceiling is the count of the tree the PR lands on. If main moves again before the merge,
    re-measure `cargo xtask boundary --list` on the merge with main and commit the new counts here and
    in the baseline; `the_checked_in_baseline_matches_the_tree` fails until they agree.

**Why.** The audit #6875 gives the classes and starting numbers, not a method or a list. Its numbers
are upper bounds for `crates/ui` alone (they include inline test blocks); the gate scans the full
scope that the issue names, so classes 1 and 3 are higher (mcp adds 18 flecs lines and 140 execute
sites). The deny-list is the set of world writes that the audit's work packages name (#6880 New,
#6881 Open, #6893 preferences); the New flow moved to an app function since the audit, so the count
is 7, not 7 + 8. The step runs in-process because a `cargo run -p xtask` step under the gate's
`CARGO_INCREMENTAL=0` could relink the running xtask binary, which Windows refuses.

**Dropped.** A line count for every class (two sites on one line would hide a rise); running the step
on every quick diff (no count can move without a scanned file, the baseline or the counter); a
full Rust parser for the test-only nodes (a new dependency for a counter; the bounded scan
over-counts in the rare unclear case and never hides a site); a judgement of "on project data" for class 4 (not decidable from the text: every write counts, and a
preference or export write lowers the count only when it moves behind a command or an app function).

**Cost to change.** Each class is one regex in `xtask/src/boundary_counter.rs` and one line of the
baseline; a change of a class or of the scope moves the baseline in the same PR. When a front-end
dispatcher file is added (#6875), `DISPATCHER` names it.
