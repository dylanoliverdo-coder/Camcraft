## #6876 - A refused generation is recorded on each surface, through one app helper

**Decided:** `commands::record_refusal(world, history, name, err, read)` is
the one landing of a refused generation. The GUI landing (`gen_worker/land.rs`),
the MCP background lane (`mcp/background.rs`) and `script::generate::v_generate`
(the script verb `cam.generate`, the synchronous MCP `generate` tool and the
CLI `process` lane) call it. It writes `RecordGenerationFailure` as one undo
step. `GenRead::Now` records against the live inputs (a synchronous run, or a
refusal at staging). `GenRead::At(stamp)` records against the inputs that a
staged worker read, so an edit while the worker ran gets no record, as in the
GUI.

**Why:** the post refuses `OpStatus::Failed` (#4480). Before this change only
the GUI wrote the record. A refusal through MCP, the CLI or a script left the
old cache with its success stamp. The operation then read `Stale` or `Ok`
instead of `Failed`, and the post gave a different reason.

**Dropped:**
- A new `Command` that generates or records in one step. The success and the
  failure are separate undo steps today in the GUI. One helper keeps that.
- Recording in `RegenerateBatch` (the GUI "regenerate all"). It tries only
  `Stale` operations, and a refused one stays `Stale`, so the post refuses it.
  The record would change the status text only. Left for its own issue.

**Cost to change later:** low. One function and its four callers.
