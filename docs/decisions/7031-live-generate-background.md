## #7031 - a live generate call runs on the window's background worker

**What was decided.** When the window generates in the background (the
interactive shell), a live `generate` call from `camcraft-cli --ui` or an
agent on the window's MCP port goes through the window's own generation
worker (#2257, `crates/ui/src/gen_worker.rs`), not through the synchronous
tool on the UI thread. `crates/ui/src/mcp_generate.rs` holds the waiting
request. Each operation of the call goes into the worker's queue, as the
user's Generate does, and lands through `land_generation`. The client gets
one answer when the last operation ends. `camcraft_app::mcp::LiveGenerate`
(`crates/app/src/mcp/live/generate.rs`) builds that answer with the same
targets, skip rule, rows and refusal text as the synchronous tool and the
stdio lane (#3035).

- The user's Cancel (or a new document) stops the run. The client gets
  `generate: <op> - cancelled in the window before it finished; no new
  toolpath was written and its old toolpath stays`. Operations of the same
  call that landed before stay, each its own undo step, and the answer
  names them (`generated: A, B`), as a refusal answer does (#6127).
- A result whose operation changed while it ran is discarded (the
  worker's `still_current` law), and the answer says so.
- A second live generate while one waits is refused by name, as the stdio
  lane refuses it.
- The window's progress overlay and its Cancel show the run. The client
  gets no progress lines: a live request has one reply channel
  (`camcraft_app::mcp::Request`).

**Why.** The window must keep its frames and its Cancel during a long 3D
generation. The worker already has progress, cancel and the stale-result
law, so a second worker would only add a second set of rules.

**Dropped.**
- A second background lane in the live seam (the stdio `Background`): it
  has no overlay and no window Cancel.
- Wire progress notifications: the live request has one answer. A
  follow-up can add them if a client needs them.
- The AI chat's calls stay synchronous: its approval and turn tracking
  read the History right after each call.
- A client's `notifications/cancelled` for a waiting live call is not
  read yet; the window's Cancel is the cancel.

**Cost to change.** Small: the answer text is in one type in the app crate,
and the window side is one module plus a note at each end of
`land_generation`.
