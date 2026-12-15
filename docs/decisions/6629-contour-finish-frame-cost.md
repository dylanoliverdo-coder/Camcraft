## #6629 - The new mesh memos leave with their document

**Decided.** The selection Z span memo (`operation/heights_sel_memo.rs`)
moved from a thread-local store to one process store with a thread id
per entry, the same shape as the setup bounds memo of #5933. A new
`camcraft_app::world::forget_closed_document` drops every kept answer of
both stores, on every thread, that names a released mesh. `new_world`
calls it, and the UI calls it in `NewDocument` (the tab's close) and in
`reset_for_open`, after the old world and history are gone. The UI stale
reason memo (`issues_card/stale_reason_cache.rs`) is cleared in full at
the same two places. Pins: `a_closed_document_frees_its_kept_selection_spans`,
`a_new_document_frees_the_kept_selection_spans`,
`a_closed_document_frees_its_kept_entity_bounds` (app) and
`closing_a_document_frees_both_kept_meshes`,
`replacing_a_document_frees_both_kept_meshes` (UI).

**Why.** A `Weak<[Triangle]>` keeps the inline triangle allocation of a
dropped mesh until the entry goes. Before this, the two new memos pruned
only on their own next lookup, so a closed document's meshes stayed
allocated until another lookup. `new_world` alone was not enough: the
open path builds the new world before it drops the old one.

**Dropped.** A full clear of the two app stores: it is cheaper to reason
about, but the stores are shared by every thread of a process, so a clear
from one test thread would make the walk counter pins of other threads
flaky. Pruning dead entries frees the same memory once the owners are
released. A full clear stays right for the UI memo, which is the UI
thread's own and whose key holds the document version anyway.

**Cost to change.** Small: one function in `world.rs` and two calls in
`state.rs`. A new mesh memo hooks into `forget_closed_document`.

### Rework 2

**Decided.** The UI stale reason memo moved off its thread-local store
onto `State` (`checks_cache.stale_reasons`, next to `stale_lines`). A
dropped `State` drops it, and `State::new` starts empty, so no entry of
an old document can match a new one at the same `doc_version` (also for
a stock-only document, whose entry names no mesh). The clear lives in
`state_closed_document.rs`, not in `state.rs`. `cam.load` (MCP
`open_project`) calls `world::forget_closed_document` after the old world
and history are dropped. The stock part of the reason key is the stock's
name, mesh pointer and length and its pose bits, not its world box, so a
still frame walks no stock triangles. The stamp test builds its world
through `new_world`, and a source scan pins that rule (#379). Pins:
`a_dropped_state_leaves_no_kept_reason` (UI),
`loading_a_project_frees_the_replaced_documents_kept_meshes` and
`only_new_world_builds_a_world` (app).

**Why.** A per-thread store outlives the `State` that filled it; the
load verb built the new world first, so `new_world`'s prune ran while the
old meshes were still alive.

**Dropped.** Routing the stock through `setup_align::entity_aabb_in`: it
keeps a second process-wide answer for the UI's sake, where the pointer
and pose key needs no store at all.
