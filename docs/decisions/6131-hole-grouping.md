## #6131 - Group detected holes by diameter and hole type, and create one operation per group

**What was decided.**
- `drilling::group_holes` classifies each usable recognized axial hole into one of four types (`through`, `blind`, `counterbored`, `tapped`) and clusters holes of the same type within `DIAMETER_GROUP_TOL = 0.05` mm.
- A stepped hole (`hole.stepped == true`) is always classified as `counterbored`.
- A non-stepped hole is classified as `tapped` when its diameter matches a document `Tap` tool's ISO 724 minor or nominal tap-drill diameter (within `TAP_MATCH_TOL = 0.10` mm), or when it matches an unambiguous non-integer ISO 261 / DIN 336 metric coarse tap-drill size (`3.3`, `4.2`, `6.8`, `8.5`, `10.2` mm) or ISO 724 basic minor diameter (`M3..M16`) within `STD_TAP_TOL = 0.02` mm. Document `ThreadMill` tools are excluded from diameter-based tapped classification because a thread mill is narrower than the bore it cuts. Whole-millimeter bores such as `5.0` mm stay `through` or `blind` unless a matching `Tap` tool is present in the document.
- One action creates one `Drill`, `Tap` (`OpType::Drill` with `CycleChoice::Tap`), or `Thread` (`OpType::Thread`) operation per group inside one undoable `BatchCommand`, with strictly sequential `OperationMeta::order` values. Tool selection refuses to mount a drill on a `Tap` cycle, refuses to mount a tap on a `Drill` group, and requires a `ThreadMill` strictly narrower than the hole diameter.
- Both the existing MCP `detect_holes` tool (extended with `model`, `create`, `operations`, and `min_diameter`/`max_diameter`/`hole_type` filters while keeping `name`-only behavior unchanged) and the Model page's Holes section share `operation::hole_groups`.

**Why.**
- Keeping `STD_TAP_TOL` at `0.02` mm prevents nearby ISO 273 clearance holes (for example, M6 clearance `6.60` mm next to M8 basic minor `6.647` mm) from being misclassified as tapped.
- Extending `detect_holes` instead of adding a second MCP tool preserves backwards compatibility with existing callers and avoids unnecessary tool-surface growth.
- Wrapping all created operations in one `BatchCommand` ensures one click or one MCP call is undone cleanly in one step.

**Considered and dropped.**
- Classifying every whole-millimeter metric tap-drill size (`2.5`, `5.0`, `12.0`, `14.0` mm) as `tapped` without a document tap tool was dropped because plain dowel and clearance holes frequently use those exact diameters.
- Changing the existing operation-page `Detect holes` button to create new sibling operations was dropped because it would silently alter default behavior on an existing single-operation form; instead, grouped detection and multi-operation creation live on the Model page beside `Detect pockets / slots`.

**Cost to change later.**
- Low. Classification tolerances and tables live in `crates/motion/src/drilling/group.rs`, and operation-kind defaults live in `crates/app/src/operation/hole_groups.rs`.
