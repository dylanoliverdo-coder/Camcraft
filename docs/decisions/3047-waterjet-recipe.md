## #3047 - Waterjet Profile: fill the cut data from the nozzle's recipe

**Decided.** A new op option `use_recipe` (file key `use_recipe`, absent =
off). With it on and a waterjet nozzle mounted, the job's collect reads the
workpiece material in force (the setup stock's, else the document's) and the
sheet thickness (resolved top minus bottom), and takes the nozzle's recipe row
for that exact pair (`cutting_rows::waterjet_row_for`). The recipe's kerf, the
row's feed, the pierce time and the abrasive delay replace the op's stored
numbers for that generation. No row for the pair, or no material at all, is
refused by name, naming the nozzle, the material and the thickness.

**Why.**
- Resolved at `collect_job` (new module `operation/waterjet_recipe.rs`):
  that is the one door every generation passes, and the world, the mounted
  tool and the resolved heights are already read there. `run_job` and
  `waterjet_params` stay world-free and unchanged. In the `GenJob` literal the
  `params:` field now stands before `tool`, because the resolve borrows the
  tool and the literal moves it; `job.rs` does not grow.
- With the option on, the recipe's kerf wins over the op's kerf override:
  the issue says the recipe gives the kerf.
- The thickness is snapped to 1e-6 mm before the exact lookup, only to drop
  the float residue of the subtraction. The lookup stays exact, and a 4 mm
  sheet never borrows a 5 mm recipe.
- The generation stamp gets the material in force and the nozzle's waterjet
  rows, but only when the option is on. A changed material or recipe marks
  the op Stale, and no existing stamp moves (no version bump: output with the
  option off is unchanged).
- The op's own feed, dwell and kerf fields stay stored, validated and
  editable. They apply again when the option is turned off.

**Dropped.** Carrying the material on `GenJob` as a new field (it grows the
686-line `job.rs` and every reader would have to know about it). A
nearest-thickness fallback (the issue forbids it).

**Known gap, follow-up.** The setup sheet and the feed readers in
`operation/kinds.rs` still show the op's stated feed, not the recipe's,
while the toolpath (and so the post) carries the recipe's feed. The
follow-up issue #6520 makes those readers show the recipe's feed when the
option is on.

**Cost to change later.** Small: one module, one DTO key, one checkbox.
