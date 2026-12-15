## #6707 - SolidCraft: refuse a body in a component by name

**Decided.** The SolidCraft reader reads the final body's model body in `cache/model.json`. If its `component` is not 0, the reader refuses the import by name: "the final body '<name>' is in a component (an assembly, a linked design or a placed copy): its placement is not imported yet". A model body with no `component`, or with a value that is not a count, is refused as "the final body names no component". A body of the design's root (component 0) imports as before. This PR covers the `.sc` case of #6707 only. The STEP case stays open.

**Where it is decided.** `crates/kernel/src/solidcraft/cache.rs` (`final_body`, beside the placed-copy refusal).

**Why.** SolidCraft keeps the body of a component once, in the component's own frame. It keeps the placements in `document.json` `occurrences`. The reader reads only the cache, so before this PR it imported such a body at the component's origin, one time, with no note. Three designs from solidcraft-cli 0.62.0 and 0.50.0 show it:
- A part linked at z 20: SolidCraft puts it at z 20..30, and CamCraft imported it at z 0..10.
- A part linked two times, at x 0 and x 60: SolidCraft has two copies (x 0..40 and x 60..100), and CamCraft imported one copy at x 0..40.
- An in-design component moved by z 20: SolidCraft puts it at z 20..30, and CamCraft imported it at z 0..10.

The old placed-copy check (a body table entry with more than one record) does not see these designs. Each tracked `.sc` fixture (SolidCraft 0.40.0-rc.2 to 0.59.0) has `component` 0 on its final body, so the rule does not change them.

**Dropped.**
- Apply the occurrence transforms from `document.json`. This is the full fix, and it is part of #6574 (option A of questions 3 and 4). It needs the occurrence tree, nested components and a rigid transform of the B-rep, with its own tests. It does not belong in a refusal fix that should be in the next release.
- Import a component body when its one occurrence is at identity. This needs the same occurrence tree. An error in that tree would place a body in the wrong place again, with no note.
- Treat a missing `component` as the root. Every cache that CamCraft reads (formats 8 and 10) writes the field, so a missing field is a damaged or unknown cache.

**Cost of this rule.** A body in a component at identity imported in the right place before this PR, and it is refused now. Measured: a SolidCraft 0.50.0 design with the box moved into a component and not moved (`component` 2) imports in CamCraft 0.31.0 at z 0..10, as SolidCraft has it. A user can move the body to the root in SolidCraft.

**Cost to change.** One match in `final_body`. When the reader applies placements (#6574), the refusal becomes that code path, and the three component fixtures become its pins.
