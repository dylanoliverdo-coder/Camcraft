## #7172 - refresh the boundary baseline to the counts that main measures

**Decided:** `xtask/boundary-baseline.txt` now holds the counts that
`cargo xtask boundary` measures on `origin/main` dec4b5379:
`flecs_ecs_lines` 103 -> 108 and `raw_apply_invert` 2 -> 0. The other
three classes (`deny_list_calls` 7, `history_execute_sites` 296,
`fs_writes` 15) measure the same as the baseline and stay. The counter code
and its tests are not changed. The maintainer session ordered this change
(seq 91007, 2026-12-15).

**Why:** the rise of `flecs_ecs_lines` came from PRs that merged around
#6982 (#7059/#7031, #7074/#7033) before the boundary ratchet ran in the
gate for them. After the issue was filed at 107, the merges up to #7001
took it to 108. Their code is on `main` and
reviewed. The baseline records what `main` is now. A later PR is measured
against it and may not raise it. The fall of `raw_apply_invert` to 0 is
also a measurement of `main`. Recording it is what `--lower` would do, and
a new `.apply(&` / `.invert(&` outside a `commands/` directory now fails.

**Dropped:** lowering the code instead, which means routing the new
`flecs_ecs` lines through commands before `main` is green again. That is
feature work in several crates and leaves `main` red meanwhile. It stays
open as ordinary work against the ratchet. Also dropped: a `--raise` mode
for the xtask. A rise must stay a hand edit, made only on an order.

**Cost to change later:** none. Each fall is lowered with
`cargo xtask boundary --lower`.
