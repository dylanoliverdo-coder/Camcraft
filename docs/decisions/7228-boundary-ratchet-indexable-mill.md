## #7228 - boundary ratchet: one counted execute site for `create_indexable_mill`

**What was decided** (maintainer decision on #7228, coor seq 92097, recorded
as a `Maintainer:` line on the issue): `cargo xtask boundary` went red on
main after two merges. The two rises are handled differently:

- `flecs_ecs_lines` 109 (#6977): fixed in code. `RegionPlane::of` in
  `crates/ui/src/region_plane.rs` takes `&State` and reads `state.world`,
  so the UI file no longer imports `flecs_ecs`. The count is back to 108.
- `history_execute_sites` 297 (#7174): the baseline is raised by one,
  296 -> 297, for the one new site, `env.history.execute` in the MCP tool
  `create_indexable_mill` (`crates/app/src/mcp/indexable_mill_tools.rs`).

**Why**: every state-changing MCP tool calls `env.history.execute`
directly. The dispatcher of #6875 (the only path the counter exempts) does
not exist yet, so a new MCP door cannot avoid one counted site.

**Considered and dropped**:
- A shared MCP "execute one command" helper: it would lower the count by
  hiding sites from the counter, not by removing a bypass.
- Removing the `create_indexable_mill` tool: it drops a shipped feature
  (#6543) for a counter.

**Cost to change later**: none extra. The dispatcher of #6875 moves every
MCP execute site, this one included, and its PR lowers the baseline with
`cargo xtask boundary --lower`. The exception ends then.
