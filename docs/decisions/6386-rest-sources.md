## #6386 - Pocket: the Rest machining group names the earlier operations that supply its stock

**Decided.**
- New `camcraft_app::rest::rest_sources(world, name, setup)`. It is the generator's own chain (`chain_of`, across carried setups) filtered on `cut`, the filter that `prior_digest` and the staged rest simulation use. It returns the names in program order. An earlier operation that cut nothing (never generated, empty path, probe) is not a source. A suppressed operation that cut is named, as the generator keeps its cut. A stale operation is named while its recorded path stands; the page shows no stale hint (a later slice).
- It returns `Err` when the reading refuses: a carry that cannot be made, or a turning pass ahead (or a lathe setup). The turning test is one function, `turning_refusal`, that `prior_plan` calls too.
- The 2D Pocket Rest machining group shows the names in its folded summary and in one line under the "Rest stock from" row: "Rest from previous operations: <names>". With no cutting operation ahead the line says "no earlier operation has cut a path". A refusal shows the state word only ("refused"); the reason stays with the Issues card (#6176). The entered-tool source names no operation, because the generator reads none. A draft operation that does not exist yet shows no names.
- The read happens only when the draft source is Previous operations. It is cached on `State` (`frame_cache.rest_sources`) under three cheap values: the edit revision `doc_version` (the writer bumps it on each edit and each landed path), the operation name and its setup. A still frame compares them and walks no chain. The line is an `Arc<str>`. The counter test counts chain walks (`rest_source_walks`).

**Why.** Every name on the page comes from the data the generator reads, so the page cannot name an operation that the reading refuses or does not use.

**Dropped.**
- Keying on `prior_digest`: it walks the chain each frame, so the cache saved nothing.
- Changed-region display and a stale hint: need the stale region of the earlier operation; a later slice.
- 2D Adaptive: its page has no Rest group yet (#1446). The group is a larger slice; this PR is `Refs`.
- The floor-layer test (Entered tool cannot see it): the generator side is pinned by `a_roughing_pass_that_stops_above_the_floor_leaves_the_whole_pocket`; the entered-tool half is not added here.
- A cap on the length of a long name list.

**Cost to change.** Low: `rest/sources.rs`, one cache file and one summary function.
