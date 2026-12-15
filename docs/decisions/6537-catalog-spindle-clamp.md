## #6537 - A catalog speed is held to the machine's spindle limit at the add

**Decided.** `add_tool` with a `catalog` name, and the tool library's
Catalog Add button (`CommandKind::AddCatalogTool`), hold the tool's running rpm
to the active machine's spindle maximum (rounded down) when the catalog
speed is above it. The feed scales by the same ratio, so the chip load
stays. The reply says so in `clamp`; `warning` is then empty. A tool that
the user defines (`definition`) is never clamped: it keeps its speed, the
reply warns, and the machine check holds the post, as before. A catalog
tool inside the limit, a tool with no machine mounted, a turning tool and
a torch or wire are not touched. The feeds suggestion already holds its
speed to the machine (#6000), so it needed no change.

**Why.** The catalog speed is a value that CamCraft chooses. Holding the
post for it makes the user correct each tool by hand for no safety gain.
A typed speed is the user's word and stays a hold.

A clamp that would round the feed to nothing, or that makes the tool
fail its sanity check, is no clamp: the tool stays as stated and the
machine check holds the post.

**Dropped.** Clamping inside `AddTool` for every add (it cannot tell a
catalog tool from a typed one). Clamping before the add (the material seed
in `AddTool::new` would raise the speed again). Raising a speed below the machine minimum
(not in the issue; the warning stays). Rewriting the cutting rows of a
tool (a later material change reads the running numbers).

**Cost to change.** Small: one function in `commands/tool_clamp.rs` and one
call in `mcp/edit.rs`.
