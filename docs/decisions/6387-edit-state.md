## #6387 - one edit state per operation, read from the post gate's freshness verdict (slice 1)

**Decided.** `operation::edit_state_of` gives one of five states for an
operation: `NoPath`, `Current`, `UnresolvedSelection(reason)`,
`Regenerate` and `Failed`. Each state comes from one `OpStatus` of
`status_of`, the verdict that the post gate reads (`posting.rs`,
`gated_ops`). `Stale` splits into
`UnresolvedSelection` when the geometry that the user chose is gone (a
picked feature, or the body of a body source), and into `Regenerate`
otherwise. The question is `source_stale_reason` in `stamp_stale.rs`,
one function that `stale_reason` also calls. A stock source never reads
`UnresolvedSelection`: it has no pick, and a deleted stock reads
`Regenerate` for each height reference.
`operation::kept_overrides` gives the typed heights
(`HeightReference::Fixed`) of an operation with a selection source:
these are the values that a re-pick keeps. The module is
`crates/app/src/operation/edit_state.rs`, a child of `stamp_stale.rs`.

**Why.** The issue asks that each UI word comes from the state that the
post gate reads. A state that is built from the same `OpStatus` cannot
read "current" while the freshness clause refuses the post. The test
`stale_rapid_law::edit_state` pins this for each state against
`posting::program_ops`. `stamp.rs` and `posting.rs` are over 400 lines,
so the new code is in a new file. `stamp.rs` gets smaller (667 to 652
lines): its source question moved to `stamp_stale.rs`, and the
`#[path]` attribute moved onto the `mod` line to make room for the
re-export.

**Dropped.**
- A "check to rerun" state (a valid path whose cumulative-stock check
  is out of date). The app has no fact for it: the rest digest is part
  of the one path stamp (`stamp.rs`, the `R` term), so an upstream change
  reads `Regenerate`, as at the post. A separate verification stamp is
  safety-floor work for slice 2.
- A stored "override" flag. The height reference is already the fact:
  a re-pick moves each selection height and keeps each `Fixed` height.
- A selection-height question in `UnresolvedSelection`. For a stock or
  a body source it gave pick advice to an operation with no pick (a
  stock-sourced height `TopOfSelection` read differently from
  `TopOfStock` for the same deleted stock). For a selection source
  (`picks_z_range`) it fails only when a pick is gone or has no geometry
  (the pick question answers first) or when the pick list is empty
  (such an operation has no path).
- The UI words. They are slice 2 (issues card, `rows.rs`).

**Slice 2 (named, not done).**
- A tool problem (deleted or unfit tool), a review problem and a spindle
  problem: the gate refuses them before freshness and says that
  "regenerate" is the wrong advice there. `edit_state_of` reads only the
  freshness verdict, so a deleted tool reads `Regenerate`. The UI must
  read `tool_problem_of` before it shows a word. A deleted stock also
  reads `Regenerate`.
- `NoPath` and `Failed` do not ask the source question: an operation
  that was never generated and whose picked body is gone reads `NoPath`.
- A re-pick re-seeds some values that are not heights: the width and
  the ends of a Slot (`slot_pick.rs`) and the mode and target of a Probe
  (`probe_pick.rs`). `kept_overrides` lists heights only.

**Cost to change.** Low. The state is derived on each read and is not
saved in the project file. A new `OpStatus` variant fails to compile
in `edit_state_of` until it gets a state.
